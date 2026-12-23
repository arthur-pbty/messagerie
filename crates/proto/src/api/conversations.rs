//! Le journal numéroté d'une discussion.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{ReceivedCard, Status};
use crate::{AccountId, Bytes, ConversationId, DeviceId, MessageId};

/// De quoi entrer dans le groupe d'une discussion.
#[derive(Serialize, Deserialize)]
pub struct GroupState {
    pub last_seq: u64,
    pub group_info: Option<Bytes>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// Un nouveau groupe, à la place du précédent s'il y en avait un.
    Start,
    Change,
}

#[derive(Serialize, Deserialize)]
pub struct NewChange {
    pub kind: ChangeKind,
    /// La dernière entrée lue : personne ne change les clés sans avoir tout lu.
    pub after: u64,
    /// Absent pour un nouveau groupe : les autres appareils y entrent seuls.
    pub mls: Option<Bytes>,
    pub group_info: Bytes,
    pub members: Vec<DeviceId>,
}

#[derive(Serialize, Deserialize)]
pub struct ChangeAccepted {
    pub seq: u64,
}

#[derive(Serialize, Deserialize)]
pub struct NewMessage {
    pub message_id: MessageId,
    /// Le numéro du changement qui a donné les clés de ce message.
    pub last_change: u64,
    pub mls: Bytes,
    /// Une par compte, scellée pour lui seul.
    pub copies: BTreeMap<AccountId, Bytes>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageAccepted {
    pub seq: u64,
    pub at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Start,
    Change,
    Message,
}

#[derive(Serialize, Deserialize)]
pub struct Entry {
    pub seq: u64,
    pub kind: EntryKind,
    pub from: AccountId,
    pub device_id: DeviceId,
    pub message_id: Option<MessageId>,
    /// Effacé après 30 jours, et absent de l'historique.
    pub mls: Option<Bytes>,
    /// Celle de ce compte. Absente s'il avait alors quitté la discussion.
    pub copy: Option<Bytes>,
    pub at: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Entries {
    pub entries: Vec<Entry>,
    pub more: bool,
    pub last_seq: u64,
    pub last_change: u64,
    /// Appareils déconnectés depuis, à exclure avant d'écrire.
    pub gone: Vec<DeviceId>,
}

/// Une page d'historique, du plus récent au plus ancien.
#[derive(Serialize, Deserialize)]
pub struct History {
    pub entries: Vec<Entry>,
    pub more: bool,
}

#[derive(Serialize, Deserialize)]
pub struct ReadUpTo {
    pub seq: u64,
}

/// Une discussion, dans la liste d'un compte.
#[derive(Serialize, Deserialize)]
pub struct ListedConversation {
    pub id: ConversationId,
    pub friend: AccountId,
    pub status: Status,
    /// Scellée par la clé du compte.
    pub contact: Option<Bytes>,
    /// À transformer en fiche par le premier appareil qui la voit.
    pub received: Option<ReceivedCard>,
    pub last_seq: u64,
    pub unread: u32,
    /// Le dernier message, sans son bloc MLS.
    pub last: Option<Entry>,
}
