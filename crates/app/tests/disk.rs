//! Ce que l'app laisse sur l'appareil.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

use std::{fs, path::Path};

use messagerie_app::Disk;
use messagerie_core::{Record, Storage};
use rusqlite::Connection;
use tempfile::TempDir;
use zeroize::Zeroizing;

const KEY: [u8; 32] = [1; 32];

fn record(key: &str, value: Option<&str>) -> Record {
    let value = value.map(|value| Zeroizing::new(value.as_bytes().to_vec()));
    Record { key: key.to_owned(), value }
}

async fn read(disk: &Disk, key: &str) -> Option<String> {
    let value = disk.read(key).await.unwrap()?;
    Some(String::from_utf8(value.to_vec()).unwrap())
}

fn change(path: &Path, sql: &str) {
    assert!(Connection::open(path).unwrap().execute(sql, []).unwrap() > 0);
}

#[tokio::test]
async fn it_keeps_what_it_is_given() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("a.db");
    let disk = Disk::open(&path, &KEY).unwrap();
    assert_eq!(read(&disk, "a").await, None);
    disk.write(vec![record("a", Some("un")), record("b", Some("deux"))]).await.unwrap();
    disk.write(vec![record("a", Some("trois")), record("b", None)]).await.unwrap();
    drop(disk);

    let disk = Disk::open(&path, &KEY).unwrap();
    assert_eq!((read(&disk, "a").await.as_deref(), read(&disk, "b").await), (Some("trois"), None));
    disk.replace(vec![record("c", Some("quatre"))]).await.unwrap();
    assert_eq!((read(&disk, "a").await, read(&disk, "c").await.as_deref()), (None, Some("quatre")));
}

#[tokio::test]
async fn nothing_readable_reaches_the_disk() {
    let dir = TempDir::new().unwrap();
    let disk = Disk::open(&dir.path().join("a.db"), &KEY).unwrap();
    disk.write(vec![record("state", Some("un secret bien reconnaissable"))]).await.unwrap();
    for file in fs::read_dir(dir.path()).unwrap() {
        let bytes = fs::read(file.unwrap().path()).unwrap();
        assert!(!bytes.windows(12).any(|part| part == b"reconnaissab"));
    }
}

#[tokio::test]
async fn what_is_damaged_or_moved_counts_as_missing() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("a.db");
    let disk = Disk::open(&path, &KEY).unwrap();
    disk.write(vec![record("a", Some("un")), record("b", Some("deux"))]).await.unwrap();

    let other = Disk::open(&path, &[2; 32]).unwrap();
    assert_eq!(read(&other, "a").await, None, "une autre clé");
    change(&path, "UPDATE records SET value = (SELECT value FROM records WHERE key = 'b')");
    assert_eq!(read(&disk, "a").await, None, "la valeur d'une autre ligne");
    assert_eq!(read(&disk, "b").await.as_deref(), Some("deux"));
    change(&path, "UPDATE records SET value = x'00'");
    assert_eq!(read(&disk, "b").await, None, "coupée");
}

#[tokio::test]
async fn a_failed_write_changes_nothing() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("a.db");
    let disk = Disk::open(&path, &KEY).unwrap();
    disk.write(vec![record("a", Some("un"))]).await.unwrap();
    let refuse = "CREATE TRIGGER t BEFORE INSERT ON records WHEN NEW.key = 'z'
                  BEGIN SELECT RAISE(ABORT, 'plein'); END";
    Connection::open(&path).unwrap().execute_batch(refuse).unwrap();
    assert!(disk.replace(vec![record("a", Some("deux")), record("z", Some("x"))]).await.is_err());
    assert_eq!(read(&disk, "a").await.as_deref(), Some("un"));
}
