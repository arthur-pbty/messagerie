//! Ce que l'app garde sur l'appareil, chiffré avec une clé que le système protège.

use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use async_trait::async_trait;
use chacha20poly1305::{
    AeadCore, KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use messagerie_core::{Error, Record, Storage, StorageError};
use rand::rngs::OsRng;
use rusqlite::{Connection, ErrorCode, OptionalExtension};
use zeroize::Zeroizing;

const NONCE: usize = 24;

/// Un nom et sa valeur, ouverte.
pub type Row = (String, Zeroizing<Vec<u8>>);

#[derive(Clone)]
pub struct Disk(Arc<Inside>);

struct Inside {
    connection: Mutex<Connection>,
    cipher: XChaCha20Poly1305,
    /// Voir `along`.
    along: Mutex<Option<(String, String)>>,
}

impl Disk {
    /// Avec une autre clé, tout ce qui était là compte comme jamais écrit.
    pub fn open(path: &Path, key: &[u8; 32]) -> Result<Self, Error> {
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
            .map_err(|error| if is_damage(&error) { Error::Unreadable } else { Error::Storage })?;
        Ok(Self(Arc::new(Inside {
            connection: Mutex::new(connection),
            cipher: XChaCha20Poly1305::new(key.into()),
            along: Mutex::default(),
        })))
    }

    /// Relit tout le fichier : à ne demander qu'après une panne.
    pub fn is_damaged(&self) -> bool {
        let checked: rusqlite::Result<String> =
            self.connection().query_row("PRAGMA quick_check(1)", [], |row| row.get(0));
        checked.as_ref().map_or_else(is_damage, |told| told != "ok")
    }

    /// Quand la ligne `written` sera écrite, `erased` s'effacera du même coup : même si
    /// l'app est tuée, on n'a jamais les deux, ni aucune. À défaire avec `None`.
    pub fn along(&self, both: Option<(String, String)>) {
        *self.0.along.lock().unwrap_or_else(PoisonError::into_inner) = both;
    }

    /// Les lignes dont le nom commence ainsi, dans l'ordre.
    pub fn list(&self, prefix: &str) -> Result<Vec<Row>, StorageError> {
        let connection = self.connection();
        let mut asked = connection
            .prepare("SELECT key, value FROM records WHERE substr(key, 1, ?1) = ?2 ORDER BY key")
            .map_err(failed)?;
        let length = prefix.chars().count();
        let rows = asked
            .query_map((length, prefix), |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(failed)?;
        let rows: Vec<(String, Vec<u8>)> = rows.collect::<Result<_, _>>().map_err(failed)?;
        let opened = rows.into_iter().filter_map(|(key, sealed)| {
            let value = self.unseal(&key, &sealed)?;
            Some((key, value))
        });
        Ok(opened.collect())
    }

    pub fn put(&self, key: String, value: Option<Zeroizing<Vec<u8>>>) -> Result<(), StorageError> {
        self.save(vec![Record { key, value }], false)
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.0.connection.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn seal(&self, key: &str, value: &[u8]) -> Result<Vec<u8>, StorageError> {
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let payload = Payload { msg: value, aad: key.as_bytes() };
        let sealed = self.0.cipher.encrypt(&nonce, payload).map_err(|_| StorageError)?;
        Ok([nonce.as_slice(), &sealed].concat())
    }

    /// Le nom de la ligne est vérifié : on ne peut pas en échanger deux.
    fn unseal(&self, key: &str, sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        let (nonce, sealed) = sealed.split_at_checked(NONCE)?;
        let payload = Payload { msg: sealed, aad: key.as_bytes() };
        self.0.cipher.decrypt(XNonce::from_slice(nonce), payload).ok().map(Zeroizing::new)
    }

    fn save(&self, records: Vec<Record>, alone: bool) -> Result<(), StorageError> {
        let mut connection = self.connection();
        let saving = connection.transaction().map_err(failed)?;
        if alone {
            saving.execute("DELETE FROM records", []).map_err(failed)?;
        }
        let along = self.0.along.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some((written, erased)) = along
            && records.iter().any(|one| one.key == written && one.value.is_some())
        {
            saving.execute("DELETE FROM records WHERE key = ?1", [erased]).map_err(failed)?;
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

/// Le fichier est abîmé, ou n'est pas le nôtre. Le reste peut passer : disque plein, fichier
/// tenu par un autre programme.
fn is_damage(error: &rusqlite::Error) -> bool {
    matches!(error.sqlite_error_code(), Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase))
}

fn failed(_: rusqlite::Error) -> StorageError {
    StorageError
}
