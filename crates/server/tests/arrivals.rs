//! Un nouvel appareil montre un QR code, et un téléphone déjà connecté l'accueille.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_core::{Arrival, Arriving, Client, Error, Method, Request, Transport};
use serde_json::{Value, json};
use support::{
    Cut, Disk, Recording, Tampers, TestServer, open,
    phone::{PASSWORD, Phone},
};

const LAPTOP: &str = "Firefox sur Linux";

async fn new_device(server: &TestServer) -> (Phone, Arrival) {
    let mut phone = Phone::new(server).await;
    let arrival = phone.app.arrive(LAPTOP).await.unwrap();
    (phone, arrival)
}

async fn welcome(phone: &mut Phone, arrival: &Arrival, password: &str) -> Result<(), Error> {
    phone.app.welcome(&Arriving::read(&arrival.text()).unwrap(), password).await
}

fn devices(server: &TestServer) -> i64 {
    server.database().query_row("SELECT count(*) FROM devices", [], |row| row.get(0)).unwrap()
}

#[tokio::test]
async fn a_phone_lets_a_new_device_in() {
    let server = TestServer::start();
    let mut phone = Phone::new_account(&server, "Léa").await;
    let (mut laptop, arrival) = new_device(&server).await;
    assert!(!laptop.app.collect(&arrival).await.unwrap(), "personne ne l'a encore accueilli");
    assert_eq!(Arriving::read(&arrival.text()).unwrap().name(), LAPTOP);

    welcome(&mut phone, &arrival, PASSWORD).await.unwrap();
    assert!(laptop.app.collect(&arrival).await.unwrap());
    let account = laptop.app.account().unwrap();
    assert_eq!((account.account_id, account.name.as_str()), (phone.account(), "Léa"));

    laptop.reopen().await;
    let seen = laptop.app.devices().await.unwrap();
    assert!(seen.iter().all(|device| device.verified));
    assert_eq!((seen.len(), seen[0].name.as_deref(), seen[0].current), (2, Some(LAPTOP), true));
}

#[tokio::test]
async fn the_new_device_has_everything_the_account_has() {
    let server = TestServer::start();
    let mut lea = Phone::new_account(&server, "Léa").await;
    let mut tom = Phone::new_account(&server, "Tom").await;
    let link = lea.app.invite().await.unwrap();
    tom.app.open_invitation(&link.secret).await.unwrap();
    let id = tom.app.accept_invitation().await.unwrap();
    tom.sync().await.unwrap();
    lea.sync().await.unwrap();
    tom.write(&id, "Avant").await;
    tom.sync().await.unwrap();

    let (mut laptop, arrival) = new_device(&server).await;
    welcome(&mut lea, &arrival, PASSWORD).await.unwrap();
    assert!(laptop.app.collect(&arrival).await.unwrap());
    laptop.sync().await.unwrap();
    laptop.find(&id, "Avant");
    laptop.write(&id, "Après").await;
    laptop.sync().await.unwrap();
    tom.sync().await.unwrap();
    tom.find(&id, "Après");
}

#[tokio::test]
async fn the_password_is_still_needed() {
    let server = TestServer::start();
    let mut phone = Phone::new_account(&server, "Léa").await;
    let (mut laptop, arrival) = new_device(&server).await;
    let refused = welcome(&mut phone, &arrival, "pas le bon du tout").await.unwrap_err();
    assert_eq!(refused, Error::InvalidCredentials);
    assert!(!laptop.app.collect(&arrival).await.unwrap());
    assert_eq!(devices(&server), 1);

    welcome(&mut phone, &arrival, PASSWORD).await.unwrap();
    assert!(laptop.app.collect(&arrival).await.unwrap());
}

#[tokio::test]
async fn a_code_lasts_five_minutes() {
    let server = TestServer::start();
    let mut phone = Phone::new_account(&server, "Léa").await;
    let (mut laptop, arrival) = new_device(&server).await;
    server.clock.advance(299);
    assert!(!laptop.app.collect(&arrival).await.unwrap());
    server.clock.advance(1);
    assert_eq!(laptop.app.collect(&arrival).await.unwrap_err(), Error::Expired);
    let refused = welcome(&mut phone, &arrival, PASSWORD).await.unwrap_err();
    assert_eq!(refused, Error::Expired);
    assert_eq!(devices(&server), 1, "aucun appareil que personne ne viendra chercher");
}

/// Accueilli au dernier moment, il ne demandait peut-être plus rien : écran éteint, veille.
#[tokio::test]
async fn a_device_welcomed_at_the_last_moment_has_time_to_enter() {
    let server = TestServer::start();
    let mut phone = Phone::new_account(&server, "Léa").await;
    let (mut laptop, arrival) = new_device(&server).await;
    server.clock.advance(299);
    welcome(&mut phone, &arrival, PASSWORD).await.unwrap();
    server.clock.advance(299);
    assert!(laptop.app.collect(&arrival).await.unwrap());
}

#[tokio::test]
async fn asking_twice_enters_once() {
    let server = TestServer::start();
    let mut phone = Phone::new_account(&server, "Léa").await;
    let (mut laptop, arrival) = new_device(&server).await;
    welcome(&mut phone, &arrival, PASSWORD).await.unwrap();
    assert!(laptop.app.collect(&arrival).await.unwrap());
    assert!(laptop.app.collect(&arrival).await.unwrap());
    assert_eq!(laptop.app.devices().await.unwrap().len(), 2);
}

#[tokio::test]
async fn a_code_lets_a_single_device_in() {
    let server = TestServer::start();
    let mut phone = Phone::new_account(&server, "Léa").await;
    let mut other = Phone::new_account(&server, "Tom").await;
    let (mut laptop, arrival) = new_device(&server).await;
    welcome(&mut phone, &arrival, PASSWORD).await.unwrap();
    for again in [&mut phone, &mut other] {
        assert_eq!(welcome(again, &arrival, PASSWORD).await.unwrap_err(), Error::Expired);
    }
    assert_eq!(devices(&server), 3);
    assert!(laptop.app.collect(&arrival).await.unwrap());
    assert_eq!(laptop.account(), phone.account());
}

#[tokio::test]
async fn a_lost_answer_can_be_asked_again() {
    let server = TestServer::start();
    let mut phone = Phone::new_account(&server, "Léa").await;
    let disk = Disk::default();
    let cut = Cut::new(server.visitor("203.0.113.1"), "/v1/arrivals/collect", true);
    let mut unlucky = open(cut, &disk).await;
    let arrival = unlucky.arrive(LAPTOP).await.unwrap();
    welcome(&mut phone, &arrival, PASSWORD).await.unwrap();
    assert_eq!(unlucky.collect(&arrival).await.unwrap_err(), Error::Network);

    let mut laptop: Client<_, _> = open(server.visitor("203.0.113.1"), &disk).await;
    assert!(laptop.collect(&arrival).await.unwrap());
}

#[tokio::test]
async fn a_photo_of_the_code_opens_nothing() {
    let server = TestServer::start();
    let mut phone = Phone::new_account(&server, "Léa").await;
    let laptop = Recording::new(server.visitor("203.0.113.1"));
    let arrival = open(laptop.clone(), &Disk::default()).await.arrive(LAPTOP).await.unwrap();
    welcome(&mut phone, &arrival, PASSWORD).await.unwrap();

    let thief = server.visitor("198.51.100.1");
    let photo = bytes_of(&arrival.text());
    let post = |path: &str, body: Value| Request {
        method: Method::Post,
        path: path.into(),
        token: None,
        body: serde_json::to_vec(&body).unwrap(),
        binary: false,
    };
    for secret in photo.windows(32) {
        let body = json!({ "secret": URL_SAFE_NO_PAD.encode(secret) });
        let refused = thief.send(post("/v1/arrivals/collect", body)).await.unwrap();
        assert_eq!((refused.status, support::code(&refused.body)), (410, "expired".into()));
    }

    // Rouvrir la même case ne la vide pas, et ne la fait pas durer.
    let (opened, _) = laptop.exchange("/v1/arrivals");
    server.clock.advance(200);
    assert_eq!(thief.send(opened).await.unwrap().status, 200);
    let mut owner = open(server.visitor("203.0.113.1"), &Disk::default()).await;
    assert!(owner.collect(&arrival).await.unwrap());
    server.clock.advance(100);
    let mut late = open(server.visitor("203.0.113.1"), &Disk::default()).await;
    assert_eq!(late.collect(&arrival).await.unwrap_err(), Error::Expired);
}

#[tokio::test]
async fn the_server_cannot_read_what_is_handed_over() {
    let server = TestServer::start();
    let name = "Théophile-Gustave";
    let phone = Recording::new(server.visitor("203.0.113.1"));
    let laptop = Recording::new(server.visitor("203.0.113.1"));
    let mut host = open(phone.clone(), &Disk::default()).await;
    host.register(name, PASSWORD, "Pixel").await.unwrap();
    let mut guest = open(laptop.clone(), &Disk::default()).await;
    let arrival = guest.arrive(LAPTOP).await.unwrap();
    host.welcome(&Arriving::read(&arrival.text()).unwrap(), PASSWORD).await.unwrap();
    assert!(guest.collect(&arrival).await.unwrap());

    let mut seen = Vec::new();
    for (request, response) in [phone.exchanges(), laptop.exchanges()].concat() {
        for body in [request.body, response.body] {
            seen.extend_from_slice(&body);
            strings(&serde_json::from_slice(&body).unwrap_or_default(), &mut seen);
        }
    }
    let code = bytes_of(&arrival.text());
    let has = |wanted: &[u8]| seen.windows(wanted.len()).any(|bytes| bytes == wanted);
    assert!(has(&code[..16]), "la recherche doit trouver le nom de la case");
    assert!(!has(&code[64..96]), "sans cette clé, le serveur ne peut pas fabriquer un colis");
    assert!(!has(name.as_bytes()) && !has(LAPTOP.as_bytes()) && !has(PASSWORD.as_bytes()));
}

#[tokio::test]
async fn a_damaged_parcel_is_refused() {
    let server = TestServer::start();
    let mut phone = Phone::new_account(&server, "Léa").await;
    let (mut laptop, arrival) = new_device(&server).await;
    let edit = |body: &mut Value| body["parcel"] = json!(URL_SAFE_NO_PAD.encode([9; 600]));
    let inner = server.visitor("203.0.113.1");
    let mut tampered =
        open(Tampers { inner, path: "/v1/arrivals/accept", edit }, &phone.disk).await;
    let arriving = Arriving::read(&arrival.text()).unwrap();
    tampered.welcome(&arriving, PASSWORD).await.unwrap();
    assert_eq!(laptop.app.collect(&arrival).await.unwrap_err(), Error::Server);
    assert!(laptop.app.account().is_none());
    assert_eq!(phone.app.devices().await.unwrap().len(), 2, "on peut le voir, et l'enlever");
}

#[tokio::test]
async fn endless_codes_are_refused() {
    let server = TestServer::start();
    let mut flooder = open(server.visitor("198.51.100.1"), &Disk::default()).await;
    let mut accepted = 0;
    while flooder.arrive(LAPTOP).await.is_ok() {
        accepted += 1;
        assert!(accepted < 1_000);
    }
    assert_eq!(flooder.arrive(LAPTOP).await.err(), Some(Error::RateLimited));
    assert_eq!(accepted, 20);
}

#[tokio::test]
async fn only_our_codes_are_read() {
    let server = TestServer::start();
    let (_, arrival) = new_device(&server).await;
    let text = arrival.text();
    assert!(!text.contains("://"), "ce n'est pas un lien : seule l'app doit le comprendre");
    let link = "https://messagerie.arthurp.fr/#ami/AAAAAAAAAAAAAAAAAAAAAA";
    for other in ["", link, "bonjour", &text[..text.len() / 2], &format!("{text}!")] {
        assert!(Arriving::read(other).is_none(), "{other}");
    }
}

fn bytes_of(code: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(code.rsplit(' ').next().unwrap()).unwrap()
}

fn strings(value: &Value, into: &mut Vec<u8>) {
    match value {
        Value::String(text) => into.extend(URL_SAFE_NO_PAD.decode(text).unwrap_or_default()),
        Value::Array(values) => values.iter().for_each(|value| strings(value, into)),
        Value::Object(fields) => fields.values().for_each(|value| strings(value, into)),
        _ => {}
    }
}
