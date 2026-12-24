//! Les signaux d'appel passent par le serveur sans y laisser de trace.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use std::time::Duration;

use messagerie_proto::{ConversationId, MessageId, api::LARGEST_SIGNAL};
use serde_json::{Value, json};
use support::{
    TestServer,
    device::{Device, block, friends, refused},
};
use tokio::time::{Instant, sleep};

fn signal(call: &MessageId, people: [&Device; 2], text: &str) -> Value {
    let copies: serde_json::Map<_, _> = people
        .iter()
        .map(|person| {
            let copy = block(&format!("{text} pour {}", person.account));
            (person.account.to_string(), copy.into())
        })
        .collect();
    json!({ "call": call, "copies": copies })
}

async fn say(from: &Device, id: &ConversationId, to: &Device, text: &str) -> Result<Value, String> {
    let body = signal(&MessageId::random(), [from, to], text);
    from.post(&format!("/v1/conversations/{id}/signals"), body).await
}

/// Ce que cet appareil entend, et jusqu'où.
async fn hear(device: &Device, after: u64) -> (Vec<String>, u64) {
    let heard = device.get(&format!("/v1/signals?after={after}")).await.unwrap();
    let signals = heard["signals"].as_array().unwrap().iter();
    let texts = signals.map(|signal| device.unsealed(&signal["copy"])).collect();
    (texts, heard["last"].as_u64().unwrap())
}

#[tokio::test]
async fn a_signal_reaches_every_other_device() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let (tablet, phone) = (lea.second(&server).await, zoe.second(&server).await);
    let call = MessageId::random();
    let path = format!("/v1/conversations/{id}/signals");
    lea.post(&path, signal(&call, [&lea, &zoe], "sonne")).await.unwrap();

    for device in [&tablet, &zoe, &phone] {
        assert_eq!(hear(device, 0).await.0, ["sonne"]);
    }
    assert_eq!(hear(&lea, 0).await.0, [""; 0]);

    let heard = zoe.get("/v1/signals?after=0").await.unwrap()["signals"][0].clone();
    assert_eq!(heard["from"], lea.account.to_string());
    assert_eq!(heard["device_id"], lea.id);
    assert_eq!(heard["conversation"], id.to_string());
    assert_eq!(heard["call"], call.to_string());

    // Déjà entendu : seulement la suite.
    let last = hear(&zoe, 0).await.1;
    assert_eq!(hear(&zoe, last).await, (vec![], last));
    say(&lea, &id, &zoe, "raccroche").await.unwrap();
    assert_eq!(hear(&zoe, last).await.0, ["raccroche"]);
}

#[tokio::test]
async fn a_waiting_device_hears_it_at_once() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let version = zoe.get("/v1/changes?since=0").await.unwrap()["version"].clone();
    let path = format!("/v1/wait?since={version}&heard=0");
    let waiting = async { (zoe.get(&path).await.unwrap(), Instant::now()) };
    let calling = async {
        sleep(Duration::from_millis(100)).await;
        say(&lea, &id, &zoe, "sonne").await.unwrap();
        Instant::now()
    };
    let ((latest, answered), rung) = tokio::join!(waiting, calling);
    assert!(answered < rung + Duration::from_millis(200));
    assert_eq!(latest["version"], version);
    let last = hear(&zoe, 0).await.1;
    assert_eq!(latest["signal"], last);

    // Arrivé avant l'attente, il compte aussi ; une fois entendu, il ne réveille plus.
    assert_eq!(zoe.get(&path).await.unwrap()["signal"], last);
    let path = format!("/v1/wait?since={version}&heard={last}");
    let again = zoe.get(&path);
    assert!(tokio::time::timeout(Duration::from_millis(300), again).await.is_err());
}

#[tokio::test]
async fn a_device_that_opens_late_still_hears_it() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    say(&lea, &id, &zoe, "sonne").await.unwrap();
    server.clock.advance(59);
    let phone = zoe.second(&server).await;
    assert_eq!(hear(&phone, 0).await.0, ["sonne"]);
    server.clock.advance(1);
    assert_eq!(hear(&phone, 0).await.0, [""; 0]);
}

#[tokio::test]
async fn only_friends_can_signal() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let max = Device::new_account(&server).await;
    assert_eq!(say(&max, &id, &zoe, "sonne").await, refused("not_found"));
    let path = format!("/v1/conversations/{id}");
    zoe.ask(messagerie_core::Method::Delete, &path, Value::Null).await.unwrap();
    assert_eq!(say(&lea, &id, &zoe, "sonne").await, refused("not_friends"));
    assert_eq!(say(&zoe, &id, &lea, "sonne").await, refused("not_found"));
    assert_eq!(hear(&zoe, 0).await.0, [""; 0]);
}

#[tokio::test]
async fn signals_are_bounded() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let max = Device::new_account(&server).await;
    let path = format!("/v1/conversations/{id}/signals");
    let call = MessageId::random();
    let sized = |length| {
        let copy = block(&"a".repeat(length));
        json!({ "call": call, "copies": {
            lea.account.to_string(): copy, zoe.account.to_string(): copy,
        } })
    };
    assert_eq!(lea.post(&path, sized(LARGEST_SIGNAL + 1)).await, refused("invalid_request"));
    assert_eq!(lea.post(&path, sized(LARGEST_SIGNAL)).await, Ok(Value::Null));
    for people in [[&lea, &max], [&lea, &lea]] {
        let strange = lea.post(&path, signal(&call, people, "sonne")).await;
        assert_eq!(strange, refused("invalid_request"));
    }

    // 60 d'un coup, puis un toutes les deux secondes : 4 ont déjà servi.
    for _ in 0..56 {
        say(&lea, &id, &zoe, "a").await.unwrap();
    }
    assert_eq!(say(&lea, &id, &zoe, "trop").await, refused("rate_limited"));
    server.clock.advance(2);
    say(&lea, &id, &zoe, "a").await.unwrap();
    // Chacun a son compte.
    for _ in 0..60 {
        say(&zoe, &id, &lea, "z").await.unwrap();
    }

    // Les 100 plus récents, pour les deux comptes.
    let tablet = lea.second(&server).await;
    let heard = hear(&tablet, 0).await.0;
    assert_eq!(heard.len(), 100);
    assert_eq!(heard.iter().filter(|text| *text == "z").count(), 60);
}

#[tokio::test]
async fn nothing_is_written() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let tables = || {
        let db = server.database();
        let mut names = db
            .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
            .unwrap();
        let names: Vec<String> =
            names.query_map([], |row| row.get(0)).unwrap().map(Result::unwrap).collect();
        let count = |name: &String| -> i64 {
            db.query_row(&format!("SELECT count(*) FROM \"{name}\""), [], |row| row.get(0)).unwrap()
        };
        names.iter().map(|name| (name.clone(), count(name))).collect::<Vec<_>>()
    };
    let before = tables();
    say(&lea, &id, &zoe, "introuvable").await.unwrap();
    assert_eq!(tables(), before);
    for file in std::fs::read_dir(server.data_dir.path()).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        assert!(!bytes.windows(11).any(|part| part == b"introuvable"));
    }
}

#[tokio::test]
async fn numbers_do_not_come_back_after_a_restart() {
    let mut server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    for _ in 0..3 {
        say(&lea, &id, &zoe, "avant").await.unwrap();
    }
    let last = hear(&zoe, 0).await.1;
    server.clock.advance(1);
    server.restart();
    let (lea, zoe) = (lea.moved_to(&server), zoe.moved_to(&server));
    assert_eq!(hear(&zoe, last).await, (vec![], last));
    say(&lea, &id, &zoe, "après").await.unwrap();
    assert_eq!(hear(&zoe, last).await.0, ["après"]);
}

#[tokio::test]
async fn relay_access_lasts_a_day_and_names_nobody() {
    let urls = ["turn:relais.example:3478", "turns:relais.example:5349?transport=tcp"];
    let server = TestServer::with_relay(&urls, "secret");
    let lea = Device::new_account(&server).await;
    let first = lea.get("/v1/relay").await.unwrap();
    assert_eq!(first["urls"], json!(urls));
    let username = first["username"].as_str().unwrap();
    let (until, name) = username.split_once(':').unwrap();
    assert_eq!(until, (1_800_000_000 + 24 * 3_600).to_string());
    assert_eq!(name.len(), 32);
    assert!(!first.to_string().contains("\"secret\""));
    let second = lea.get("/v1/relay").await.unwrap();
    assert_ne!(first["username"], second["username"]);
    assert_ne!(first["credential"], second["credential"]);
}

#[tokio::test]
async fn without_a_relay_the_list_is_empty() {
    let server = TestServer::start();
    let lea = Device::new_account(&server).await;
    assert_eq!(lea.get("/v1/relay").await.unwrap()["urls"], json!([]));
}
