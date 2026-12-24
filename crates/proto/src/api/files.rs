//! Les fichiers joints aux messages, chiffrés par l'app et envoyés en morceaux.

use serde::{Deserialize, Serialize};

use crate::FileId;

/// Un morceau chiffré. Seul le dernier peut être plus court.
pub const CHUNK_BYTES: u64 = 1024 * 1024 + 16;
/// 100 Mio, une fois déchiffrés.
pub const LARGEST_FILE: u64 = 100 * CHUNK_BYTES;

/// La place est réservée tout de suite.
#[derive(Serialize, Deserialize)]
pub struct NewFile {
    /// Celle de tous les morceaux chiffrés réunis.
    pub size: u64,
}

#[derive(Serialize, Deserialize)]
pub struct FileCreated {
    pub id: FileId,
}

/// La place que prennent les fichiers envoyés par un compte, tant qu'il en garde
/// le message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageUse {
    pub used: u64,
    pub limit: u64,
}
