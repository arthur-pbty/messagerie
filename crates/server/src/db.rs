//! Base SQLite : un seul fichier à sauvegarder.

use std::{
    fs::{DirBuilder, OpenOptions, Permissions},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use rusqlite::Connection;
use tokio::sync::watch;

use crate::error::{ApiError, StartError};

/// Une base existante reçoit les étapes qui lui manquent. Ne jamais modifier
/// une étape publiée : en ajouter une à la fin.
const MIGRATIONS: [&str; 6] = [
    include_str!("../migrations/0001_accounts.sql"),
    include_str!("../migrations/0002_conversations.sql"),
    include_str!("../migrations/0003_discussion.sql"),
    include_str!("../migrations/0004_comfort.sql"),
    include_str!("../migrations/0005_push.sql"),
    include_str!("../migrations/0006_silent.sql"),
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
        let file = dir.join("messagerie.db");
        only_for_us(&file)?;
        let mut connection = Connection::open(file)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        // Ce qui est effacé ne se retrouve pas dans le fichier.
        connection.pragma_update(None, "secure_delete", true)?;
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

/// Interdit la base aux autres comptes de la machine, même si son dossier leur est
/// ouvert. SQLite donne les mêmes droits aux fichiers qu'il crée à côté.
fn only_for_us(file: &Path) -> std::io::Result<()> {
    const OURS: u32 = 0o600;
    let opened = OpenOptions::new().append(true).create(true).mode(OURS).open(file)?;
    // Un fichier qui existait déjà garde sinon ses anciens droits.
    opened.set_permissions(Permissions::from_mode(OURS))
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

    // `mkdir data` à la main, ou une copie remise en place après une panne.
    #[test]
    fn the_database_is_private_in_an_existing_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mode = |name: &str| {
            std::fs::metadata(dir.path().join(name)).unwrap().permissions().mode() & 0o777
        };
        let open_to_all = |name: &str, mode| {
            let permissions = Permissions::from_mode(mode);
            std::fs::set_permissions(dir.path().join(name), permissions).unwrap();
        };
        open_to_all("", 0o755);
        let db = Db::open(dir.path()).unwrap();
        for name in ["messagerie.db", "messagerie.db-wal", "messagerie.db-shm"] {
            assert_eq!(mode(name), 0o600, "{name}");
        }
        drop(db);

        open_to_all("messagerie.db", 0o644);
        let _db = Db::open(dir.path()).unwrap();
        for name in ["messagerie.db", "messagerie.db-wal", "messagerie.db-shm"] {
            assert_eq!(mode(name), 0o600, "{name}, après une copie");
        }
    }

    #[test]
    fn an_older_database_is_upgraded() {
        let dir = tempfile::tempdir().unwrap();
        let old = Connection::open(dir.path().join("messagerie.db")).unwrap();
        for sql in &MIGRATIONS[..2] {
            old.execute_batch(sql).unwrap();
        }
        old.pragma_update(None, "user_version", 2).unwrap();
        old.execute_batch(
            "INSERT INTO conversations (id, last_seq) VALUES (x'01', 1);
             INSERT INTO entries VALUES (x'01', 1, 'message', 'K7Q4-9MTX', x'02', x'03', x'04', 5);",
        )
        .unwrap();
        drop(old);

        let db = Db::open(dir.path()).unwrap();
        let kept = "SELECT mls, about, erased FROM entries WHERE message_id = x'03'";
        let kept: (Vec<u8>, Option<Vec<u8>>, bool) = db
            .lock()
            .query_row(kept, [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap();
        assert_eq!(kept, (vec![4], None, false));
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
