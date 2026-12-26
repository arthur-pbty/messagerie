//! Envoyer et recevoir des fichiers, sans retenir le reste.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use messagerie_core::{Attachment, AttachmentKind, CLEAR_CHUNK, Error, Transfers};
use messagerie_proto::{ConversationId, MessageId};
use tokio::{
    sync::{Notify, Semaphore},
    task::JoinHandle,
    time::sleep,
};
use zeroize::Zeroizing;

use crate::{
    Content, Engine, Failure, File, Message, Stored,
    engine::{Inside, RETRIES, RUNTIME, conversation},
    http::Http,
    shelf::{Place, Reader, Shelf, Writer, blocks},
};

const LONGEST_CHUNK: Duration = Duration::from_secs(60);
/// Le serveur redémarre peut-être. Ensuite, il est vraiment en panne.
const SERVER_RETRIES: usize = 4;
/// Ce que les fichiers reçus prennent au plus sur l'appareil.
pub(crate) const LARGEST_SHELF: u64 = 500 * 1024 * 1024;
const LARGEST_FILE: u64 = 100 * 1024 * 1024;
/// Quel fichier porte ce message.
const HOLDS: &str = "holds/";

/// Deux transferts à la fois dans chaque sens. Les autres attendent leur tour.
pub(crate) struct Lanes {
    pub sending: Semaphore,
    receiving: Semaphore,
    arriving: Mutex<HashMap<String, Arc<Turn>>>,
}

/// Un fichier demandé deux fois n'arrive qu'une.
#[derive(Default)]
struct Turn {
    alone: tokio::sync::Mutex<()>,
    stopped: Notify,
}

impl Default for Lanes {
    fn default() -> Self {
        Self {
            sending: Semaphore::new(2),
            receiving: Semaphore::new(2),
            arriving: Mutex::default(),
        }
    }
}

/// Recommence tant que le réseau manque. `$again` dit si c'est un nouvel essai.
macro_rules! insist {
    ($inside:expr, $again:ident => $work:expr) => {{
        let inside: &Inside = $inside;
        let mut failures = 0;
        loop {
            let $again = failures > 0;
            let done: Result<_, Error> = $work;
            match done {
                Err(Error::Network) => {}
                Err(Error::Server) if failures < SERVER_RETRIES => {}
                done => break done,
            }
            tokio::select! {
                () = inside.returned.notified() => {}
                () = sleep(RETRIES[failures.min(RETRIES.len() - 1)]) => {}
            }
            failures += 1;
        }
    }};
}

impl Inside {
    async fn transfers(&self) -> Result<Transfers<Http>, Error> {
        let core = self.core.lock().await;
        core.transfers(self.aside(LONGEST_CHUNK)).ok_or(Error::SessionRevoked)
    }

    /// Envoie un fichier gardé ici, et rend de quoi le joindre à un message.
    pub async fn upload(
        &self,
        to: &ConversationId,
        stored: &str,
        size: u64,
        name: &str,
        kind: AttachmentKind,
    ) -> Result<Attachment, Error> {
        let _turn = self.lanes.sending.acquire().await.map_err(|_| Error::Server)?;
        self.listener.progress(stored.to_owned(), 0.0);
        let transfers = self.transfers().await?;
        let mut reader = self.shelf.reader(stored, size).ok_or(Error::InvalidFile)?;
        let mut upload = insist!(self, _again => transfers.start(to, size).await)?;
        let count = blocks(size);
        for place in 0..count {
            insist!(self, again => if again {
                transfers.resend(&mut upload).await
            } else {
                transfers.push(&mut upload, reader.block(place)?).await
            })?;
            self.listener.progress(stored.to_owned(), (place + 1) as f32 / count as f32);
        }
        upload.finish(name, kind)
    }

    /// Reçoit la suite d'un fichier, là où elle s'était arrêtée.
    async fn fetch(&self, file: &Attachment, place: Place) -> Result<(), Error> {
        let id = file.id.to_string();
        if self.shelf.reader(&id, file.size).is_some() {
            return Ok(());
        }
        let _turn = self.lanes.receiving.acquire().await.map_err(|_| Error::Server)?;
        self.listener.progress(id.clone(), 0.0);
        let transfers = self.transfers().await?;
        let mut writer = self.shelf.writer(&id, Place::Partial)?;
        let count = file.chunks();
        while writer.blocks() < count {
            let bytes = insist!(self, _again => transfers.pull(file, writer.blocks()).await)?;
            writer.write(&bytes)?;
            self.listener.progress(id.clone(), writer.blocks() as f32 / count as f32);
        }
        writer.finish()?;
        self.shelf.settle(&id, place)?;
        self.shelf.shrink(LARGEST_SHELF);
        Ok(())
    }

    /// Ce message porte ce fichier, gardé ici : il disparaîtra avec lui.
    pub fn hold(&self, conversation: &str, message: &str, file: &str) {
        let value = Zeroizing::new(file.as_bytes().to_vec());
        let _ = self.disk.put(format!("{HOLDS}{conversation}/{message}"), Some(value));
    }

    fn holds(&self, conversation: &str, message: &str) -> bool {
        let held = self.disk.list(&format!("{HOLDS}{conversation}/{message}"));
        held.is_ok_and(|held| !held.is_empty())
    }

    /// Les messages de cette discussion dont le fichier est ici.
    pub fn held(&self, conversation: &str) -> Vec<MessageId> {
        let prefix = format!("{HOLDS}{conversation}/");
        let held = self.disk.list(&prefix).unwrap_or_default();
        held.iter().filter_map(|(key, _)| key.strip_prefix(&prefix)?.parse().ok()).collect()
    }

    /// Oublie le fichier de ce message, ou tous ceux de la discussion.
    pub fn release(&self, conversation: &str, message: Option<&str>) {
        let prefix = format!("{HOLDS}{conversation}/{}", message.unwrap_or_default());
        for (key, file) in self.disk.list(&prefix).unwrap_or_default() {
            self.shelf.forget(&String::from_utf8_lossy(&file));
            let _ = self.disk.put(key, None);
        }
    }
}

#[uniffi::export]
impl Engine {
    /// Commence à garder un fichier choisi ou enregistré, chiffré, en attendant `post`.
    pub fn store(&self) -> Result<Arc<Storing>, Failure> {
        let id = MessageId::random().to_string();
        let writer = self.0.shelf.writer(&id, Place::Leaving)?;
        let state = Some(Filling { writer, waiting: Zeroizing::default(), size: 0 });
        Ok(Arc::new(Storing { id, shelf: self.0.shelf.clone(), state: Mutex::new(state) }))
    }

    /// Il ne partira finalement pas.
    pub fn forget_stored(&self, stored: String) {
        self.0.shelf.forget_at(&stored, Place::Leaving);
    }

    /// Reçoit le fichier de ce message. Annuler l'appel arrête le transfert, qui
    /// reprendra au même endroit.
    pub async fn download(&self, id: String, message: Message) -> Result<(), Failure> {
        let inside = self.0.clone();
        let work = async move {
            conversation(&id)?;
            let Content::File { file } = message.content else { return Err(Error::InvalidFile) };
            let file = Attachment::try_from(file)?;
            let name = file.id.to_string();
            let turn = {
                let mut arriving = lock(&inside.lanes.arriving);
                arriving.retain(|_, turn| Arc::strong_count(turn) > 1);
                arriving.entry(name.clone()).or_default().clone()
            };
            let arriving = async {
                let _alone = turn.alone.lock().await;
                let place = if message.lasts.is_some() { Place::Brief } else { Place::Received };
                // Avant : à moitié reçu, il doit aussi disparaître avec son message.
                inside.hold(&id, &message.id, &name);
                inside.fetch(&file, place).await?;
                if !inside.holds(&id, &message.id) {
                    inside.shelf.forget(&name);
                    return Err(Error::MessageGone);
                }
                Ok(true)
            };
            tokio::select! {
                () = turn.stopped.notified() => Ok(false),
                done = arriving => done,
            }
        };
        let done = Aborted(RUNTIME.spawn(work)).finish().await;
        if matches!(done, Err(Error::SessionRevoked)) {
            self.0.hurry();
        }
        if done? { Ok(()) } else { Err(Failure::Refused { code: "stopped".to_owned() }) }
    }

    /// Arrête la réception de ce fichier, là où une app ne peut pas abandonner son appel.
    /// `download` répond alors « stopped », et reprendra au même endroit.
    pub fn stop_download(&self, file: &str) {
        if let Some(turn) =
            checked(file).and_then(|id| lock(&self.0.lanes.arriving).get(&id).cloned())
        {
            turn.stopped.notify_waiters();
        }
    }

    /// De quoi lire un fichier déjà ici. `None` : il faut d'abord `download`.
    pub fn contents(&self, file: File) -> Option<Arc<Contents>> {
        let reader = self.0.shelf.reader(&checked(&file.id)?, u64::try_from(file.size).ok()?)?;
        Some(Arc::new(Contents(Mutex::new(reader))))
    }
}

/// Le nom d'un fichier de l'appareil : jamais un chemin.
pub(crate) fn checked(id: &str) -> Option<String> {
    // Les deux sortes d'ID s'écrivent pareil.
    id.parse::<MessageId>().ok().map(|id| id.to_string())
}

/// Un fichier que l'app est en train de garder. Abandonné avant `finish`, il s'efface.
#[derive(uniffi::Object)]
pub struct Storing {
    id: String,
    shelf: Shelf,
    state: Mutex<Option<Filling>>,
}

struct Filling {
    writer: Writer,
    waiting: Zeroizing<Vec<u8>>,
    size: u64,
}

#[uniffi::export]
impl Storing {
    pub fn write(&self, bytes: Vec<u8>) -> Result<(), Failure> {
        let mut state = lock(&self.state);
        let filling = state.as_mut().ok_or(Error::InvalidFile)?;
        filling.size += bytes.len() as u64;
        if filling.size > LARGEST_FILE {
            return Err(Error::FileTooLarge.into());
        }
        filling.waiting.extend_from_slice(&bytes);
        while filling.waiting.len() >= CLEAR_CHUNK {
            let rest = filling.waiting.split_off(CLEAR_CHUNK);
            filling.writer.write(&filling.waiting)?;
            filling.waiting = Zeroizing::new(rest);
        }
        Ok(())
    }

    pub fn finish(&self) -> Result<Stored, Failure> {
        let Filling { mut writer, waiting, size } =
            lock(&self.state).take().ok_or(Error::InvalidFile)?;
        let kept = if waiting.is_empty() && size > 0 { Ok(()) } else { writer.write(&waiting) };
        if let Err(error) = kept.and_then(|()| writer.finish()) {
            self.shelf.forget_at(&self.id, Place::Leaving);
            return Err(error.into());
        }
        Ok(Stored { id: self.id.clone(), size: crate::shown::place(size) })
    }
}

impl Drop for Storing {
    fn drop(&mut self) {
        if lock(&self.state).is_some() {
            self.shelf.forget_at(&self.id, Place::Leaving);
        }
    }
}

/// Un fichier de l'appareil, à lire où l'on veut.
#[derive(uniffi::Object)]
pub struct Contents(Mutex<Reader>);

#[uniffi::export]
impl Contents {
    pub fn size(&self) -> i64 {
        crate::shown::place(lock(&self.0).size())
    }

    /// Au plus `length` octets, à partir de `at`. Vide à la fin.
    pub fn read(&self, at: i64, length: i32) -> Result<Vec<u8>, Failure> {
        let (at, length) = (u64::try_from(at).unwrap_or(0), usize::try_from(length).unwrap_or(0));
        Ok(lock(&self.0).read(at, length)?)
    }
}

/// Un travail qui s'arrête quand plus personne ne l'attend.
struct Aborted<R>(JoinHandle<Result<R, Error>>);

impl<R> Aborted<R> {
    async fn finish(mut self) -> Result<R, Error> {
        (&mut self.0).await.unwrap_or(Err(Error::Server))
    }
}

impl<R> Drop for Aborted<R> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
