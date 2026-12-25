//! Ce que l'app garde sur l'appareil, chiffré avec une clé que le système protège.

use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use async_trait::async_trait;
use chacha20poly1305::{
    AeadCore, KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use messagerie_core::{Record, Storage, StorageError};
use rand::rngs::OsRng;
use rusqlite::{Connection, OptionalExtension};
use zeroize::Zeroizing;

const NONCE: usize = 24;

pub struct Disk {
    connection: Mutex<Connection>,
    cipher: XChaCha20Poly1305,
}

impl Disk {
    /// Avec une autre clé, tout ce qui était là compte comme jamais écrit.
    pub fn open(path: &Path, key: &[u8; 32]) -> Result<Self, StorageError> {
        let connection = Connection::open(path).map_err(failed)?;
        connection
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = FULL;
                 PRAGMA secure_delete = ON;
                 CREATE TABLE IF NOT EXISTS records (
                     key TEXT PRIMARY KEY,
                     value BLOB NOT NULL
                 ) STRICT, WITHOUT ROWID;",
            )
            .map_err(failed)?;
        Ok(Self { connection: Mutex::new(connection), cipher: XChaCha20Poly1305::new(key.into()) })
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn seal(&self, key: &str, value: &[u8]) -> Result<Vec<u8>, StorageError> {
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let payload = Payload { msg: value, aad: key.as_bytes() };
        let sealed = self.cipher.encrypt(&nonce, payload).map_err(|_| StorageError)?;
        Ok([nonce.as_slice(), &sealed].concat())
    }

    /// Le nom de la ligne est vérifié : on ne peut pas en échanger deux.
    fn unseal(&self, key: &str, sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        let (nonce, sealed) = sealed.split_at_checked(NONCE)?;
        let payload = Payload { msg: sealed, aad: key.as_bytes() };
        self.cipher.decrypt(XNonce::from_slice(nonce), payload).ok().map(Zeroizing::new)
    }

    fn save(&self, records: Vec<Record>, alone: bool) -> Result<(), StorageError> {
        let mut connection = self.connection();
        let saving = connection.transaction().map_err(failed)?;
        if alone {
            saving.execute("DELETE FROM records", []).map_err(failed)?;
        }
        for Record { key, value } in records {
            match value {
                Some(value) => saving.execute(
                    "INSERT OR REPLACE INTO records (key, value) VALUES (?1, ?2)",
                    (&key, self.seal(&key, &value)?),
                ),
                None => saving.execute("DELETE FROM records WHERE key = ?1", [&key]),
            }
            .map_err(failed)?;
        }
        saving.commit().map_err(failed)
    }
}

#[async_trait]
impl Storage for Disk {
    async fn read(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>, StorageError> {
        let sealed: Option<Vec<u8>> = self
            .connection()
            .query_row("SELECT value FROM records WHERE key = ?1", [key], |row| row.get(0))
            .optional()
            .map_err(failed)?;
        Ok(sealed.and_then(|sealed| self.unseal(key, &sealed)))
    }

    async fn write(&self, records: Vec<Record>) -> Result<(), StorageError> {
        self.save(records, false)
    }

    async fn replace(&self, records: Vec<Record>) -> Result<(), StorageError> {
        self.save(records, true)
    }
}

fn failed(_: rusqlite::Error) -> StorageError {
    StorageError
}
