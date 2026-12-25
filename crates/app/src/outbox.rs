//! Ce qui attend l'envoi d'un fichier. Gardé sur l'appareil : l'envoi reprend même si
//! l'app a été fermée entre-temps.

use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};

use messagerie_core::{Attachment, AttachmentKind, Draft, Error};
use messagerie_proto::{ConversationId, MessageId};
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

use crate::{
    Disk, Engine, Failure, File, FileKind, Message, Outgoing, Post, Posted,
    engine::{Inside, RUNTIME, conversation, finish, message},
    files::{LARGEST_SHELF, checked, lock},
    shelf::Place,
    shown::place,
};

const OUTGOING: &str = "outgoing/";

#[derive(Default)]
pub(crate) struct Outbox {
    /// Dans l'ordre où ils partiront.
    items: Mutex<Vec<Item>>,
    /// L'un d'eux est parti, a échoué, ou a été retiré.
    moved: Notify,
}

#[derive(Clone)]
struct Item {
    key: String,
    saved: Saved,
    cancelled: CancellationToken,
}

#[derive(Clone, Serialize, Deserialize)]
struct Saved {
    conversation: ConversationId,
    text: String,
    file: Option<Kept>,
    reply_to: Option<MessageId>,
    at: Option<i64>,
    failure: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Kept {
    stored: String,
    size: u64,
    name: String,
    kind: AttachmentKind,
    /// Déjà sur le serveur : un nouvel essai ne le renvoie pas.
    uploaded: Option<Attachment>,
}

impl Item {
    fn shown(&self) -> Outgoing {
        let Saved { conversation, text, file, reply_to, at, failure } = &self.saved;
        Outgoing {
            id: self.key.clone(),
            conversation: conversation.to_string(),
            text: text.clone(),
            file: file.as_ref().map(|file| File {
                id: file.stored.clone(),
                key: String::new(),
                size: place(file.size),
                name: file.name.clone(),
                kind: FileKind::from(&file.kind),
            }),
            reply_to: reply_to.map(|id| id.to_string()),
            at: *at,
            failure: failure.clone(),
        }
    }

    fn save(&self, disk: &Disk) -> Result<(), Error> {
        let mut bytes = Zeroizing::default();
        ciborium::into_writer(&self.saved, &mut *bytes).map_err(|_| Error::Storage)?;
        Ok(disk.put(self.key.clone(), Some(bytes))?)
    }
}

impl Outbox {
    pub fn open(disk: &Disk) -> Result<Self, Error> {
        let items = disk.list(OUTGOING)?.into_iter().filter_map(|(key, saved)| {
            let saved = ciborium::from_reader(saved.as_slice()).ok()?;
            Some(Item { key, saved, cancelled: CancellationToken::new() })
        });
        Ok(Self { items: Mutex::new(items.collect()), moved: Notify::new() })
    }

    /// Les fichiers à garder.
    pub fn files(&self) -> BTreeSet<String> {
        let items = lock(&self.items);
        items.iter().filter_map(|item| Some(item.saved.file.as_ref()?.stored.clone())).collect()
    }

    /// Le compte quitte cet appareil, et son disque est déjà vide.
    pub fn clear(&self) {
        lock(&self.items).drain(..).for_each(|item| item.cancelled.cancel());
        self.moved.notify_waiters();
    }

    /// Oublie ce qui partait vers ces discussions, et rend ce qui était gardé pour ça.
    fn abandon(&self, disk: &Disk, gone: &BTreeSet<String>) -> Vec<Item> {
        let mut items = lock(&self.items);
        let (left, kept) = items
            .drain(..)
            .partition(|item: &Item| gone.contains(&item.saved.conversation.to_string()));
        *items = kept;
        drop(items);
        for item in &left {
            item.cancelled.cancel();
            let _ = disk.put(item.key.clone(), None);
        }
        left
    }

    fn shown(&self) -> Vec<Outgoing> {
        lock(&self.items).iter().map(Item::shown).collect()
    }

    fn change<R>(&self, key: &str, change: impl FnOnce(&mut Item) -> R) -> Option<R> {
        lock(&self.items).iter_mut().find(|item| item.key == key).map(change)
    }

    fn remove(&self, key: &str) -> Option<Item> {
        let mut items = lock(&self.items);
        let place = items.iter().position(|item| item.key == key)?;
        Some(items.remove(place))
    }

    /// Les messages d'une discussion partent dans l'ordre. Un envoi qui a échoué ne
    /// retient pas les suivants.
    async fn turn(&self, key: &str, conversation: ConversationId) {
        loop {
            let moved = self.moved.notified();
            let first = lock(&self.items)
                .iter()
                .find(|item| {
                    item.saved.conversation == conversation && item.saved.failure.is_none()
                })
                .is_none_or(|item| item.key == key);
            if first {
                return;
            }
            moved.await;
        }
    }
}

impl Inside {
    /// À l'ouverture : ce qui n'était pas parti repart.
    pub fn resume(self: &Arc<Self>) {
        let items = lock(&self.outbox.items).clone();
        if items.is_empty() {
            return;
        }
        self.tell_leaving(None);
        items.into_iter().filter(|item| item.saved.failure.is_none()).for_each(|item| {
            self.start(item);
        });
    }

    /// Ces amis ne sont plus là : rien ne part plus vers eux.
    pub fn abandon(&self, gone: &BTreeSet<String>) {
        let left = self.outbox.abandon(&self.disk, gone);
        if left.is_empty() {
            return;
        }
        for file in left.into_iter().filter_map(|item| item.saved.file) {
            self.shelf.forget_at(&file.stored, Place::Leaving);
        }
        self.outbox.moved.notify_waiters();
        self.tell_leaving(None);
    }

    fn tell_leaving(&self, posted: Option<Posted>) {
        self.listener.leaving(self.outbox.shown(), posted);
    }

    fn start(self: &Arc<Self>, item: Item) {
        let inside = self.clone();
        RUNTIME.spawn(async move {
            let (key, cancelled) = (item.key.clone(), item.cancelled.clone());
            let done = tokio::select! {
                () = inside.closed.cancelled() => return,
                () = cancelled.cancelled() => return,
                done = inside.deliver(item) => done,
            };
            if let Err(error) = done {
                // Le noyau s'en rend compte aussi, et ferme le compte.
                if error == Error::SessionRevoked {
                    inside.hurry();
                }
                inside.outbox.change(&key, |item| {
                    item.saved.failure = Some(error.code().to_owned());
                    let _ = item.save(&inside.disk);
                });
                inside.outbox.moved.notify_waiters();
                inside.tell_leaving(None);
            }
        });
    }

    async fn deliver(self: &Arc<Self>, item: Item) -> Result<(), Error> {
        let Item { key, saved, .. } = item;
        let Saved { conversation: to, text, file, reply_to, at, .. } = saved;
        let uploaded = match &file {
            None => None,
            Some(Kept { uploaded: Some(uploaded), .. }) => Some(uploaded.clone()),
            Some(Kept { stored, size, name, kind, uploaded: None }) => {
                let uploaded = self.upload(&to, stored, *size, name, kind.clone()).await?;
                self.outbox.change(&key, |item| {
                    if let Some(file) = &mut item.saved.file {
                        file.uploaded = Some(uploaded.clone());
                    }
                    let _ = item.save(&self.disk);
                });
                Some(uploaded)
            }
        };
        self.outbox.turn(&key, to).await;
        // Ensuite, plus rien ne l'arrête : ni une annulation, ni un écran fermé.
        let inside = self.clone();
        let post = async move {
            let kept = file.as_ref().zip(uploaded.as_ref());
            if let Some((file, uploaded)) = kept {
                // Sans lui, il se téléchargera comme les autres.
                let id = uploaded.id.to_string();
                let _ = inside.shelf.adopt(&file.stored, file.size, &id, Place::Received);
                inside.shelf.shrink(LARGEST_SHELF);
            }
            let mut core = inside.soon().await;
            if inside.outbox.change(&key, |_| ()).is_none() {
                return Ok(());
            }
            let draft = Draft { text, file: uploaded.clone(), reply_to, at };
            inside.disk.along(Some((format!("conversation/{to}"), key.clone())));
            let sent = core.compose(&to, draft).await;
            inside.disk.along(None);
            let sent = Message::from(&sent?);
            inside.outbox.remove(&key);
            if let Some((file, uploaded)) = kept {
                let id = uploaded.id.to_string();
                // Un message programmé prendra la durée du jour où il partira.
                let friends = core.conversations();
                let timed = friends.iter().any(|one| one.id == to && one.lasts.is_some());
                if at.is_some() || timed {
                    inside.shelf.shorten(&id);
                }
                inside.hold(&to.to_string(), &sent.id, &id);
                inside.shelf.forget_at(&file.stored, Place::Leaving);
            }
            let posted = Posted { outgoing: key, conversation: to.to_string(), message: sent };
            inside.tell_leaving(Some(posted));
            inside.answer(&core, Ok(()))?;
            inside.outbox.moved.notify_waiters();
            inside.hurry();
            Ok(())
        };
        RUNTIME.spawn(post).await.unwrap_or(Err(Error::Server))
    }
}

#[uniffi::export]
impl Engine {
    /// Répond dès que tout est enregistré ici. Les fichiers montent ensemble, mais les
    /// messages partent dans l'ordre.
    pub async fn post(&self, id: String, posts: Vec<Post>) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let to = conversation(&id)?;
            let mut added = Vec::new();
            for post in posts {
                let file = post.file.map(|file| {
                    let stored = checked(&file.stored.id).ok_or(Error::InvalidFile)?;
                    let size = u64::try_from(file.stored.size).map_err(|_| Error::InvalidFile)?;
                    let kind = file.kind.into();
                    Ok::<_, Error>(Kept { stored, size, name: file.name, kind, uploaded: None })
                });
                added.push(Saved {
                    conversation: to,
                    text: post.text,
                    file: file.transpose()?,
                    reply_to: post.reply_to.as_deref().map(message).transpose()?,
                    at: post.at,
                    failure: None,
                });
            }
            let added = {
                let mut items = lock(&inside.outbox.items);
                let last = items.last().and_then(|item| item.key.strip_prefix(OUTGOING));
                let last = last.and_then(|last| last.split('-').next()?.parse::<u64>().ok());
                let next = last.map_or(0, |last| last + 1);
                let added: Vec<_> = (next..)
                    .zip(added)
                    .map(|(number, saved)| Item {
                        // La file vide, les nombres repartent de zéro : la suite les
                        // distingue de ceux d'avant.
                        key: format!("{OUTGOING}{number:020}-{}", MessageId::random()),
                        saved,
                        cancelled: CancellationToken::new(),
                    })
                    .collect();
                for item in &added {
                    if let Err(error) = item.save(&inside.disk) {
                        for item in &added {
                            let _ = inside.disk.put(item.key.clone(), None);
                        }
                        return Err(error);
                    }
                }
                items.extend(added.iter().cloned());
                added
            };
            inside.tell_leaving(None);
            added.into_iter().for_each(|item| inside.start(item));
            Ok(())
        })
        .await
    }

    /// Renvoie ce qui a échoué.
    pub fn retry(&self, outgoing: String) {
        let again = self.0.outbox.change(&outgoing, |item| {
            item.saved.failure.take()?;
            let _ = item.save(&self.0.disk);
            Some(item.clone())
        });
        if let Some(item) = again.flatten() {
            self.0.tell_leaving(None);
            self.0.start(item);
        }
    }

    /// Ne l'envoie plus. Rend `false` s'il vient de partir.
    pub fn cancel(&self, outgoing: String) -> bool {
        let Some(item) = self.0.outbox.remove(&outgoing) else { return false };
        item.cancelled.cancel();
        let _ = self.0.disk.put(item.key, None);
        if let Some(file) = item.saved.file {
            self.0.shelf.forget_at(&file.stored, Place::Leaving);
        }
        self.0.outbox.moved.notify_waiters();
        self.0.tell_leaving(None);
        true
    }
}
