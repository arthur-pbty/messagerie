//! Les nouveaux messages, quand l'app n'est pas sous les yeux.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use messagerie_app::{Content, Message, News, Outcome, Told};

use crate::{rows, words};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    /// Elle s'affiche, avec un son.
    Loud,
    /// Elle s'affiche, sans un bruit.
    Quiet,
    /// Elle change là où elle est.
    Silent,
}

/// Une discussion où il y a du nouveau. Jamais ce qui y est écrit : le bureau peut garder les
/// notifications en clair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub id: String,
    pub name: String,
    pub text: String,
    pub how: Manner,
}

/// Là où le bureau range les notifications.
pub trait Board {
    /// Prend la place de celle de la même discussion.
    fn show(&self, notice: &Notice);

    fn remove(&self, id: &str);
}

/// Où en est une discussion.
#[derive(Default)]
struct Known {
    /// Le dernier message de l'ami, vu ou annoncé.
    last: Option<i64>,
    /// L'ami a appelé, et n'a rien envoyé depuis.
    call: Option<String>,
    shown: Option<Notice>,
}

pub struct Notices {
    board: Rc<dyn Board>,
    known: RefCell<HashMap<String, Known>>,
    /// L'app vient de s'ouvrir, ou de changer de compte.
    first: Cell<bool>,
}

/// L'ami nous a dit quelque chose.
fn is_told(message: &Message) -> bool {
    !message.from_me
        && message.seq.is_some()
        && match &message.content {
            Content::Deleted => false,
            // Refusé, ou pris sur un autre appareil : rien n'a été manqué.
            Content::Call { outcome, .. } => *outcome == Outcome::Missed,
            _ => true,
        }
}

fn of<'a>(all: &'a [Told], id: &str) -> impl Iterator<Item = &'a Message> {
    all.iter()
        .filter(move |told| told.conversation == id)
        .map(|told| &told.message)
        .filter(|message| is_told(message))
}

impl Notices {
    pub fn new(board: Rc<dyn Board>) -> Self {
        Self { board, known: RefCell::default(), first: Cell::new(true) }
    }

    /// `telling` : la personne veut être prévenue, et n'est pas devant l'app.
    pub fn heard(&self, news: &News, telling: bool) {
        let mut known = self.known.borrow_mut();
        known.retain(|id, place| {
            let stays = news.conversations.iter().any(|one| one.id == *id);
            if !stays {
                self.quiet(id, place);
            }
            stays
        });
        for one in &news.conversations {
            let place = known.entry(one.id.clone()).or_default();
            // Le moteur dit parfois qu'il y a un message avant de dire lequel.
            let newest = of(&news.messages, &one.id)
                .chain(of(&news.missed, &one.id))
                .chain(one.last.iter().filter(|message| is_told(message)))
                .max_by_key(|message| message.seq);
            let top = newest.and_then(|message| message.seq);
            if one.unread == 0 {
                // Arrivé après que le serveur a compté : la nouvelle suivante dira s'il est lu.
                if of(&news.messages, &one.id).any(|message| message.seq > place.last) {
                    continue;
                }
                place.last = place.last.max(top);
                self.quiet(&one.id, place);
                continue;
            }
            let is_new = top > place.last;
            if let Some(newest) = newest.filter(|_| is_new) {
                place.last = top;
                let is_call = matches!(newest.content, Content::Call { .. });
                place.call = is_call.then(|| words::summary(newest));
            }
            let text = match (one.unread, &place.call) {
                (2.., _) => words::unread(one.unread),
                (_, Some(call)) => call.clone(),
                _ => words::NEW_MESSAGE.to_owned(),
            };
            let how = if self.first.get() { Manner::Quiet } else { Manner::Loud };
            let said = Notice { id: one.id.clone(), name: rows::name(one).to_owned(), text, how };
            let changed = |shown: &Notice| (&shown.name, &shown.text) != (&said.name, &said.text);
            if telling && is_new {
                self.show(place, said);
            } else if place.shown.as_ref().is_some_and(changed) {
                self.show(place, Notice { how: Manner::Silent, ..said });
            }
        }
        if news.known {
            self.first.set(false);
        }
    }

    /// L'app est sous les yeux : il n'y a plus rien à annoncer.
    pub fn seen(&self) {
        for (id, place) in self.known.borrow_mut().iter_mut() {
            self.quiet(id, place);
        }
    }

    /// Le compte est parti.
    pub fn forget(&self) {
        self.seen();
        self.known.take();
        self.first.set(true);
    }

    fn show(&self, place: &mut Known, notice: Notice) {
        self.board.show(&notice);
        place.shown = Some(notice);
    }

    fn quiet(&self, id: &str, place: &mut Known) {
        if place.shown.take().is_some() {
            self.board.remove(id);
        }
    }
}
