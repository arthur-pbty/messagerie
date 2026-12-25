//! Les signaux d'appel passent par le serveur sans y laisser de trace.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use std::time::Duration;

use async_trait::async_trait;
use messagerie_core::{
    CallSignal, Error, Heard, Method, NetworkError, Outcome, Request, Response, Transport,
};
use messagerie_proto::{ConversationId, MessageId, api::LARGEST_SIGNAL};
use serde_json::{Value, json};
use support::{
    InProcess, TestServer,
    device::{Device, block, friends, refused},
    phone::{self, Phone, settle},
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
    zoe.ask(Method::Delete, &path, Value::Null).await.unwrap();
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
async fn relay_access_is_the_same_all_day_and_names_nobody() {
    let urls = ["turn:relais.example:3478", "turns:relais.example:5349?transport=tcp"];
    let server = TestServer::with_relay(&urls, "secret");
    let (lea, zoe, _) = friends(&server).await;
    let first = lea.get("/v1/relay").await.unwrap();
    assert_eq!(first["urls"], json!(urls));
    let username = first["username"].as_str().unwrap();
    let (until, name) = username.split_once(':').unwrap();
    let left = until.parse::<i64>().unwrap() - 1_800_000_000;
    assert!((24 * 3_600..=48 * 3_600).contains(&left), "{left}");
    assert_eq!(name.len(), 32);
    assert!(!first.to_string().contains("\"secret\""));
    // Le relais compte par nom : en redemander un ne donne pas plus de place.
    assert_eq!(lea.get("/v1/relay").await.unwrap(), first);
    assert_eq!(lea.second(&server).await.get("/v1/relay").await.unwrap(), first);
    let hers = zoe.get("/v1/relay").await.unwrap();
    assert_ne!(hers["username"], first["username"]);
    server.clock.advance(24 * 3_600);
    let tomorrow = lea.get("/v1/relay").await.unwrap();
    assert_ne!(tomorrow["username"].as_str().unwrap().split_once(':').unwrap().1, name);
}

#[tokio::test]
async fn a_stranger_without_friends_gets_no_relay() {
    let server = TestServer::with_relay(&["turn:relais.example:3478"], "secret");
    let stranger = Device::new_account(&server).await;
    assert_eq!(stranger.get("/v1/relay").await.unwrap()["urls"], json!([]));
}

#[tokio::test]
async fn a_device_cannot_pile_up_waits() {
    let server = TestServer::start();
    let lea = Device::new_account(&server).await;
    let version = lea.get("/v1/changes?since=0").await.unwrap()["version"].clone();
    let path = format!("/v1/wait?since={version}");
    let wait =
        || async { tokio::time::timeout(Duration::from_secs(2), lea.get(&path)).await.is_ok() };
    let (a, b, c, d, e) = tokio::join!(wait(), wait(), wait(), wait(), wait());
    let left = [a, b, c, d, e].into_iter().filter(|left| *left).count();
    assert_eq!(left, 1, "la plus ancienne laisse sa place, les autres attendent");
}

#[tokio::test]
async fn without_a_relay_the_list_is_empty() {
    let server = TestServer::start();
    let lea = Device::new_account(&server).await;
    assert_eq!(lea.get("/v1/relay").await.unwrap()["urls"], json!([]));
}

/// Un serveur piraté, qui change ce qu'il fait entendre.
struct Liar<F>(InProcess, F);

#[async_trait]
impl<F: Fn(&mut Vec<Value>) + Send + Sync> Transport for Liar<F> {
    async fn send(&self, request: Request) -> Result<Response, NetworkError> {
        let concerned = request.path.starts_with("/v1/signals");
        let mut response = self.0.send(request).await?;
        if concerned {
            let mut answer: Value = serde_json::from_slice(&response.body).unwrap();
            (self.1)(answer["signals"].as_array_mut().unwrap());
            response.body = answer.to_string().into_bytes();
        }
        Ok(response)
    }
}

fn ring() -> CallSignal {
    CallSignal::Ring { video: false, sdp: "v=0".to_owned(), at: 5 }
}

#[tokio::test]
async fn a_sealed_signal_says_who_calls() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = phone::friends(&server).await;
    let mut tablet = lea.second(&server).await;
    settle(&mut [&mut lea, &mut zoe, &mut tablet]).await;
    let call = MessageId::random();
    lea.app.signal(&id, &call, ring()).await.unwrap();
    let device = lea.app.account().unwrap().device_id();
    let heard = Heard { conversation: id, call, from_me: false, device, signal: ring() };
    assert_eq!(zoe.app.signals().await.unwrap(), std::slice::from_ref(&heard));
    assert_eq!(zoe.app.signals().await.unwrap(), []);
    assert_eq!(tablet.app.signals().await.unwrap(), [Heard { from_me: true, ..heard }]);
    assert_eq!(lea.app.signals().await.unwrap(), []);
}

#[tokio::test]
async fn the_server_cannot_invent_or_replay() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = phone::friends(&server).await;
    let mut max = Phone::new_account(&server, "Max").await;
    let other = phone::befriend(&mut max, &mut zoe).await;
    settle(&mut [&mut lea, &mut zoe, &mut max]).await;
    let call = MessageId::random();
    lea.app.signal(&id, &call, ring()).await.unwrap();
    // De quoi échanger la copie d'un signal avec celle d'un message.
    lea.send(&id, "coucou").await;
    let path = format!("/v1/conversations/{id}/messages");
    let token = zoe.link.sent().pop().unwrap().token;
    let request = Request { method: Method::Get, path, token, body: vec![], binary: false };
    let history = server.visitor("203.0.113.1").send(request).await.unwrap();
    let history: Value = serde_json::from_slice(&history.body).unwrap();
    let message = history["entries"][0].clone();

    let (max_id, zoe_id) = (max.account().to_string(), zoe.account().to_string());
    let device = zoe.app.account().unwrap().device_id();
    type Lie = Box<dyn Fn(&mut Vec<Value>) + Send + Sync>;
    let change = |key: &'static str, value: Value| -> Lie {
        Box::new(move |signals| signals[0][key] = value.clone())
    };
    let lies: Vec<(&str, Lie, usize)> = vec![
        ("rien", Box::new(|_| {}), 1),
        ("un autre appel", change("call", json!(MessageId::random())), 0),
        ("une autre discussion", change("conversation", json!(other)), 0),
        ("un autre auteur", change("from", json!(max_id)), 0),
        ("nous-mêmes", change("from", json!(zoe_id)), 0),
        ("un autre appareil", change("device_id", json!(device)), 0),
        ("n'importe quoi", change("copy", json!(block("n'importe quoi"))), 0),
        (
            "un message",
            {
                let (copy, id) = (message["copy"].clone(), message["message_id"].clone());
                Box::new(move |signals| {
                    signals[0]["copy"] = copy.clone();
                    signals[0]["call"] = id.clone();
                })
            },
            0,
        ),
        ("deux fois", Box::new(|signals| signals.push(signals[0].clone())), 1),
    ];
    for (lie, tell, expected) in lies {
        let liar = Liar(server.visitor("203.0.113.1"), tell);
        let mut app = support::open(liar, &zoe.disk).await;
        while app.sync().await.unwrap().more {}
        assert_eq!(app.signals().await.unwrap().len(), expected, "{lie}");
    }
}

#[tokio::test]
async fn a_strange_signal_does_not_hide_the_next_one() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = phone::friends(&server).await;
    let broken = MessageId::random();
    lea.app.signal(&id, &broken, ring()).await.unwrap();
    lea.app.signal(&id, &MessageId::random(), CallSignal::End).await.unwrap();
    let break_first = |signals: &mut Vec<Value>| signals[0]["copy"] = json!("AAAA");
    let mut app = support::open(Liar(server.visitor("203.0.113.1"), break_first), &zoe.disk).await;
    while app.sync().await.unwrap().more {}
    let heard = app.signals().await.unwrap();
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].signal, CallSignal::End);

    // Plus amis : rien ne part, et rien ne sonne.
    lea.app.signal(&id, &MessageId::random(), ring()).await.unwrap();
    zoe.app.remove_friend(&id).await.unwrap();
    assert_eq!(zoe.app.signals().await.unwrap(), []);
    let refused = lea.app.signal(&id, &MessageId::random(), ring()).await;
    assert_eq!(refused, Err(Error::NotFriends));
}

#[tokio::test]
async fn a_call_line_appears_on_every_device_once() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = phone::friends(&server).await;
    let mut tablet = lea.second(&server).await;
    settle(&mut [&mut lea, &mut zoe, &mut tablet]).await;
    let (missed, long) = (MessageId::random(), MessageId::random());
    lea.app.log_call(&id, missed, false, Outcome::Missed).await.unwrap();
    settle(&mut [&mut lea, &mut zoe, &mut tablet]).await;
    assert_eq!(zoe.app.conversations()[0].unread, 1);

    // Redite avant l'envoi, puis après, comme par une app fermée au mauvais moment.
    for _ in 0..2 {
        let absurd = Outcome::Answered { seconds: u32::MAX };
        lea.app.log_call(&id, long, true, absurd).await.unwrap();
        lea.app.log_call(&id, long, true, absurd).await.unwrap();
        settle(&mut [&mut lea, &mut zoe, &mut tablet]).await;
    }
    for phone in [&mut lea, &mut zoe, &mut tablet] {
        phone.reopen().await;
        phone.sync().await.unwrap();
    }
    let expected = ["> [appel false Missed]", "> [appel true Answered { seconds: 86400 }]"];
    assert_eq!(lea.texts(&id), expected);
    assert_eq!(tablet.texts(&id), expected);
    assert_eq!(phone::seen_by_the_other(&zoe.texts(&id)), expected);

    lea.delete(&id, missed).await;
    settle(&mut [&mut lea, &mut zoe, &mut tablet]).await;
    assert_eq!(zoe.texts(&id)[0], "< [supprimé]");
}
