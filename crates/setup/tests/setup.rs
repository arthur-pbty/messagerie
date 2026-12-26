//! L'app arrive entière, ou pas du tout.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use messagerie_setup::{Broken, Pack, recover, replace, wrap};
use ruzstd::encoding::{CompressionLevel, compress_to_vec};
use tempfile::TempDir;

const PROGRAM: &[u8] = b"MZ le programme";

fn squeeze(plain: Vec<u8>) -> io::Result<Vec<u8>> {
    Ok(compress_to_vec(&plain[..], CompressionLevel::Fastest))
}

/// Un installateur, et l'app qu'il porte.
fn made(dir: &Path) -> (PathBuf, Vec<(&'static str, Vec<u8>)>) {
    let app = vec![
        ("Assets/icon.ico", vec![1, 2, 3]),
        ("Call/assets/page.js", b"const a = 1;".repeat(1000)),
        ("Messagerie.exe", (0..3_000_000_u32).map(|place| (place % 253) as u8).collect()),
        ("vide.txt", Vec::new()),
    ];
    for (name, content) in &app {
        let path = dir.join("app").join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    fs::write(dir.join("programme.exe"), PROGRAM).unwrap();
    let to = dir.join("installer.exe");
    wrap(&dir.join("programme.exe"), &dir.join("app"), 131, &to, squeeze).unwrap();
    (to, app)
}

#[test]
fn the_app_comes_out_as_it_went_in() {
    let dir = TempDir::new().unwrap();
    let (installer, app) = made(dir.path());
    let mut pack = Pack::open(&installer).unwrap();
    assert_eq!(pack.version, 131);
    assert_eq!(pack.size, app.iter().map(|(_, content)| content.len() as u64).sum::<u64>());
    pack.check().unwrap();
    let to = dir.path().join("sorti");
    let mut seen = Vec::new();
    pack.unfold(&to, |done| {
        seen.push(done);
        true
    })
    .unwrap();
    assert!(seen.is_sorted() && seen.last() == Some(&1.0), "{seen:?}");
    for (name, content) in app {
        assert!(fs::read(to.join(name)).unwrap() == content, "{name}");
    }

    // Celui qui désinstalle n'a pas besoin de l'app.
    let bare = dir.path().join("nu.exe");
    pack.bare(&bare).unwrap();
    assert_eq!(fs::read(&bare).unwrap(), PROGRAM);
    assert!(matches!(Pack::open(&bare), Err(Broken::Empty)));
}

#[test]
fn an_installer_badly_downloaded_is_refused() {
    let dir = TempDir::new().unwrap();
    let (installer, _) = made(dir.path());
    let whole = fs::read(&installer).unwrap();
    let bad = dir.path().join("mal.exe");
    // Coupé, il n'a plus sa fin.
    fs::write(&bad, &whole[..whole.len() - 1000]).unwrap();
    assert!(matches!(Pack::open(&bad), Err(Broken::Empty)));
    // Un seul octet a changé.
    let mut changed = whole.clone();
    changed[PROGRAM.len() + 200] ^= 1;
    fs::write(&bad, changed).unwrap();
    assert!(matches!(Pack::open(&bad).unwrap().check(), Err(Broken::Damaged)));
}

#[test]
fn stopping_stops() {
    let dir = TempDir::new().unwrap();
    let (installer, _) = made(dir.path());
    let mut pack = Pack::open(&installer).unwrap();
    let stopped = pack.unfold(&dir.path().join("sorti"), |done| done < 0.5);
    assert!(matches!(stopped, Err(Broken::Stopped)));
}

#[test]
fn a_file_never_lands_outside() {
    let dir = TempDir::new().unwrap();
    let (program, installer) = (dir.path().join("programme.exe"), dir.path().join("i.exe"));
    fs::write(&program, PROGRAM).unwrap();
    fs::create_dir(dir.path().join("app")).unwrap();
    for path in ["../dehors", "/dehors", "a/../../dehors"] {
        wrap(&program, &dir.path().join("app"), 1, &installer, |_| {
            let mut plain = (path.len() as u32).to_le_bytes().to_vec();
            plain.extend(path.as_bytes());
            plain.extend(0_u64.to_le_bytes());
            plain.extend(0_u32.to_le_bytes());
            squeeze(plain)
        })
        .unwrap();
        let mut pack = Pack::open(&installer).unwrap();
        pack.check().unwrap();
        let unfolded = pack.unfold(&dir.path().join("sorti"), |_| true);
        assert!(matches!(unfolded, Err(Broken::Damaged)), "{path}");
    }
}

fn folder(dir: &Path, name: &str, version: &str) -> PathBuf {
    let path = dir.join(name);
    fs::create_dir(&path).unwrap();
    fs::write(path.join("version"), version).unwrap();
    path
}

fn version(place: &Path) -> String {
    fs::read_to_string(place.join("version")).unwrap()
}

#[test]
fn the_new_app_takes_the_place_of_the_old_one() {
    let dir = TempDir::new().unwrap();
    let (place, old) = (dir.path().join("Messagerie"), dir.path().join("ancien"));
    // La première fois, il n'y a rien à remplacer.
    replace(&folder(dir.path(), "nouveau", "1"), &place, &old).unwrap();
    assert_eq!(version(&place), "1");
    replace(&folder(dir.path(), "nouveau", "2"), &place, &old).unwrap();
    assert_eq!(version(&place), "2");
    assert!(!old.exists());
}

#[test]
fn a_failed_replacement_leaves_the_old_app() {
    let dir = TempDir::new().unwrap();
    let place = folder(dir.path(), "Messagerie", "1");
    let old = dir.path().join("ancien");
    replace(&dir.path().join("absent"), &place, &old).unwrap_err();
    assert_eq!(version(&place), "1");
    assert!(!old.exists());
}

#[test]
fn a_power_cut_in_the_middle_is_repaired() {
    let dir = TempDir::new().unwrap();
    let place = dir.path().join("Messagerie");
    // Coupé entre les deux déplacements.
    let old = folder(dir.path(), "ancien", "1");
    recover(&place, &old).unwrap();
    assert_eq!(version(&place), "1");
    // Coupé pendant qu'elle effaçait l'ancienne.
    let old = folder(dir.path(), "ancien", "0");
    replace(&folder(dir.path(), "nouveau", "2"), &place, &old).unwrap();
    assert_eq!(version(&place), "2");
    assert!(!old.exists());
}
