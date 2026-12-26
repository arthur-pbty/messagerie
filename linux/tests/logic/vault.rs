use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::{Command, Stdio},
};

use messagerie_linux::vault::{Refusal, Vault};
use tempfile::TempDir;

use crate::computer::on_screen;

/// Le nom de la clé dans le trousseau d'essai.
const NAME: &str = "fr.arthurp.messagerie.essais";

/// Présent seulement dans un bureau à part.
const APART: &str = "MESSAGERIE_APART";

/// Lancés à la main, ces essais toucheraient au trousseau de la personne.
fn only_apart() {
    assert!(std::env::var_os(APART).is_some(), "à lancer par l'essai du même nom");
}

fn without_keyring(dir: &TempDir) -> Vault {
    Vault::new(dir.path().to_owned(), None)
}

/// Le moteur a commencé à y écrire.
fn fill(dir: &TempDir) {
    fs::write(dir.path().join("messagerie.db"), "chiffré").unwrap();
}

#[test]
fn without_a_keyring_the_key_is_a_private_file() {
    on_screen(async {
        let dir = TempDir::new().unwrap();
        let key = without_keyring(&dir).key().await.unwrap();
        assert_eq!(key.len(), 32);
        fill(&dir);
        assert_eq!(without_keyring(&dir).key().await.unwrap(), key);
        let file = fs::metadata(dir.path().join("key")).unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o600);
    });
}

#[test]
fn a_lost_key_is_never_replaced_alone() {
    on_screen(async {
        let dir = TempDir::new().unwrap();
        let before = without_keyring(&dir).key().await.unwrap();
        fill(&dir);
        fs::remove_file(dir.path().join("key")).unwrap();
        assert_eq!(without_keyring(&dir).key().await, Err(Refusal::Unreadable));
        assert!(!dir.path().join("key").exists());
        for wrong in [&[1, 2, 3][..], &[7; 32]] {
            fs::write(dir.path().join("key"), wrong).unwrap();
            assert_eq!(without_keyring(&dir).key().await, Err(Refusal::Unreadable));
        }

        without_keyring(&dir).forget().await.unwrap();
        assert!(!dir.path().join("messagerie.db").exists());
        assert_ne!(without_keyring(&dir).key().await.unwrap(), before);
    });
}

#[test]
fn a_cut_during_the_writing_leaves_no_half_key() {
    on_screen(async {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("key.new"), [1, 2, 3]).unwrap();
        let key = without_keyring(&dir).key().await.unwrap();
        fill(&dir);
        assert_eq!(without_keyring(&dir).key().await.unwrap(), key);
    });
}

/// Relance un essai de ce fichier avec un bus et un trousseau à part : jamais ceux de la
/// personne.
fn apart(test: &str, keyring: &str) {
    let home = TempDir::new().unwrap();
    let run = home.path().join("run");
    fs::create_dir(&run).unwrap();
    fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
    let script = format!(r#"{keyring} exec "$0" --exact vault::{test} --ignored --nocapture"#);
    let done = Command::new("dbus-run-session")
        .args(["--", "sh", "-c", &script])
        .arg(std::env::current_exe().unwrap())
        .env_clear()
        .env("PATH", "/usr/bin")
        .env(APART, "oui")
        .env("HOME", home.path())
        .env("XDG_RUNTIME_DIR", &run)
        // Aucun trousseau ne se lance tout seul.
        .env("XDG_DATA_DIRS", home.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let told = String::from_utf8_lossy(&done.stdout);
    let told = format!("{told}{}", String::from_utf8_lossy(&done.stderr));
    assert!(done.status.success() && told.contains("1 passed"), "{told}");
}

const UNLOCKED: &str =
    "echo essai | gnome-keyring-daemon --unlock --components=secrets >/dev/null;";

#[test]
fn the_keyring_keeps_the_key() {
    apart("in_the_keyring", UNLOCKED);
}

#[test]
#[ignore = "lancé par `the_keyring_keeps_the_key`, avec un trousseau à part"]
fn in_the_keyring() {
    only_apart();
    on_screen(async {
        let dir = TempDir::new().unwrap();
        let vault = || Vault::new(dir.path().to_owned(), Some(NAME));
        let key = vault().key().await.unwrap();
        assert_eq!(key.len(), 32);
        // Le dossier manque, son disque n'est peut-être pas branché : la clé des vraies
        // données reste la même.
        let missing = TempDir::new().unwrap();
        assert_eq!(Vault::new(missing.path().to_owned(), Some(NAME)).key().await.unwrap(), key);
        fill(&dir);
        assert_eq!(vault().key().await.unwrap(), key);
        for file in fs::read_dir(dir.path()).unwrap() {
            assert_ne!(fs::read(file.unwrap().path()).unwrap(), *key);
        }

        let other = TempDir::new().unwrap();
        fill(&other);
        let lost = Vault::new(other.path().to_owned(), Some("fr.arthurp.messagerie.autre"));
        assert_eq!(lost.key().await, Err(Refusal::Unreadable));

        // Fermé, le trousseau n'a pas perdu la clé : ce n'est pas le moment de tout effacer.
        assert!(Command::new("secret-tool").arg("lock").status().unwrap().success());
        assert_eq!(vault().key().await, Err(Refusal::Closed));
        let missing = TempDir::new().unwrap();
        let elsewhere = Vault::new(missing.path().to_owned(), Some(NAME));
        assert_eq!(elsewhere.key().await, Err(Refusal::Closed));
    });
}

#[test]
fn a_computer_without_a_keyring_still_works() {
    apart("no_keyring", "");
}

#[test]
#[ignore = "lancé par `a_computer_without_a_keyring_still_works`, sans trousseau"]
fn no_keyring() {
    only_apart();
    on_screen(async {
        let dir = TempDir::new().unwrap();
        let vault = Vault::new(dir.path().to_owned(), Some(NAME));
        let key = vault.key().await.unwrap();
        fill(&dir);
        assert_eq!(vault.key().await.unwrap(), key);
        assert!(dir.path().join("key").exists());
    });
}
