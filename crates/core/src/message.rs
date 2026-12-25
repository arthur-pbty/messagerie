//! Un message tel que les interfaces le montrent, ce qui le change, et ses copies.

use std::collections::BTreeMap;

use messagerie_proto::{
    AccountId, Bytes, ConversationId, MessageId,
    api::{AboutKind, Entry, Scheduled, Signal},
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{
    Attachment, CallSignal, Conversation, DeviceState, Outcome,
    content::Content,
    history::{HistoryKeys, Label, Place, open_copy, seal_copy},
};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub id: MessageId,
    /// Sa place dans la discussion. Absente tant que le serveur ne l'a pas reçu.
    pub seq: Option<u64>,
    pub from_me: bool,
    /// En secondes depuis 1970, à l'heure du serveur. Pour un message programmé, son
    /// heure de départ.
    pub at: Option<i64>,
    pub body: Body,
    pub state: SendState,
    /// Le message auquel il répond. `Client::find` le retrouve.
    pub reply_to: Option<MessageId>,
    /// Une par personne au plus, l'ami d'abord.
    pub reactions: Vec<Reaction>,
    /// Le temps qu'il dure, en secondes : après son envoi pour son auteur, après sa
    /// lecture pour l'autre.
    pub lasts: Option<u32>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    Text {
        text: String,
        edited: bool,
    },
    File {
        file: Attachment,
        /// Une légende, souvent vide.
        text: String,
    },
    /// Un appel terminé, passé par l'auteur de ce message.
    Call {
        video: bool,
        outcome: Outcome,
    },
    /// Les messages suivants disparaissent après ce temps, ou restent.
    Timer {
        lasts: Option<u32>,
    },
    /// Supprimé pour tous.
    Deleted,
    /// Écrit par une app plus récente.
    Unknown,
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SendState {
    Sent,
    Pending,
    /// Vous n'étiez plus amis quand il est parti.
    Refused,
    /// Son fichier n'est plus sur le serveur : il a attendu trop longtemps.
    Lost,
    /// Le serveur l'a, et l'enverra à l'heure.
    Scheduled,
    /// Vous n'étiez plus amis à l'heure dite. Il ne partira plus tout seul.
    Missed,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reaction {
    pub from_me: bool,
    pub emoji: String,
}

/// Ce que quelqu'un vient de faire à un message déjà là.
#[derive(Clone, PartialEq, Eq)]
pub struct Change {
    pub message: MessageId,
    pub from_me: bool,
    pub what: Changed,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Changed {
    /// À la place de la précédente. `None` la retire.
    Reaction(Option<String>),
    Edited(String),
    Deleted,
}

impl Change {
    /// `None` si ce contenu est un nouveau message.
    pub(crate) fn new(content: Content, from_me: bool) -> Option<Self> {
        let (message, what) = match content {
            Content::Text { .. }
            | Content::File { .. }
            | Content::Call { .. }
            | Content::Timer { .. }
            | Content::Unknown => return None,
            Content::Reaction { to, emoji } => (to, Changed::Reaction(emoji)),
            Content::Edit { to, text, .. } => (to, Changed::Edited(text)),
            Content::Deletion { to } => (to, Changed::Deleted),
        };
        Some(Self { message, from_me, what })
    }

    /// Sans effet si c'est un autre message, ou si cette personne n'a pas le droit :
    /// on ne modifie et ne supprime que ce qu'on a écrit.
    pub fn apply(&self, message: &mut Message) {
        if message.id != self.message || message.body == Body::Deleted {
            return;
        }
        let is_author = message.from_me == self.from_me;
        match &self.what {
            Changed::Reaction(emoji) => {
                let from_me = self.from_me;
                message.reactions.retain(|reaction| reaction.from_me != from_me);
                let new = emoji.clone().map(|emoji| Reaction { from_me, emoji });
                message.reactions.extend(new);
                message.reactions.sort_by_key(|reaction| reaction.from_me);
            }
            Changed::Edited(text) if is_author => {
                message.body = Body::Text { text: text.clone(), edited: true };
            }
            Changed::Deleted if is_author => message.erase(),
            Changed::Edited(_) | Changed::Deleted => {}
        }
    }
}

impl Message {
    /// `content` est ce qui occupe sa place : lui-même, sa dernière version, ou sa
    /// suppression. `None` : rien n'a pu l'ouvrir.
    pub(crate) fn new(
        id: MessageId,
        from_me: bool,
        content: Option<Content>,
        state: SendState,
    ) -> Self {
        let (body, reply_to) = match content {
            Some(Content::Text { text, reply_to }) => {
                (Body::Text { text, edited: false }, reply_to)
            }
            Some(Content::File { file, text, reply_to }) => (Body::File { file, text }, reply_to),
            Some(Content::Edit { to, text, reply_to }) if to == id => {
                (Body::Text { text, edited: true }, reply_to)
            }
            Some(Content::Deletion { to }) if to == id => (Body::Deleted, None),
            Some(Content::Call { video, outcome }) => (Body::Call { video, outcome }, None),
            Some(Content::Timer { lasts }) => (Body::Timer { lasts }, None),
            Some(Content::Unknown) => (Body::Unknown, None),
            // Un changement mis à la place d'un autre message, ou une réaction.
            _ => (Body::Unreadable, None),
        };
        Self {
            id,
            seq: None,
            from_me,
            at: None,
            body,
            state,
            reply_to,
            reactions: Vec::new(),
            lasts: None,
        }
    }

    pub(crate) fn sent(
        id: MessageId,
        seq: u64,
        at: i64,
        from_me: bool,
        content: Option<Content>,
    ) -> Self {
        let message = Self::new(id, from_me, content, SendState::Sent);
        Self { seq: Some(seq), at: Some(at), ..message }
    }

    fn erase(&mut self) {
        self.body = Body::Deleted;
        self.reply_to = None;
        self.reactions.clear();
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

    fn label(&self, place: Place, message: MessageId, from: AccountId, to: AccountId) -> Label {
        Label { place, conversation: self.conversation, message, from, to }
    }

    /// Ce qui occupe cette place, d'après notre copie. `None` si elle manque, ou si
    /// rien ne prouve que `from` l'a écrite.
    fn open(
        &self,
        place: Place,
        message: MessageId,
        from: AccountId,
        copy: &Bytes,
    ) -> Option<Content> {
        Content::from_bytes(&self.open_bytes(place, message, from, copy)?)
    }

    fn open_bytes(
        &self,
        place: Place,
        message: MessageId,
        from: AccountId,
        copy: &Bytes,
    ) -> Option<Zeroizing<Vec<u8>>> {
        let (_, key) = self.people.iter().find(|(account, _)| *account == from)?;
        let label = self.label(place, message, from, self.people[0].0);
        open_copy(&self.keys, key, &label, &copy.0)
    }

    /// Un signal d'appel. `None` si rien ne prouve d'où il vient, ou si cette app ne le
    /// comprend pas.
    pub(crate) fn open_signal(&self, signal: &Signal) -> Option<CallSignal> {
        let Signal { call, from, device_id, copy, .. } = signal;
        CallSignal::from_bytes(&self.open_bytes(Place::Call, *call, *from, copy)?, *device_id)
    }

    /// Comme `seal`.
    pub(crate) fn seal_signal(
        &self,
        call: MessageId,
        signal: &[u8],
    ) -> Option<BTreeMap<AccountId, Bytes>> {
        self.seal_bytes(Place::Call, call, signal)
    }

    /// Une copie par compte, pour la place que ce contenu occupera. `None` si une
    /// de leurs clés est inutilisable.
    pub(crate) fn seal(
        &self,
        id: MessageId,
        content: &Content,
    ) -> Option<BTreeMap<AccountId, Bytes>> {
        let (place, message) = match content.about() {
            None => (Place::Message, id),
            Some(about) if about.kind == AboutKind::Reaction => (Place::Reaction, about.message),
            Some(about) => (Place::Message, about.message),
        };
        self.seal_bytes(place, message, &content.to_bytes())
    }

    fn seal_bytes(
        &self,
        place: Place,
        message: MessageId,
        content: &[u8],
    ) -> Option<BTreeMap<AccountId, Bytes>> {
        let from = self.people[0].0;
        let copies = self.people.iter().map(|(to, key)| {
            let copy = seal_copy(&self.keys, key, &self.label(place, message, from, *to), content)?;
            Some((*to, Bytes(copy)))
        });
        copies.collect()
    }

    /// Un message programmé, tel que le serveur le garde.
    pub(crate) fn scheduled(&self, scheduled: &Scheduled) -> Message {
        let Scheduled { message_id: id, at, copy, missed } = scheduled;
        let content = self.open(Place::Message, *id, self.people[0].0, copy);
        let state = if *missed { SendState::Missed } else { SendState::Scheduled };
        Message { at: Some(*at), ..Message::new(*id, true, content, state) }
    }

    /// Le message d'une entrée, d'après notre copie. `None` si ce n'en est pas un.
    pub(crate) fn message(&self, entry: &Entry) -> Option<Message> {
        let (id, me) = (entry.message_id?, self.people[0].0);
        let copy = entry.copy.as_ref();
        let content = copy.and_then(|copy| self.open(Place::Message, id, entry.from, copy));
        let mut message = Message::sent(id, entry.seq, entry.at, entry.from == me, content);
        message.lasts = entry.lasts;
        for reaction in &entry.reactions {
            let content = self.open(Place::Reaction, id, reaction.from, &reaction.copy);
            let change = content.and_then(|content| Change::new(content, reaction.from == me));
            if let Some(change @ Change { what: Changed::Reaction(_), .. }) = change {
                change.apply(&mut message);
            }
        }
        Some(message)
    }
}
