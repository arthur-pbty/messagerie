//! Base SQLite : un seul fichier à sauvegarder.

use std::{
    fs::DirBuilder,
    os::unix::fs::DirBuilderExt,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use rusqlite::Connection;
use tokio::sync::watch;

use crate::error::{ApiError, StartError};

/// Une base existante reçoit les étapes qui lui manquent. Ne jamais modifier
/// une étape publiée : en ajouter une à la fin.
const MIGRATIONS: [&str; 2] = [
    include_str!("../migrations/0001_accounts.sql"),
    include_str!("../migrations/0002_conversations.sql"),
];

#[derive(Clone)]
pub struct Db(Arc<Shared>);

struct Shared {
    connection: Mutex<Connection>,
    written: watch::Sender<()>,
}

impl Db {
    pub fn open(dir: &Path) -> Result<Self, StartError> {
        DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        let mut connection = Connection::open(dir.join("messagerie.db"))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut connection)?;
        let (written, _) = watch::channel(());
        Ok(Self(Arc::new(Shared { connection: Mutex::new(connection), written })))
    }

    /// Travaille sur la base sans bloquer les autres demandes en cours.
    pub async fn call<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, ApiError> + Send + 'static,
    ) -> Result<T, ApiError> {
        let db = self.clone();
        let work = move || {
            let mut connection = db.lock();
            let before = connection.total_changes();
            let result = work(&mut connection);
            let written = connection.total_changes() != before;
            drop(connection);
            if written {
                db.0.written.send_replace(());
            }
            result
        };
        tokio::task::spawn_blocking(work).await.expect("le travail sur la base ne panique pas")
    }

    /// Prévient après chaque écriture, d'où qu'elle vienne. S'abonner avant de
    /// lire, sinon une écriture entre les deux passerait inaperçue.
    pub fn writes(&self) -> watch::Receiver<()> {
        self.0.written.subscribe()
    }

    /// Bloque tant que la base est occupée : hors du démarrage, passer par `call`.
    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        // Après une panique, SQLite a annulé la transaction : la base reste saine.
        self.0.connection.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn migrate(connection: &mut Connection) -> rusqlite::Result<()> {
    let done: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    for (version, sql) in (1_u32..).zip(MIGRATIONS).skip(done as usize) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", version)?;
        transaction.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[tokio::test]
    async fn data_survives_reopening() {
        let parent = tempfile::tempdir().unwrap();
        let dir = parent.path().join("data");
        let count = |db: Db| async move {
            db.call(|db| {
                db.execute("INSERT INTO secrets VALUES (hex(randomblob(8)), x'00')", [])?;
                Ok(db.query_row("SELECT count(*) FROM secrets", [], |row| row.get(0))?)
            })
            .await
            .unwrap()
        };
        let first: i64 = count(Db::open(&dir).unwrap()).await;
        let second: i64 = count(Db::open(&dir).unwrap()).await;
        assert_eq!((first, second), (1, 2));

        let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "les autres comptes du système n'y ont pas accès");
    }

    #[tokio::test]
    async fn accounts_and_devices_stay_consistent() {
        let dir = tempfile::tempdir().unwrap();
        let orphan = Db::open(dir.path())
            .unwrap()
            .call(|db| {
                let insert = "INSERT INTO devices VALUES (x'01', 'K7Q4-9MTX', x'', x'', x'', 0, 0)";
                Ok(db.execute(insert, [])?)
            })
            .await;
        assert!(orphan.is_err(), "un appareil sans compte doit être refusé");
    }
}
