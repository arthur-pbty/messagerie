//! Un message tel que les interfaces le montrent, et ses copies.

use std::collections::BTreeMap;

use messagerie_proto::{AccountId, Bytes, ConversationId, MessageId, api::Entry};
use zeroize::Zeroizing;

use crate::{
    Conversation, DeviceState,
    content::Content,
    history::{HistoryKeys, Label, open_copy, seal_copy},
};

#[derive(Clone, PartialEq, Eq)]
pub struct Message {
    pub id: MessageId,
    /// Sa place dans la discussion. Absente tant que le serveur ne l'a pas reçu.
    pub seq: Option<u64>,
    pub from_me: bool,
    /// En secondes depuis 1970, à l'heure du serveur.
    pub at: Option<i64>,
    pub body: Body,
    pub state: SendState,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Body {
    Text(String),
    /// Écrit par une app plus récente.
    Unknown,
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendState {
    Sent,
    Pending,
    /// Vous n'étiez plus amis quand il est parti.
    Refused,
}

impl Body {
    /// `None` : rien n'a pu ouvrir ce message.
    pub(crate) fn read(content: Option<Zeroizing<Vec<u8>>>) -> Self {
        content
            .and_then(|content| Content::from_bytes(&content))
            .map_or(Self::Unreadable, Into::into)
    }
}

impl From<Content> for Body {
    fn from(content: Content) -> Self {
        match content {
            Content::Text { text } => Self::Text(text),
            Content::Unknown => Self::Unknown,
        }
    }
}

impl Message {
    pub(crate) fn sent(id: MessageId, seq: u64, at: i64, from_me: bool, body: Body) -> Self {
        Self { id, seq: Some(seq), from_me, at: Some(at), body, state: SendState::Sent }
    }
}

/// De quoi ouvrir et sceller les copies d'une discussion.
pub(crate) struct Copies {
    conversation: ConversationId,
    keys: HistoryKeys,
    /// Nous d'abord, puis l'ami.
    people: [(AccountId, [u8; 32]); 2],
}

impl Copies {
    pub(crate) fn of(state: &DeviceState, conversation: &Conversation) -> Self {
        let keys = HistoryKeys::derive(state.account_key());
        let friend = (conversation.friend, conversation.history_key);
        let people = [(state.account_id, keys.public()), friend];
        Self { conversation: conversation.id, keys, people }
    }

    fn label(&self, message: MessageId, from: AccountId, to: AccountId) -> Label {
        Label { conversation: self.conversation, message, from, to }
    }

    /// Le contenu d'un message, d'après notre copie. `None` si elle manque, ou si
    /// rien ne prouve qui l'a écrite.
    pub(crate) fn open(&self, entry: &Entry) -> Option<Zeroizing<Vec<u8>>> {
        let (from, key) = self.people.iter().find(|(account, _)| *account == entry.from)?;
        let label = self.label(entry.message_id?, *from, self.people[0].0);
        open_copy(&self.keys, key, &label, &entry.copy.as_ref()?.0)
    }

    /// Une copie par compte. `None` si une de leurs clés est inutilisable.
    pub(crate) fn seal(
        &self,
        message: MessageId,
        content: &[u8],
    ) -> Option<BTreeMap<AccountId, Bytes>> {
        let from = self.people[0].0;
        let copies = self.people.iter().map(|(to, key)| {
            let copy = seal_copy(&self.keys, key, &self.label(message, from, *to), content)?;
            Some((*to, Bytes(copy)))
        });
        copies.collect()
    }

    /// Le message d'une entrée de l'historique. `None` si ce n'en est pas un.
    pub(crate) fn message(&self, entry: &Entry) -> Option<Message> {
        let from_me = entry.from == self.people[0].0;
        let body = Body::read(self.open(entry));
        Some(Message::sent(entry.message_id?, entry.seq, entry.at, from_me, body))
    }
}
