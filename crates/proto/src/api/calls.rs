//! Ce que deux apps se disent pour s'appeler, ou pour montrer qu'on écrit. Le serveur le fait passer sans pouvoir
//! le lire, et n'en garde rien.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{AccountId, Bytes, ConversationId, DeviceId, MessageId};

/// Le plus long signal, une fois scellé.
pub const LARGEST_SIGNAL: usize = 32 * 1024;

#[derive(Serialize, Deserialize)]
pub struct NewSignal {
    /// Le numéro de l'appel. Sa ligne dans la discussion portera le même.
    pub call: MessageId,
    /// Une par compte, scellée pour lui seul.
    pub copies: BTreeMap<AccountId, Bytes>,
    /// « Écrit… » : ne vaut que quelques secondes, et seulement pour la dernière fois.
    #[serde(default)]
    pub typing: bool,
    /// Un appel qui commence : à annoncer aussi aux apps fermées.
    #[serde(default)]
    pub ring: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Signal {
    pub seq: u64,
    pub conversation: ConversationId,
    pub call: MessageId,
    pub from: AccountId,
    pub device_id: DeviceId,
    /// Celle de ce compte.
    pub copy: Bytes,
}

/// Du plus ancien au plus récent.
#[derive(Serialize, Deserialize)]
pub struct Signals {
    /// À renvoyer telle quelle la fois suivante.
    pub last: u64,
    pub signals: Vec<Signal>,
}

/// Par où passer quand deux appareils ne se joignent pas directement.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Relay {
    /// Vide : ce serveur n'a pas de relais.
    pub urls: Vec<String>,
    pub username: String,
    pub credential: String,
}
