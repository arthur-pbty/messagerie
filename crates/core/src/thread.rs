//! Ce qu'un appareil enregistre d'une discussion : ses clés, jusqu'où il a lu, et
//! ce qui attend de partir.

use messagerie_proto::{ConversationId, DeviceId, MessageId};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use zeroize::Zeroize;

use crate::{
    Change, DeviceState, Error, Message, Record, SendState, Storage, content::Content, kept::Kept,
    sealed::encode,
};

#[derive(Serialize, Deserialize)]
pub(crate) struct Thread {
    /// À qui sont ces clés. Après un changement de mot de passe, cet appareil en
    /// est un nouveau pour les autres.
    device: DeviceId,
    pub(crate) group: Option<ByteBuf>,
    /// La dernière entrée lue.
    pub(crate) seq: u64,
    /// Le changement qui a donné les clés de `group`.
    pub(crate) last_change: u64,
    /// Le dernier changement fait par cet appareil.
    pub(crate) changed_at: u64,
    pub(crate) outbox: Vec<Waiting>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Waiting {
    pub(crate) id: MessageId,
    pub(crate) content: Content,
    /// L'heure à laquelle il doit partir, s'il est programmé.
    pub(crate) at: Option<i64>,
    /// `Pending`, ou pourquoi il ne partira pas.
    pub(crate) state: SendState,
}

impl Waiting {
    /// `None` si c'est un changement à un message déjà là.
    pub(crate) fn shown(&self) -> Option<Message> {
        if self.content.about().is_some() {
            return None;
        }
        let message = Message::new(self.id, true, Some(self.content.clone()), self.state);
        Some(Message { at: self.at, ..message })
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.state == SendState::Pending
    }

    pub(crate) fn is_scheduled(&self) -> bool {
        self.at.is_some()
    }

    pub(crate) fn change(&self) -> Option<Change> {
        Change::new(self.content.clone(), true)
    }
}

impl Thread {
    /// Des clés perdues ou abîmées se refont : la discussion repart de zéro.
    pub(crate) async fn load(
        storage: &impl Storage,
        state: &DeviceState,
        id: &ConversationId,
    ) -> Result<Self, Error> {
        let device = state.device.id;
        let saved = storage.read(&key(id)).await?;
        let saved = saved.and_then(|saved| ciborium::from_reader(saved.as_slice()).ok());
        let mut thread = saved.unwrap_or(Self {
            device,
            group: None,
            seq: 0,
            last_change: 0,
            changed_at: 0,
            outbox: Vec::new(),
        });
        if thread.device != device {
            thread.device = device;
            thread.forget_group();
        }
        Ok(thread)
    }

    pub(crate) async fn save(
        &self,
        storage: &impl Storage,
        id: &ConversationId,
    ) -> Result<(), Error> {
        let record = Record { key: key(id), value: Some(encode(self)) };
        Ok(storage.write(vec![record]).await?)
    }

    pub(crate) fn forget_group(&mut self) {
        if let Some(mut group) = self.group.take() {
            group.zeroize();
        }
    }

    /// Quelque chose doit partir, avec les clés du groupe.
    pub(crate) fn is_waiting(&self) -> bool {
        self.next(false).is_some()
    }

    /// Le prochain à partir, ou le prochain à programmer.
    pub(crate) fn next(&self, scheduled: bool) -> Option<&Waiting> {
        let mut pending = self.outbox.iter().filter(|waiting| waiting.is_pending());
        pending.find(|waiting| waiting.is_scheduled() == scheduled)
    }

    /// La durée choisie ici, que le serveur ne sait pas encore.
    pub(crate) fn timer(&self) -> Option<Option<u32>> {
        self.outbox.iter().rev().find_map(|waiting| match waiting.content {
            Content::Timer { lasts } if waiting.is_pending() => Some(lasts),
            _ => None,
        })
    }

    /// Les messages programmés que le serveur n'a pas encore, ou qu'il a refusés.
    pub(crate) fn scheduled(&self) -> impl Iterator<Item = &Waiting> {
        self.outbox.iter().filter(|waiting| waiting.is_scheduled())
    }

    /// Ceux qui ont leur place à la suite de la discussion.
    pub(crate) fn unsent(&self) -> impl DoubleEndedIterator<Item = &Waiting> {
        self.outbox.iter().filter(|waiting| !waiting.is_scheduled())
    }

    pub(crate) fn forget(&mut self, message: &MessageId) {
        self.outbox.retain(|waiting| waiting.id != *message);
    }

    /// Montre déjà les changements qui attendent de partir.
    pub(crate) fn apply_changes(&self, message: &mut Message) {
        for change in self.outbox.iter().filter_map(Waiting::change) {
            change.apply(message);
        }
    }
}

impl Drop for Thread {
    fn drop(&mut self) {
        self.forget_group();
    }
}

/// Rien ne doit rester d'une discussion quittée.
pub(crate) fn erased(id: &ConversationId) -> [Record; 2] {
    [Record { key: key(id), value: None }, Kept::erased(id)]
}

fn key(id: &ConversationId) -> String {
    format!("conversation/{id}")
}
