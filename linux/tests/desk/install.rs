//! S'installer, se mettre à jour, s'en aller.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::LazyLock,
};

use aws_lc_rs::{
    digest::{SHA256, digest},
    rand::SystemRandom,
    rsa::{KeyPair, KeySize},
    signature::{KeyPair as _, RSA_PKCS1_SHA256},
};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use messagerie_linux::words;
use tempfile::TempDir;

use crate::{SERVERS, desk::Desk, support::Server};

const APP: &str = env!("CARGO_BIN_EXE_messagerie");

/// L'app d'essai, sans ce qui ne sert qu'à la déboguer.
static LIGHT: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let to = TempDir::new().unwrap();
    let to = to.path().join("messagerie");
    assert!(Command::new("strip").args([APP, "-o"]).arg(&to).status().unwrap().success());
    fs::read(to).unwrap()
});

struct Site {
    server: Server,
    key: KeyPair,
    desk: Desk,
}

impl Site {
    /// Léa a un compte, et l'app qu'elle vient de télécharger.
    fn new() -> (Self, PathBuf) {
        let server = SERVERS.block_on(Server::start());
        let key = KeyPair::generate(KeySize::Rsa2048).unwrap();
        let public = BASE64_STANDARD.encode(key.public_key().as_ref());
        let settings = [format!("MESSAGERIE_KEY={public}"), "MESSAGERIE_VERSION=130".into()];
        let settings = settings.each_ref().map(String::as_str);
        let mut desk = Desk::set(TempDir::new().unwrap(), &server.url(), &settings);
        desk.sign_up("Léa");
        desk.close();
        let file = Path::new(&desk.home()).join("Téléchargements/messagerie");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, &*LIGHT).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        (Self { server, key, desk }, file)
    }

    fn installed() -> (Self, PathBuf) {
        let (mut site, file) = Self::new();
        site.desk.run(&file, &[]);
        site.desk.click(words::INSTALL);
        site.desk.see(words::CONVERSATIONS_EMPTY);
        (site, file)
    }

    fn program(&mut self) -> PathBuf {
        Path::new(&self.desk.home()).join(".local/lib/messagerie-essai/messagerie")
    }

    fn entry(&self) -> PathBuf {
        self.desk.dir.path().join("applications/fr.arthurp.messagerie.essai.desktop")
    }

    fn announce(&self, version: u32, app: &[u8]) {
        let print = digest(&SHA256, app);
        let print: String = print.as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        let told = format!("Messagerie pour Linux\n{version}\n{}\n{print}\n", app.len());
        let mut signature = vec![0; self.key.public_modulus_len()];
        self.key
            .sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), told.as_bytes(), &mut signature)
            .unwrap();
        let told = format!("{}\n{told}", BASE64_STANDARD.encode(signature));
        self.server.publish("linux/annonce.txt", told);
    }
}

/// Combien d'apps ouvertes viennent de ce fichier.
fn running(program: &str) -> usize {
    let all = fs::read_dir("/proc").unwrap().flatten();
    let all = all.filter_map(|one| fs::read_link(one.path().join("exe")).ok());
    all.filter(|one| one.to_str() == Some(program)).count()
}

#[test]
fn it_installs_itself() {
    let (mut site, file) = Site::new();
    site.desk.run(&file, &[]);
    site.desk.see(words::INSTALL_TITLE);
    site.desk.focused(words::INSTALL);
    site.desk.picture("installer");
    site.desk.click(words::INSTALL);
    // Elle s'ouvre, avec ce qu'elle gardait.
    site.desk.see(words::CONVERSATIONS_EMPTY);
    assert!(site.program().exists() && site.entry().exists());
    site.desk.close();
    // Le fichier téléchargé, ouvert de nouveau, ne redemande rien.
    site.desk.run(&file, &[]);
    site.desk.see(words::CONVERSATIONS_EMPTY);
    site.desk.close();
}

#[test]
fn it_can_be_tried_first() {
    let (mut site, file) = Site::new();
    let home = PathBuf::from(site.desk.home());
    // Un disque qui refuse.
    fs::create_dir_all(home.join(".local/lib")).unwrap();
    let lock = |mode| {
        let permissions = fs::Permissions::from_mode(mode);
        fs::set_permissions(home.join(".local/lib"), permissions).unwrap();
    };
    lock(0o500);
    site.desk.settings.push("NOTIFIES=1".into());
    site.desk.run(&file, &[]);
    site.desk.click(words::INSTALL);
    site.desk.see(words::INSTALL_FAILED);
    site.desk.picture("installer-refuse");
    lock(0o700);
    site.desk.click(words::INSTALL_WITHOUT);
    site.desk.see(words::CONVERSATIONS_EMPTY);
    assert!(!site.entry().exists());
    site.desk.pause(1_000);
    // Ce fichier peut disparaître : elle ne promet pas de prévenir.
    assert!(!site.desk.has(words::NOTIFY_OFFER));
    site.desk.click(words::ACCOUNT);
    site.desk.see(words::ACCOUNT_LOGOUT);
    assert!(!site.desk.has(words::UNINSTALL));
    site.desk.close();
}

/// L'ancienne est ouverte : elle finit, et laisse la place.
#[test]
fn a_newer_one_replaces_the_open_one() {
    let (mut site, file) = Site::installed();
    site.desk.settings.push("MESSAGERIE_VERSION=131".into());
    // Interrogée, l'ancienne dirait la même chose : une autre répond pour elle.
    let program = site.program();
    fs::remove_file(&program).unwrap();
    fs::write(&program, "#!/bin/sh\necho 130\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let gone = format!("{} (deleted)", program.display());
    assert_eq!(running(&gone), 1);
    site.desk.run(&file, &[]);
    site.desk.see(words::INSTALL_NEWER_TITLE);
    site.desk.click(words::INSTALL_NEWER);
    // L'ancienne montre la même chose : l'installateur se ferme après elle.
    site.desk.gone(words::INSTALL_NEWER_TITLE);
    site.desk.see(words::CONVERSATIONS_EMPTY);
    assert!(fs::read(&program).unwrap() == *LIGHT);
    assert_eq!((running(&gone), running(program.to_str().unwrap())), (0, 1));
    assert_eq!(site.desk.windows(), 1);
    site.desk.close();
}

#[test]
fn it_updates_itself() {
    let (mut site, _) = Site::installed();
    site.desk.close();
    // La nouvelle version : la même, qui en dit une autre.
    let next =
        |version| format!("#!/bin/sh\nexport MESSAGERIE_VERSION={version}\nexec '{APP}' \"$@\"\n");
    site.announce(131, next(131).as_bytes());
    site.server.publish("linux/messagerie", "abîmée");
    let program = site.program();
    site.desk.run(&program, &[]);
    site.desk.see(words::UPDATE_OFFER);
    site.desk.picture("mise-a-jour");
    site.desk.click(words::UPDATE_TAKE);
    site.desk.see(words::update_failed("invalid_file"));
    site.desk.picture("mise-a-jour-abimee");

    // Elle ne démarre pas ici : l'ancienne reste.
    let broken = "#!/bin/sh\nexit 1\n";
    site.announce(131, broken.as_bytes());
    site.server.publish("linux/messagerie", broken);
    site.desk.click(words::RETRY);
    site.desk.see(words::update_failed("system"));

    site.announce(131, next(131).as_bytes());
    site.server.publish("linux/messagerie", next(131));
    site.desk.click(words::RETRY);
    site.desk.gone(words::update_failed("system"));
    site.desk.see(words::CONVERSATIONS_EMPTY);
    site.desk.gone(words::UPDATE_INSTALLING);
    assert_eq!(fs::read_to_string(&program).unwrap(), next(131));
    assert_eq!(site.desk.windows(), 1);
    site.desk.close();
}

#[test]
fn it_leaves_with_or_without_the_messages() {
    let (mut site, file) = Site::installed();
    let data = Desk::data(site.desk.dir.path());
    site.desk.click(words::ACCOUNT);
    site.desk.click(words::UNINSTALL);
    site.desk.see(words::UNINSTALL_TITLE);
    site.desk.focused(words::CANCEL);
    site.desk.picture("desinstaller");
    site.desk.answer(words::UNINSTALL_ACTION);
    site.desk.over_with();
    assert!(!site.program().exists() && !site.entry().exists());
    assert!(data.join("messagerie.db").exists());

    // Réinstallée, elle retrouve tout. Le menu sait aussi la désinstaller.
    site.desk.run(&file, &[]);
    site.desk.click(words::INSTALL);
    site.desk.see(words::CONVERSATIONS_EMPTY);
    site.desk.close();
    // Même si c'est une autre copie qui est ouverte.
    let program = site.program();
    site.desk.run(&file, &["--sans-installer"]);
    site.desk.see(words::CONVERSATIONS_EMPTY);
    site.desk.again(&program, &["--desinstaller"]);
    site.desk.see(words::UNINSTALL_TITLE);
    site.desk.tick(words::UNINSTALL_ERASE);
    site.desk.answer(words::UNINSTALL_ACTION);
    site.desk.over_with();
    assert!(!program.exists() && !data.exists());
}
