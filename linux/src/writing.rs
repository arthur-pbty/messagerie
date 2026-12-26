//! Un message commencé, et les fichiers choisis pour lui.

use std::{cell::Cell, io::Read, rc::Rc, sync::Arc};

use gtk::{gio, glib};
use messagerie_app::{Engine, Failure, FileKind, Prepared};
use tokio::sync::Notify;

use crate::{live::Live, session::Session};

/// Le nombre de fichiers à la fois.
pub const MOST: usize = 10;
const PIECE: u64 = 256 * 1024;

/// Un message commencé.
#[derive(Default)]
pub struct Writing {
    pub text: Live<String>,
    /// Le message auquel il répond.
    pub reply_to: Live<Option<String>>,
    /// Les fichiers à envoyer. Fermée, l'app les oublie.
    pub chosen: Live<Vec<Rc<Chosen>>>,
    /// Ses fichiers se préparent, puis partent : pas deux fois.
    pub leaving: Live<bool>,
}

impl Writing {
    /// Rien d'écrit ni de choisi.
    pub fn is_empty(&self) -> bool {
        self.text.get().trim().is_empty() && self.chosen.get().is_empty()
    }

    /// Un message qui n'est pas parti rend son texte, devant la suite.
    pub fn give_back(&self, written: &str) {
        if written.is_empty() {
            return;
        }
        let since = self.text.get();
        let whole =
            if since.is_empty() { written.to_owned() } else { format!("{written}\n{since}") };
        self.text.set(whole);
    }

    /// Ajoute ce fichier. `false` : il y en a déjà trop.
    pub fn add(&self, one: impl FnOnce() -> Rc<Chosen>) -> bool {
        let mut chosen = self.chosen.get();
        if chosen.len() >= MOST {
            return false;
        }
        chosen.push(one());
        self.chosen.set(chosen);
        true
    }

    /// La personne retire ce fichier.
    pub fn remove(&self, one: &Rc<Chosen>) {
        let mut chosen = self.chosen.get();
        let count = chosen.len();
        chosen.retain(|other| other != one);
        if chosen.len() < count {
            self.chosen.set(chosen);
            one.forget();
        }
    }
}

/// Un fichier prêt à partir. Le moteur le garde déjà, chiffré.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    pub file: Prepared,
    /// Une petite image, en JPEG.
    pub thumbnail: Option<Arc<[u8]>>,
    /// Une photo que cet ordinateur ne sait pas lire : elle garderait son lieu.
    pub unreadable: bool,
}

/// Un fichier choisi, pas encore envoyé. Il se prépare tout de suite.
pub struct Chosen {
    pub name: String,
    session: Rc<Session>,
    pub ready: Live<Option<Ready>>,
    /// Le code de l'erreur, s'il ne peut pas partir.
    pub failure: Live<Option<String>>,
    finished: Cell<bool>,
    finishing: Notify,
}

/// Le même fichier choisi deux fois en fait deux.
impl PartialEq for Chosen {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Chosen {
    /// L'erreur de `prepare` est un code.
    pub fn new(
        name: &str,
        session: &Rc<Session>,
        prepare: impl AsyncFnOnce(Arc<Engine>) -> Result<Ready, String> + 'static,
    ) -> Rc<Self> {
        let chosen = Rc::new(Self {
            name: name.to_owned(),
            session: session.clone(),
            ready: Live::default(),
            failure: Live::default(),
            finished: Cell::default(),
            finishing: Notify::new(),
        });
        let one = chosen.clone();
        glib::spawn_future_local(async move {
            let prepared = one.prepared(prepare).await;
            one.finished.set(true);
            match prepared {
                Ok(ready) => one.ready.set(Some(ready)),
                Err(code) => one.failure.set(Some(code)),
            }
            one.finishing.notify_waiters();
        });
        chosen
    }

    async fn prepared(
        &self,
        prepare: impl AsyncFnOnce(Arc<Engine>) -> Result<Ready, String>,
    ) -> Result<Ready, String> {
        let _turn = self.session.preparing.acquire().await;
        prepare(self.session.attempt(async |engine| Ok(engine)).await?).await
    }

    /// `None` : il ne peut pas partir.
    pub async fn wait(&self) -> Option<Ready> {
        while !self.finished.get() {
            self.finishing.notified().await;
        }
        self.ready.get()
    }

    /// Il ne partira pas.
    pub fn forget(self: &Rc<Self>) {
        let one = self.clone();
        glib::spawn_future_local(async move {
            let Some(ready) = one.wait().await else { return };
            let forgotten = one.session.attempt(async |engine| {
                engine.forget_stored(ready.file.stored.id);
                Ok(())
            });
            // Fermée, l'app l'oublie de toute façon.
            let _ = forgotten.await;
        });
    }

    /// Le moteur garde ce fichier, chiffré, en attendant l'envoi. L'erreur est un code.
    pub async fn keep(
        engine: Arc<Engine>,
        name: &str,
        kind: FileKind,
        mut from: impl Read + Send + 'static,
    ) -> Result<Prepared, String> {
        let kept = gio::spawn_blocking(move || {
            let code = |Failure::Refused { code }| code;
            // Abandonné avant la fin, il s'efface.
            let storing = engine.store().map_err(code)?;
            loop {
                let mut piece = Vec::new();
                // Déplacé, débranché, ou interdit.
                let read = from.by_ref().take(PIECE).read_to_end(&mut piece);
                if read.map_err(|_| "file_unreadable")? == 0 {
                    break storing.finish().map_err(code);
                }
                storing.write(piece).map_err(code)?;
            }
        });
        let stored = kept.await.unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
        Ok(Prepared { stored, name: name.to_owned(), kind })
    }
}
