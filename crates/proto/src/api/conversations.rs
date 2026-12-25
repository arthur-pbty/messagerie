//! Le journal numéroté d'une discussion.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{ReceivedCard, Status};
use crate::{AccountId, Bytes, ConversationId, DeviceId, FileId, MessageId};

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

/// Ce qu'une entrée fait à un message déjà là.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AboutKind {
    /// À la place de la réaction précédente de la même personne.
    Reaction,
    Edit,
    /// Pour tous.
    Deletion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    pub message: MessageId,
    pub kind: AboutKind,
}

#[derive(Serialize, Deserialize)]
pub struct NewMessage {
    pub message_id: MessageId,
    /// Le numéro du changement qui a donné les clés de ce message.
    pub last_change: u64,
    pub mls: Bytes,
    /// Une par compte, scellée pour lui seul.
    pub copies: BTreeMap<AccountId, Bytes>,
    /// Absent pour un nouveau message.
    pub about: Option<About>,
    /// Déjà envoyé en entier. Le serveur le garde tant que quelqu'un a ce message.
    pub file: Option<FileId>,
    /// Ce message change le temps que durent les suivants, en secondes. 0 : pour
    /// toujours.
    #[serde(default)]
    pub timer: Option<u32>,
    /// Personne n'est à prévenir : c'est la fin d'un appel que les deux ont eu.
    #[serde(default)]
    pub quiet: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageAccepted {
    pub seq: u64,
    pub at: i64,
    /// Voir `Entry::lasts`.
    pub lasts: Option<u32>,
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
    /// Le message que cette entrée change, ou auquel elle réagit. Jamais dans
    /// l'historique, qui montre le résultat.
    pub about: Option<MessageId>,
    /// Effacé après 30 jours, ou quand le message a changé. Absent de l'historique.
    pub mls: Option<Bytes>,
    /// Celle de ce compte. Absente s'il avait alors quitté la discussion, ou s'il a
    /// effacé ce message pour lui.
    pub copy: Option<Bytes>,
    /// Seulement dans l'historique.
    pub reactions: Vec<SealedReaction>,
    pub at: i64,
    /// Le temps que dure ce message, en secondes : après son envoi pour son auteur,
    /// après sa lecture pour l'autre.
    pub lasts: Option<u32>,
}

/// La dernière réaction d'une personne à un message.
#[derive(Serialize, Deserialize)]
pub struct SealedReaction {
    pub from: AccountId,
    pub copy: Bytes,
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
    /// Une autre valeur : ce compte a changé quelque chose que le journal ne dit pas.
    pub revision: u64,
    pub unread: u32,
    /// Les messages que ce compte a programmés ici, partis exceptés.
    pub scheduled: u32,
    /// Le temps que dureront les prochains messages.
    pub lasts: Option<u32>,
    /// L'ami a lu jusqu'à cette entrée. Absent si l'un des deux ne le montre pas.
    pub friend_read: Option<u64>,
    /// L'heure du dernier message, même effacé. Absente s'il n'y en a jamais eu.
    pub active_at: Option<i64>,
    /// Le dernier message, sans son bloc MLS.
    pub last: Option<Entry>,
}
