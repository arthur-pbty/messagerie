//! Les messages programmés, que le serveur garde scellés jusqu'à leur heure.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{AccountId, Bytes, FileId, MessageId};

#[derive(Serialize, Deserialize)]
pub struct NewScheduled {
    pub message_id: MessageId,
    /// En secondes depuis 1970, à l'heure du serveur. Déjà passée : il part tout de
    /// suite.
    pub at: i64,
    /// Une par compte, scellée pour lui seul.
    pub copies: BTreeMap<AccountId, Bytes>,
    pub file: Option<FileId>,
    /// Change un message déjà programmé. Sinon, déposer deux fois le même ne change
    /// rien au premier.
    pub replaces: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Scheduled {
    pub message_id: MessageId,
    pub at: i64,
    /// Celle de ce compte.
    pub copy: Bytes,
    /// Vous n'étiez plus amis à l'heure dite. Il ne partira plus tout seul.
    pub missed: bool,
}
