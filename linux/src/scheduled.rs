//! Les messages programmés d'une discussion.

use std::{
    cell::Cell,
    rc::{Rc, Weak},
};

use gtk::glib;
use messagerie_app::{Content, Draft, Message, News, Posted};

use crate::{
    dates,
    live::Live,
    session::{Ear, Session},
    words,
};

pub struct Scheduled {
    me: Weak<Self>,
    session: Rc<Session>,
    id: String,
    /// Par heure. `None` tant que rien n'a été lu.
    pub messages: Live<Option<Rc<Vec<Message>>>>,
    /// Le code de l'erreur, si la liste n'a pas pu être lue.
    pub failure: Live<Option<String>>,
    /// Ce qui vient d'arriver à un message.
    pub notice: Live<Option<String>>,
    /// Seule la dernière lecture compte.
    readings: Cell<usize>,
}

impl Ear for Scheduled {
    fn heard(&self, news: &News) {
        if news.reload.contains(&self.id) {
            self.read();
        }
    }

    fn posted(&self, posted: &Posted) {
        if posted.conversation == self.id && posted.message.at.is_some() {
            self.read();
        }
    }
}

impl Scheduled {
    /// Il entend ce qui arrive tant qu'il existe.
    pub fn new(session: &Rc<Session>, id: &str) -> Rc<Self> {
        let scheduled = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            session: session.clone(),
            id: id.to_owned(),
            messages: Live::default(),
            failure: Live::default(),
            notice: Live::default(),
            readings: Cell::default(),
        });
        session.listens(&scheduled);
        scheduled
    }

    pub fn read(&self) {
        let Some(scheduled) = self.me.upgrade() else { return };
        glib::spawn_future_local(async move { scheduled.reading().await });
    }

    async fn reading(&self) {
        let reading = self.readings.get() + 1;
        self.readings.set(reading);
        let id = self.id.clone();
        let found = self.session.attempt(async |engine| engine.scheduled(id).await).await;
        let (all, failure) = match found {
            Ok(found) => (found, None),
            // Sans réseau, ce que cet ordinateur n'a pas encore pu envoyer.
            Err(code) => {
                let id = self.id.clone();
                let here = self.session.attempt(async |engine| engine.scheduled_here(id).await);
                let here = here.await.unwrap_or_default();
                let mut all = self.messages.get().map(|all| all.to_vec()).unwrap_or_default();
                all.retain(|one| here.iter().all(|other| other.id != one.id));
                all.extend(here);
                all.sort_by_key(|one| one.at);
                (all, Some(code))
            }
        };
        if reading == self.readings.get() {
            self.messages.set(Some(Rc::new(all)));
            self.failure.set(failure);
        }
    }

    /// Ce que le serveur a accepté se voit tout de suite, sans attendre de relire.
    fn settle(&self, message: &Message, told: &str) {
        self.notice.set(Some(told.to_owned()));
        let left = self.messages.get().map(|all| {
            Rc::new(all.iter().filter(|one| one.id != message.id).cloned().collect::<Vec<_>>())
        });
        self.messages.set(left);
        self.read();
    }

    /// Il n'est plus dans la liste : parti, ou supprimé ailleurs.
    async fn gone(&self, message: &Message) {
        let (id, one) = (self.id.clone(), message.id.clone());
        let found = self.session.attempt(async |engine| engine.find(id, vec![one]).await).await;
        let is_sent = found.is_ok_and(|found| !found.is_empty());
        self.settle(message, if is_sent { words::TOO_LATE } else { words::REMOVED_ELSEWHERE });
    }

    /// Sans heure, il part tout de suite. L'erreur est un code.
    pub async fn change(
        &self,
        message: &Message,
        text: &str,
        at: Option<i64>,
    ) -> Result<(), String> {
        self.notice.set(None);
        let file = match &message.content {
            Content::File { file } => Some(file.clone()),
            _ => None,
        };
        let draft = Draft { text: text.to_owned(), file, reply_to: message.reply_to.clone(), at };
        let (id, to) = (self.id.clone(), message.id.clone());
        let changed = self.session.attempt(async |engine| engine.reschedule(id, to, draft).await);
        match (changed.await, at) {
            (Err(code), _) if code == "message_gone" => self.gone(message).await,
            (Err(code), _) => return Err(code),
            (Ok(()), None) => self.settle(message, words::SENT),
            (Ok(()), Some(at)) => {
                let moment = dates::moment(at, dates::now());
                self.notice.set(Some(words::will_leave(&moment)));
                self.read();
            }
        }
        Ok(())
    }

    /// L'erreur est un code.
    pub async fn remove(&self, message: &Message) -> Result<(), String> {
        self.notice.set(None);
        let (id, to) = (self.id.clone(), message.id.clone());
        match self.session.attempt(async |engine| engine.unschedule(id, to).await).await {
            Err(code) if code == "message_gone" => self.gone(message).await,
            Err(code) => return Err(code),
            Ok(()) => self.settle(message, words::MESSAGE_REMOVED),
        }
        Ok(())
    }
}
