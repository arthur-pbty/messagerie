//! La mise à jour des apps Windows et Linux, annoncée par le site et signée par Arthur.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

mod support;

use std::path::Path;

use aws_lc_rs::{
    digest::{SHA256, digest},
    rand::SystemRandom,
    rsa::{KeyPair, KeySize},
    signature::{KeyPair as _, RSA_PKCS1_SHA256},
};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use messagerie_app::Failure;
use support::{Phone, Server};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

const ANNOUNCE: &str = if cfg!(windows) { "windows/annonce.txt" } else { "linux/annonce.txt" };
const APP: &str =
    if cfg!(windows) { "windows/Messagerie-installer.exe" } else { "linux/messagerie" };
/// Celle-ci, et une autre.
const SYSTEMS: [&str; 2] = if cfg!(windows) { ["Windows", "Linux"] } else { ["Linux", "Windows"] };

struct Key(KeyPair);

impl Key {
    fn new() -> Self {
        Self(KeyPair::generate(KeySize::Rsa2048).unwrap())
    }

    fn public(&self) -> Vec<u8> {
        self.0.public_key().as_ref().to_vec()
    }

    fn sign(&self, text: &str) -> String {
        let mut signature = vec![0; self.0.public_modulus_len()];
        self.0
            .sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), text.as_bytes(), &mut signature)
            .unwrap();
        format!("{}\n{text}", BASE64_STANDARD.encode(signature))
    }

    fn announce(&self, version: &str, app: &[u8]) -> String {
        self.sign(&told(version, app))
    }
}

fn told(version: &str, app: &[u8]) -> String {
    let print: String =
        digest(&SHA256, app).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    format!("Messagerie pour {}\n{version}\n{}\n{print}\n", SYSTEMS[0], app.len())
}

fn code(result: Result<(), Failure>) -> String {
    match result {
        Ok(()) => "aucune erreur".into(),
        Err(Failure::Refused { code }) => code,
    }
}

async fn found(person: &Phone, key: &Key) -> Option<u32> {
    person.engine.update(130, key.public()).await.map(|update| update.version())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signed_newer_version_is_downloaded_whole() {
    let server = Server::start().await;
    let dir = tempfile::tempdir().unwrap();
    let person = server.open(dir.path()).await;
    let key = Key::new();
    assert_eq!(found(&person, &key).await, None);

    // Plus gros que la plus grande réponse ordinaire.
    let app: Vec<u8> = (0..20_000_000_u32).map(|place| (place % 251) as u8).collect();
    server.publish(APP, &app);
    server.publish(ANNOUNCE, key.announce("131", &app));
    let update = person.engine.update(130, key.public()).await.unwrap();
    assert_eq!(update.version(), 131);
    let to = dir.path().join("maj").join("installer.exe");
    let fetched = person.engine.fetch_update(update, to.to_str().unwrap().into()).await;
    assert_eq!(code(fetched), "aucune erreur");
    assert!(std::fs::read(&to).unwrap() == app);
    assert_eq!(files(to.parent().unwrap()), ["installer.exe"]);
    // L'écran en montre l'avancée, sans la redire à chaque octet.
    let told = person.screen.progress.lock().unwrap();
    assert!(told.iter().all(|(file, _)| file == "mise-a-jour"));
    let told: Vec<f32> = told.iter().map(|(_, done)| *done).collect();
    assert!(told.is_sorted() && (10..=101).contains(&told.len()), "{told:?}");
    assert_eq!((told[0], told[told.len() - 1]), (0.0, 1.0));
}

fn files(dir: &Path) -> Vec<String> {
    let all = std::fs::read_dir(dir).into_iter().flatten();
    all.map(|one| one.unwrap().file_name().into_string().unwrap()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn only_what_arthur_signed_and_newer_counts() {
    let server = Server::start().await;
    let dir = tempfile::tempdir().unwrap();
    let person = server.open(dir.path()).await;
    let (key, other) = (Key::new(), Key::new());
    let app = b"l'app";
    let good = key.announce("131", app);
    let (signature, text) = good.split_once('\n').unwrap();
    for (what, announced) in [
        ("la même version", key.announce("130", app)),
        ("une version plus ancienne", key.announce("129", app)),
        ("la clé d'un autre", other.announce("131", app)),
        ("un texte changé", format!("{signature}\n{}", text.replace("131", "132"))),
        ("sans signature", format!("\n{text}")),
        ("une signature abîmée", format!("AAAA{signature}\n{text}")),
        (
            "signé, mais pour un autre système",
            key.sign(&told("131", app).replace(SYSTEMS[0], SYSTEMS[1])),
        ),
        ("signé, mais avec une suite", key.sign(&format!("{}suite\n", told("131", app)))),
        ("la page d'accueil", "<!doctype html>".into()),
        ("rien", String::new()),
    ] {
        server.publish(ANNOUNCE, announced);
        assert_eq!(found(&person, &key).await, None, "{what}");
    }
    server.publish(ANNOUNCE, good);
    assert_eq!(found(&person, &key).await, Some(131));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_app_never_stays() {
    let mut server = Server::start().await;
    let dir = tempfile::tempdir().unwrap();
    let person = server.open(dir.path()).await;
    let key = Key::new();
    server.publish(ANNOUNCE, key.announce("131", b"l'app"));
    let folder = dir.path().join("maj");
    let to = folder.join("installer.exe").to_str().unwrap().to_owned();
    for (app, error) in [
        (Some("l'apq"), "invalid_file"),
        (Some("l'ap"), "invalid_file"),
        (Some("l'app, et la suite"), "invalid_file"),
        (None, "network"),
    ] {
        let update = person.engine.update(130, key.public()).await.unwrap();
        match app {
            Some(app) => server.publish(APP, app),
            None => server.go_away().await,
        }
        assert_eq!(code(person.engine.fetch_update(update, to.clone()).await), error, "{app:?}");
        assert!(files(&folder).is_empty(), "{app:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interrupted_download_says_so() {
    let key = Key::new();
    let announced = key.announce("131", &[7; 1000]);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let (mut asked, _) = listener.accept().await.unwrap();
            let announced = announced.clone();
            tokio::spawn(async move {
                let mut request = vec![0; 4096];
                let read = asked.read(&mut request).await.unwrap();
                let wanted = String::from_utf8_lossy(&request[..read]).into_owned();
                let (length, body) = if wanted.starts_with(&format!("GET /{ANNOUNCE}")) {
                    (announced.len(), announced.into_bytes())
                } else {
                    // Il en promet mille, et s'arrête.
                    (1000, vec![7; 400])
                };
                let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {length}\r\n\r\n");
                asked.write_all(head.as_bytes()).await.unwrap();
                asked.write_all(&body).await.unwrap();
            });
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let person = Phone::at(url, dir.path()).await;
    let update = person.engine.update(130, key.public()).await.unwrap();
    let to = dir.path().join("maj").join("installer.exe");
    let fetched = person.engine.fetch_update(update, to.to_str().unwrap().into()).await;
    assert_eq!(code(fetched), "network");
    assert!(files(to.parent().unwrap()).is_empty());
}
