//! Le fichier d'un message à l'écran : à demander, en route, ou là.

use std::{
    cell::Cell,
    fmt,
    path::Path,
    rc::{Rc, Weak},
    sync::Arc,
};

use gtk::gio;
use messagerie_app::{Contents, File, Message};

use crate::{files, live::Live, session::Session, words};

/// Au-delà, la personne décide.
pub const LARGEST_UNASKED: i64 = 10 * 1024 * 1024;

pub struct Shelved {
    /// La session le garde : il ne la garde pas.
    session: Weak<Session>,
    pub conversation: String,
    pub message: Message,
    pub file: File,
    /// Où en est son envoi ou sa réception, de 0 à 1.
    pub done: Live<f32>,
    pub arriving: Live<bool>,
    /// Le code de l'erreur.
    pub failure: Live<Option<String>>,
    /// Ce qu'il y a à dire de son enregistrement.
    pub told: Live<Option<String>>,
    /// Cet ordinateur ne sait pas le montrer, ou il est piégé.
    pub broken: Live<bool>,
    saving: Cell<bool>,
}

/// Toujours le même pour un même message.
impl PartialEq for Shelved {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Shelved {}

impl fmt::Debug for Shelved {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.debug_tuple("Shelved").field(&self.message.id).finish()
    }
}

impl Shelved {
    pub(crate) fn new(
        session: &Rc<Session>,
        conversation: &str,
        message: &Message,
        file: File,
    ) -> Rc<Self> {
        Rc::new(Self {
            session: Rc::downgrade(session),
            conversation: conversation.to_owned(),
            message: message.clone(),
            done: Live::new(session.progress_of(&file.id)),
            file,
            arriving: Live::default(),
            failure: Live::default(),
            told: Live::default(),
            broken: Live::default(),
            saving: Cell::default(),
        })
    }

    /// Il arrive sans qu'on le demande.
    pub fn is_light(&self) -> bool {
        self.file.size <= LARGEST_UNASKED
    }

    pub fn is_here(&self) -> bool {
        self.open().is_some()
    }

    /// De quoi le lire. `None` : il n'est pas ici.
    pub fn open(&self) -> Option<Arc<Contents>> {
        self.session.upgrade()?.contents(&self.file)
    }

    /// `true` : il est ici. Arrêté, il reprendra au même endroit.
    pub async fn load(&self) -> bool {
        if self.is_here() {
            return true;
        }
        let Some(session) = self.session.upgrade() else { return false };
        self.done.set(session.progress_of(&self.file.id));
        self.failure.set(None);
        self.arriving.set(true);
        let (id, message) = (self.conversation.clone(), self.message.clone());
        let loaded = session.attempt(async |engine| engine.download(id, message).await).await;
        self.arriving.set(false);
        self.failure.set(loaded.clone().err().filter(|code| code != "stopped"));
        loaded.is_ok()
    }

    pub async fn stop(&self) {
        if let Some(session) = self.session.upgrade() {
            let stopped = session.attempt(async |engine| {
                engine.stop_download(&self.file.id);
                Ok(())
            });
            // Sans moteur, plus rien n'arrive.
            let _ = stopped.await;
        }
    }

    /// Le copie hors de l'app, une fois arrivé. `named` : le nom de ce dossier, à l'écran.
    pub async fn save(&self, folder: &Path, named: &str) {
        if self.saving.replace(true) {
            return;
        }
        self.told.set(None);
        self.told.set(self.saved(folder, named).await);
        self.saving.set(false);
    }

    async fn saved(&self, folder: &Path, named: &str) -> Option<String> {
        if !self.load().await {
            return self.failure.get().map(|code| words::not_received(&code).to_owned());
        }
        let Some(contents) = self.open() else { return Some(words::SAVE_FAILED.to_owned()) };
        let (folder, name) = (folder.to_owned(), self.file.name.clone());
        let copied = gio::spawn_blocking(move || files::save(&contents, &folder, &name)).await;
        let copied = copied.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        Some(copied.map_or_else(|told| told, |_| words::saved_in(named)))
    }
}
