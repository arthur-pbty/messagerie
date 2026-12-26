//! Les messages d'une discussion ouverte.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    pin::Pin,
    rc::{Rc, Weak},
};

use gtk::glib;
use messagerie_app::{
    Content, Failure, Message, News, Page, Posted, Reaction, State, Told, ToldChange, What,
};
use tokio::sync::{Mutex, Notify};

use crate::{
    live::Live,
    rows::{Quote, Shown},
    words,
};

/// Une relecture reprend tout ce qui était à l'écran, et jusqu'à autant de nouveaux.
const PAGE_LENGTH: usize = 50;

pub type Answer<T> = Pin<Box<dyn Future<Output = Result<T, Failure>>>>;

/// D'où viennent les messages.
pub trait Pages {
    /// Une page de messages, avant celui-ci.
    fn ask(&self, before: Option<i64>) -> Answer<Page>;

    /// Ce que l'appareil a gardé, à montrer en attendant `ask`.
    fn kept(&self) -> Answer<Page>;

    /// Ceux de ces messages qui existent encore.
    fn find(&self, messages: Vec<String>) -> Answer<Vec<Message>>;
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
    me: Weak<Self>,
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
    /// Décidés à l'instant, pas encore enregistrés par le moteur.
    acting: RefCell<Vec<(usize, ToldChange)>>,
    /// Cités, mais pas à l'écran. `None` : introuvable.
    quotes: RefCell<HashMap<String, Option<Message>>>,
    /// Les messages sont les mêmes, mais pas ceux qu'ils citent.
    requoted: Cell<bool>,
    /// Déjà demandés.
    wanted: RefCell<HashSet<String>>,
    /// Celui auquel la personne est en train de répondre.
    answered: RefCell<Option<String>>,
    /// Une lecture à la fois : la seconde part de ce que la première a trouvé.
    reading: Mutex<()>,
    /// Demandées, pas encore finies.
    ongoing: Cell<usize>,
    settled: Notify,
    /// La dernière, à refaire si elle a échoué.
    last: Cell<Reading>,
    /// Ce qui est arrivé pendant cette lecture.
    meanwhile: RefCell<Vec<News>>,
}

impl Discussion {
    pub fn new(id: &str, pages: impl Pages + 'static) -> Rc<Self> {
        Rc::new_cyclic(|me| Self {
            me: me.clone(),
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
            acting: RefCell::default(),
            quotes: RefCell::default(),
            requoted: Cell::default(),
            wanted: RefCell::default(),
            answered: RefCell::default(),
            reading: Mutex::default(),
            ongoing: Cell::default(),
            settled: Notify::new(),
            last: Cell::default(),
            meanwhile: RefCell::default(),
        })
    }

    /// Relit tout ce qui était à l'écran.
    pub fn load(&self) {
        self.launch(Reading::Again);
    }

    pub fn older(&self) {
        if !self.loading.get() {
            self.launch(Reading::Older);
        }
    }

    pub fn retry(&self) {
        self.launch(self.last.get());
    }

    fn launch(&self, what: Reading) {
        let Some(discussion) = self.me.upgrade() else { return };
        self.ongoing.set(self.ongoing.get() + 1);
        glib::spawn_future_local(async move {
            discussion.read(what).await;
            discussion.ongoing.set(discussion.ongoing.get() - 1);
            discussion.settled.notify_waiters();
        });
    }

    /// Lit les pages d'avant jusqu'à ce message. `false` s'il n'y est pas.
    pub async fn reach(&self, message: &str) -> bool {
        while self.ongoing.get() > 0 {
            self.settled.notified().await;
        }
        while !self.known.borrow().iter().any(|one| one.id == message) {
            let first = self.oldest();
            self.read(Reading::Older).await;
            if self.oldest() == first {
                return false;
            }
        }
        true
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
        self.quotes.take();
        Ok(page)
    }

    fn oldest(&self) -> Option<i64> {
        self.messages.get().first().and_then(|one| one.message.seq)
    }

    pub fn heard(&self, news: &News) {
        if self.loading.get() {
            self.meanwhile.borrow_mut().push(news.clone());
        }
        self.learn(news);
        self.refresh();
        if news.reload.contains(&self.id) {
            self.load();
        }
    }

    /// Un fichier est parti : son message prend la place de l'envoi.
    pub fn posted(&self, posted: &Posted) {
        // Programmé, il n'est pas encore dans la discussion.
        if posted.conversation != self.id || posted.message.at.is_some() {
            return;
        }
        let Posted { outgoing, message, .. } = posted;
        self.keys.borrow_mut().insert(message.id.clone(), outgoing.clone());
        let news = News {
            account: None,
            known: true,
            conversations: Vec::new(),
            messages: vec![Told { conversation: self.id.clone(), message: message.clone() }],
            changes: Vec::new(),
            reload: Vec::new(),
            missed: Vec::new(),
            typing: Vec::new(),
            online: true,
        };
        self.heard(&news);
    }

    /// Montre ce changement tout de suite, et le défait s'il n'a pas pu être enregistré.
    pub async fn change(
        &self,
        message: &str,
        what: What,
        save: impl Future<Output = Result<(), Failure>>,
    ) -> Result<(), Failure> {
        let (conversation, message) = (self.id.clone(), message.to_owned());
        let change = ToldChange { conversation, message, from_me: true, what };
        let mine = self.next();
        self.acting.borrow_mut().push((mine, change.clone()));
        self.refresh();
        let saved = save.await;
        if saved.is_ok() {
            self.apply(&change);
        }
        self.acting.borrow_mut().retain(|(one, _)| *one != mine);
        self.refresh();
        saved
    }

    fn next(&self) -> usize {
        self.written.replace(self.written.get() + 1)
    }

    /// Montre le message tout de suite, même si le moteur est occupé.
    pub async fn send(
        &self,
        text: &str,
        reply_to: Option<String>,
        sent: impl Future<Output = Result<Message, Failure>>,
    ) -> Result<(), Failure> {
        let key = format!("written-{}", self.next());
        let message = Message {
            id: key.clone(),
            seq: None,
            from_me: true,
            at: None,
            text: text.trim().to_owned(),
            content: Content::Text,
            lasts: None,
            edited: false,
            reply_to,
            reactions: Vec::new(),
            state: State::Pending,
        };
        let shown = Shown { unsaved: true, ..Shown::from(message) };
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
            self.apply(change);
        }
    }

    fn apply(&self, change: &ToldChange) {
        self.known.borrow_mut().iter_mut().for_each(|one| apply(one, change));
        if let Some(Some(quote)) = self.quotes.borrow_mut().get_mut(&change.message) {
            apply(quote, change);
            self.requoted.set(true);
        }
    }

    /// Le message cité. `None` : pas trouvé, ou pas encore.
    pub fn quoted(&self, message: &str) -> Option<Message> {
        let all = self.messages.get();
        let here = all.iter().map(|one| &one.message).find(|one| one.id == message).cloned();
        here.or_else(|| self.quotes.borrow().get(message).cloned().flatten())
    }

    /// Ce qu'on montre du message cité.
    pub fn quote(&self, message: &str, friend: &str) -> Quote {
        let id = message.to_owned();
        if let Some(said) = self.quoted(message) {
            let author = if said.from_me { words::ME } else { friend };
            return Quote { id, author: Some(author.to_owned()), said: words::summary(&said) };
        }
        let is_lost = self.quotes.borrow().contains_key(message);
        let said = if is_lost { words::LOST_QUOTE } else { "" };
        Quote { id, author: None, said: said.to_owned() }
    }

    /// La personne répond à ce message, ou à aucun.
    pub fn answers(&self, message: Option<&str>) {
        self.answered.replace(message.map(str::to_owned));
        self.find_quoted();
    }

    fn find_quoted(&self) {
        let is_known = |id: &String| {
            self.known.borrow().iter().any(|one| one.id == *id)
                || self.quotes.borrow().contains_key(id)
                || self.wanted.borrow().contains(id)
        };
        let all = self.messages.get();
        let answered = self.answered.borrow().clone();
        let cited = all.iter().filter_map(|one| one.message.reply_to.clone()).chain(answered);
        let mut missing: Vec<String> = Vec::new();
        for one in cited {
            if !is_known(&one) && !missing.contains(&one) {
                missing.push(one);
            }
        }
        let Some(discussion) = self.me.upgrade().filter(|_| !missing.is_empty()) else { return };
        self.wanted.borrow_mut().extend(missing.iter().cloned());
        glib::spawn_future_local(async move {
            let found = discussion.pages.find(missing.clone()).await;
            discussion.wanted.borrow_mut().retain(|one| !missing.contains(one));
            // Sinon, un nouvel essai viendra avec la prochaine nouveauté.
            if let Ok(found) = found {
                for one in missing {
                    let quote = found.iter().find(|message| message.id == one).cloned();
                    discussion.quotes.borrow_mut().insert(one, quote);
                }
                discussion.messages.tell();
            }
        });
    }

    fn refresh(&self) {
        let mut settled = self.known.borrow().clone();
        settled.sort_by_key(|message| message.seq.unwrap_or(i64::MAX));
        for (_, change) in self.acting.borrow().iter() {
            settled.iter_mut().for_each(|one| apply(one, change));
        }
        let keys = self.keys.borrow();
        let settled = settled.into_iter().map(|message| match keys.get(&message.id) {
            Some(key) => Shown { key: key.clone(), ..Shown::from(message) },
            None => Shown::from(message),
        });
        let all = settled.chain(self.sending.borrow().iter().cloned()).collect();
        drop(keys);
        let is_requoted = self.requoted.take();
        if self.messages.replace(Rc::new(all)) || is_requoted {
            self.messages.tell();
        }
        self.find_quoted();
    }
}

/// Ce que fait `Change::apply` dans le noyau, pour les messages déjà à l'écran. On ne modifie
/// et ne supprime que ce qu'on a écrit.
fn apply(message: &mut Message, change: &ToldChange) {
    if message.id != change.message || message.content == Content::Deleted {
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
