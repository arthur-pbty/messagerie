//! Ce qu'un appareil enregistre d'une discussion : ses clés, jusqu'où il a lu, et
//! ce qui attend de partir.

use messagerie_proto::{ConversationId, DeviceId, MessageId};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use zeroize::Zeroize;

use crate::{
    DeviceState, Error, Message, Record, SendState, Storage, content::Content, sealed::encode,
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
    pub(crate) refused: bool,
}

impl Waiting {
    pub(crate) fn shown(&self) -> Message {
        let state = if self.refused { SendState::Refused } else { SendState::Pending };
        let body = self.content.clone().into();
        Message { id: self.id, seq: None, from_me: true, at: None, body, state }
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

    pub(crate) fn is_waiting(&self) -> bool {
        self.outbox.iter().any(|waiting| !waiting.refused)
    }
}

impl Drop for Thread {
    fn drop(&mut self) {
        self.forget_group();
    }
}

/// Rien ne doit rester d'une discussion quittée.
pub(crate) fn erased(id: &ConversationId) -> Record {
    Record { key: key(id), value: None }
}

fn key(id: &ConversationId) -> String {
    format!("conversation/{id}")
}
