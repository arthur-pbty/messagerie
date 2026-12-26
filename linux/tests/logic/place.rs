//! Là où l'app s'installe.

use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use messagerie_linux::place::Place;
use tempfile::TempDir;

const ID: &str = "fr.arthurp.messagerie.essai";

struct Home(TempDir);

impl Home {
    fn new() -> Self {
        let home = Self(TempDir::new().unwrap());
        fs::create_dir(home.at("Téléchargements")).unwrap();
        home
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn place(&self) -> Place {
        Place::new(ID, "messagerie", self.0.path(), &self.at("data"), &self.at("config"))
    }

    /// Un programme téléchargé, qui ne sait que dire sa version.
    fn downloaded(&self, version: &str) -> PathBuf {
        let file = self.at("Téléchargements/messagerie");
        fs::write(&file, format!("#!/bin/sh\necho {version}\n")).unwrap();
        // Une archive ouverte par un outil peu soigneux.
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
        file
    }

    fn lock(&self, path: &str, is_locked: bool) {
        let mode = if is_locked { 0o500 } else { 0o700 };
        fs::set_permissions(self.at(path), fs::Permissions::from_mode(mode)).unwrap();
    }
}

fn files(dir: &Path) -> Vec<String> {
    let mut all = Vec::new();
    for one in fs::read_dir(dir).into_iter().flatten() {
        let one = one.unwrap().path();
        if one.is_dir() {
            all.extend(files(&one));
        } else {
            all.push(one.file_name().unwrap().to_str().unwrap().to_owned());
        }
    }
    all.sort();
    all
}

#[test]
fn it_goes_in_the_menu() {
    let home = Home::new();
    let place = home.place();
    assert_eq!(place.installed(), None);
    place.install(&home.downloaded("130")).unwrap();
    assert_eq!(place.installed(), Some(130));
    assert_eq!(fs::metadata(place.program()).unwrap().permissions().mode() & 0o777, 0o755);
    assert_eq!(files(&home.at(".local")), ["messagerie"]);
    let entry = home.at(&format!("data/applications/{ID}.desktop"));
    let checked = Command::new("desktop-file-validate").arg(&entry).output().unwrap();
    assert!(checked.status.success(), "{}", String::from_utf8_lossy(&checked.stdout));
    assert_eq!(files(&home.at("data")), [format!("{ID}.desktop"), format!("{ID}.svg")]);
}

#[test]
fn a_new_one_takes_its_place() {
    let home = Home::new();
    let place = home.place();
    place.install(&home.downloaded("130")).unwrap();
    place.install(&home.downloaded("131")).unwrap();
    assert_eq!(place.installed(), Some(131));
    // Le menu perdu, il faut pouvoir recommencer.
    fs::remove_dir_all(home.at("data")).unwrap();
    assert_eq!(place.installed(), None);
}

#[test]
fn a_refused_disk_keeps_the_old_one() {
    let home = Home::new();
    let place = home.place();
    place.install(&home.downloaded("130")).unwrap();
    home.lock(".local/lib/messagerie", true);
    let refused = place.install(&home.downloaded("131"));
    home.lock(".local/lib/messagerie", false);
    assert!(refused.is_err());
    assert_eq!(place.installed(), Some(130));
    assert!(place.install(&home.at("rien")).is_err());
    assert_eq!(files(&home.at(".local")), ["messagerie"]);
}

/// La mise à jour, déjà vérifiée par le moteur.
#[test]
fn only_what_starts_replaces_it() {
    let home = Home::new();
    let place = home.place();
    place.install(&home.downloaded("130")).unwrap();
    for (what, says) in [("une autre", "echo 131"), ("rien", ""), ("un refus", "echo 132; exit 1")]
    {
        fs::create_dir_all(place.newer().parent().unwrap()).unwrap();
        fs::write(place.newer(), format!("#!/bin/sh\n{says}\n")).unwrap();
        assert!(place.replace(132).is_err(), "{what}");
        assert_eq!(place.installed(), Some(130), "{what}");
    }
    fs::create_dir_all(place.newer().parent().unwrap()).unwrap();
    fs::write(place.newer(), "#!/bin/sh\necho 132\n").unwrap();
    place.replace(132).unwrap();
    assert_eq!(place.installed(), Some(132));
    assert_eq!(files(&home.at(".local")), ["messagerie"]);
}

#[test]
fn it_leaves_nothing_behind() {
    let home = Home::new();
    let place = home.place();
    // Rien à enlever : ce n'est pas une erreur.
    place.remove().unwrap();
    place.install(&home.downloaded("130")).unwrap();
    fs::write(home.at(".local/lib/voisin"), "à quelqu'un d'autre").unwrap();
    place.remove().unwrap();
    assert_eq!(place.installed(), None);
    assert_eq!(files(&home.at(".local")), ["voisin"]);
    assert!(files(&home.at("data")).is_empty());
}

#[test]
fn it_offers_only_what_the_person_downloaded() {
    let home = Home::new();
    let place = home.place();
    let file = home.downloaded("130");
    assert!(place.is_downloaded(&file));
    // Posée par le système.
    assert!(!place.is_downloaded(Path::new("/usr/bin/env")));
    place.install(&file).unwrap();
    assert!(!place.is_downloaded(&place.program()));
}

/// Un dossier personnel rangé ailleurs : le système donne le vrai chemin du programme.
#[test]
fn a_linked_home_is_the_same_place() {
    let home = Home::new();
    let link = home.at("lien");
    symlink(home.0.path(), &link).unwrap();
    let place = Place::new(ID, "messagerie", &link, &home.at("data"), &home.at("config"));
    place.install(&home.downloaded("130")).unwrap();
    let real = fs::canonicalize(place.program()).unwrap();
    assert_ne!(real, place.program());
    assert!(!place.is_downloaded(&real));
    assert!(
        place.is_installed(&real) && !place.is_installed(&home.at("Téléchargements/messagerie"))
    );
}

/// Un programme qui ne finit jamais n'empêche pas d'en installer un autre.
#[test]
fn a_stuck_one_is_not_waited_for() {
    let home = Home::new();
    let place = home.place();
    place.install(&home.downloaded("130")).unwrap();
    fs::write(place.program(), "#!/bin/sh\nexec sleep 40\n").unwrap();
    let start = Instant::now();
    assert_eq!(place.installed(), None);
    assert!(start.elapsed() < Duration::from_secs(20));
}

/// Coupée ou enlevée dans les réglages du bureau, l'ouverture avec la session le reste.
#[test]
fn the_desktop_settings_win() {
    let home = Home::new();
    let place = home.place();
    let autostart = home.at(&format!("config/autostart/{ID}.desktop"));
    let here = Path::new("/ici/messagerie");
    place.keep_with_session(here).unwrap();
    assert!(!autostart.exists());

    place.open_with_session(Path::new("/ailleurs/messagerie"), true).unwrap();
    place.keep_with_session(here).unwrap();
    let kept = fs::read_to_string(&autostart).unwrap();
    assert!(kept.contains("/ici/messagerie"), "{kept}");

    for off in ["Hidden=true", "X-GNOME-Autostart-enabled=false"] {
        let cut = format!("{}{off}\n", kept.replace("/ici/", "/ailleurs/"));
        fs::write(&autostart, &cut).unwrap();
        place.keep_with_session(here).unwrap();
        assert_eq!(fs::read_to_string(&autostart).unwrap(), cut);
    }
}

/// Déjà réglée pour s'ouvrir avec la session, elle le reste, de sa nouvelle place.
#[test]
fn the_session_opens_the_installed_one() {
    let home = Home::new();
    let place = home.place();
    let autostart = home.at(&format!("config/autostart/{ID}.desktop"));
    place.install(&home.downloaded("130")).unwrap();
    assert!(!autostart.exists());
    place.open_with_session(Path::new("/ailleurs/messagerie"), true).unwrap();
    place.install(&home.downloaded("131")).unwrap();
    let kept = fs::read_to_string(&autostart).unwrap();
    assert!(kept.contains(place.program().to_str().unwrap()), "{kept}");
    place.open_with_session(&place.program(), false).unwrap();
    assert!(!autostart.exists());
}
