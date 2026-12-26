//! Les messages d'une discussion ouverte.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    pin::Pin,
    rc::Rc,
};

use gtk::glib;
use messagerie_app::{Content, Failure, Message, News, Page, Reaction, State, ToldChange, What};
use tokio::sync::Mutex;

use crate::{live::Live, rows::Shown};

/// Une relecture reprend tout ce qui était à l'écran, et jusqu'à autant de nouveaux.
const PAGE_LENGTH: usize = 50;

pub type Answer<T> = Pin<Box<dyn Future<Output = Result<T, Failure>>>>;

/// D'où viennent les messages.
pub trait Pages {
    /// Une page de messages, avant celui-ci.
    fn ask(&self, before: Option<i64>) -> Answer<Page>;

    /// Ce que l'appareil a gardé, à montrer en attendant `ask`.
    fn kept(&self) -> Answer<Page>;
}

#[derive(Clone, Copy, Default)]
enum Reading {
    /// Tout ce qui était à l'écran.
    #[default]
    Again,
    /// La page d'avant.
    Older,
}

/// Sur le fil de l'écran.
pub struct Discussion {
    id: String,
    pages: Box<dyn Pages>,
    /// Dans l'ordre, ceux qui attendent en dernier.
    pub messages: Live<Rc<Vec<Shown>>>,
    /// Il en reste de plus anciens.
    pub more: Live<bool>,
    /// Le code de l'erreur, si la discussion n'a pas pu être lue.
    pub failure: Live<Option<String>>,
    pub loading: Live<bool>,
    /// Ce que le moteur en sait, dans l'ordre d'arrivée ici.
    known: RefCell<Vec<Message>>,
    keys: RefCell<HashMap<String, String>>,
    /// Écrits à l'instant, pas encore enregistrés par le moteur.
    sending: RefCell<Vec<Shown>>,
    written: Cell<usize>,
    /// Une lecture à la fois : la seconde part de ce que la première a trouvé.
    reading: Mutex<()>,
    /// La dernière, à refaire si elle a échoué.
    last: Cell<Reading>,
    /// Ce qui est arrivé pendant cette lecture.
    meanwhile: RefCell<Vec<News>>,
}

impl Discussion {
    pub fn new(id: &str, pages: impl Pages + 'static) -> Rc<Self> {
        Rc::new(Self {
            id: id.to_owned(),
            pages: Box::new(pages),
            messages: Live::default(),
            more: Live::default(),
            failure: Live::default(),
            loading: Live::new(true),
            known: RefCell::default(),
            keys: RefCell::default(),
            sending: RefCell::default(),
            written: Cell::default(),
            reading: Mutex::default(),
            last: Cell::default(),
            meanwhile: RefCell::default(),
        })
    }

    /// Relit tout ce qui était à l'écran.
    pub fn load(self: &Rc<Self>) {
        self.launch(Reading::Again);
    }

    pub fn older(self: &Rc<Self>) {
        if !self.loading.get() {
            self.launch(Reading::Older);
        }
    }

    pub fn retry(self: &Rc<Self>) {
        self.launch(self.last.get());
    }

    fn launch(self: &Rc<Self>, what: Reading) {
        let discussion = self.clone();
        glib::spawn_future_local(async move { discussion.read(what).await });
    }

    async fn read(&self, what: Reading) {
        let _alone = self.reading.lock().await;
        let oldest = self.oldest();
        if matches!(what, Reading::Older) && !(self.more.get() && oldest.is_some()) {
            return;
        }
        self.loading.set(true);
        self.last.set(what);
        self.failure.set(None);
        self.meanwhile.take();
        let page = match what {
            Reading::Again => self.reread().await,
            Reading::Older => self.pages.ask(oldest).await,
        };
        match page {
            Ok(page) => {
                page.messages.into_iter().for_each(|one| self.keep(one));
                self.meanwhile.borrow().iter().for_each(|news| self.learn(news));
                self.more.set(page.more);
                self.refresh();
            }
            Err(Failure::Refused { code }) => self.failure.set(Some(code)),
        }
        self.loading.set(false);
    }

    async fn reread(&self) -> Result<Page, Failure> {
        let count = self.messages.get().len();
        if count == 0 {
            self.pages.kept().await?.messages.into_iter().for_each(|one| self.keep(one));
            self.meanwhile.borrow().iter().for_each(|news| self.learn(news));
            self.refresh();
        }
        let oldest = self.oldest().unwrap_or(i64::MAX);
        let first = |page: &Page| page.messages.first().and_then(|one| one.seq);
        let mut page = self.pages.ask(None).await?;
        while page.more
            && page.messages.len() < count + PAGE_LENGTH
            && first(&page).is_some_and(|first| first > oldest)
        {
            let mut before = self.pages.ask(first(&page)).await?;
            before.messages.append(&mut page.messages);
            page = before;
        }
        self.known.take();
        Ok(page)
    }

    fn oldest(&self) -> Option<i64> {
        self.messages.get().first().and_then(|one| one.message.seq)
    }

    pub fn heard(self: &Rc<Self>, news: &News) {
        if self.loading.get() {
            self.meanwhile.borrow_mut().push(news.clone());
        }
        self.learn(news);
        self.refresh();
        if news.reload.contains(&self.id) {
            self.load();
        }
    }

    /// Montre le message tout de suite, même si le moteur est occupé.
    pub async fn send(
        &self,
        text: &str,
        sent: impl Future<Output = Result<Message, Failure>>,
    ) -> Result<(), Failure> {
        let key = format!("written-{}", self.written.replace(self.written.get() + 1));
        let message = Message {
            id: key.clone(),
            seq: None,
            from_me: true,
            at: None,
            text: text.trim().to_owned(),
            content: Content::Text,
            lasts: None,
            edited: false,
            reply_to: None,
            reactions: Vec::new(),
            state: State::Pending,
        };
        let shown = Shown { message, key: key.clone(), unsaved: true };
        self.sending.borrow_mut().push(shown);
        self.refresh();
        let sent = sent.await;
        if let Ok(message) = &sent {
            self.keys.borrow_mut().insert(message.id.clone(), key.clone());
            // Le moteur a pu dire entre-temps qu'il était arrivé.
            let is_known = self.known.borrow().iter().any(|one| one.id == message.id);
            if !is_known {
                self.keep(message.clone());
            }
        }
        self.sending.borrow_mut().retain(|one| one.key != key);
        self.refresh();
        sent.map(drop)
    }

    pub fn forget(&self, message: &str) {
        self.known.borrow_mut().retain(|one| one.id != message);
        self.refresh();
    }

    fn keep(&self, message: Message) {
        let mut known = self.known.borrow_mut();
        match known.iter_mut().find(|one| one.id == message.id) {
            Some(before) => *before = message,
            None => known.push(message),
        }
    }

    fn learn(&self, news: &News) {
        for told in news.messages.iter().filter(|told| told.conversation == self.id) {
            self.keep(told.message.clone());
        }
        for change in news.changes.iter().filter(|change| change.conversation == self.id) {
            let mut known = self.known.borrow_mut();
            if let Some(message) = known.iter_mut().find(|one| one.id == change.message) {
                apply(message, change);
            }
        }
    }

    fn refresh(&self) {
        let mut settled = self.known.borrow().clone();
        settled.sort_by_key(|message| message.seq.unwrap_or(i64::MAX));
        let keys = self.keys.borrow();
        let settled = settled.into_iter().map(|message| match keys.get(&message.id) {
            Some(key) => Shown { key: key.clone(), message, unsaved: false },
            None => Shown::from(message),
        });
        let all = settled.chain(self.sending.borrow().iter().cloned()).collect();
        drop(keys);
        self.messages.set(Rc::new(all));
    }
}

/// Ce que fait `Change::apply` dans le noyau, pour les messages déjà à l'écran. On ne modifie
/// et ne supprime que ce qu'on a écrit.
fn apply(message: &mut Message, change: &ToldChange) {
    if message.content == Content::Deleted {
        return;
    }
    match &change.what {
        What::Reaction { emoji } => {
            message.reactions.retain(|one| one.from_me != change.from_me);
            let now = emoji.clone().map(|emoji| Reaction { from_me: change.from_me, emoji });
            message.reactions.extend(now);
            // L'ami d'abord.
            message.reactions.sort_by_key(|one| one.from_me);
        }
        _ if message.from_me != change.from_me => {}
        What::Edited { text } => {
            message.text.clone_from(text);
            message.content = Content::Text;
            message.edited = true;
        }
        What::Deleted => {
            message.text.clear();
            message.content = Content::Deleted;
            message.lasts = None;
            message.edited = false;
            message.reply_to = None;
            message.reactions.clear();
        }
    }
}
