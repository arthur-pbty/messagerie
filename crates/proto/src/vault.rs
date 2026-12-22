//! Coffre fermé, tel que le serveur le garde.

use serde::{Deserialize, Serialize};

use crate::Bytes;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedVault {
    pub vault: Bytes,
    pub key_by_password: Bytes,
    pub key_by_recovery: Bytes,
}
