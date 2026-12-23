//! Le journal des discussions. Le serveur ne regarde pas ce que contiennent les
//! blocs : ici, ce sont des octets quelconques.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_core::{Method, Request, Transport, login, register};
use messagerie_proto::{AccountId, ConversationId, Fixed, MessageId};
use serde_json::{Value, json};
use support::{InProcess, Recording, TestServer};

const PASSWORD: &str = "trois chats dorment";
const DAY: i64 = 24 * 3_600;

/// Un appareil connecté, qui parle au serveur sans passer par le noyau.
struct Device {
    connection: InProcess,
    account: AccountId,
    id: String,
    token: String,
}

impl Device {
    async fn new_account(server: &TestServer) -> Self {
        let recording = Recording::new(server.visitor("203.0.113.1"));
        let state = register(&recording, "Léa", PASSWORD, "Chrome").await.unwrap();
        Self::seen_by(server, &recording, state.account_id)
    }

    /// Un autre appareil du même compte.
    async fn second(&self, server: &TestServer) -> Self {
        let recording = Recording::new(server.visitor("203.0.113.1"));
        login(&recording, &self.account.to_string(), PASSWORD, "Safari").await.unwrap();
        Self::seen_by(server, &recording, self.account)
    }

    fn seen_by(server: &TestServer, recording: &Recording, account: AccountId) -> Self {
        let (request, response) = recording.exchanges().pop().unwrap();
        let text = |body: &[u8], pointer| {
            let body: Value = serde_json::from_slice(body).unwrap();
            body.pointer(pointer).unwrap().as_str().unwrap().to_owned()
        };
        let connection = server.visitor("203.0.113.1");
        let id = text(&request.body, "/device/certificate/device_id");
        Self { connection, account, id, token: text(&response.body, "/token") }
    }

    /// La réponse, ou le code de l'erreur.
    async fn ask(&self, method: Method, path: &str, body: Value) -> Result<Value, String> {
        let (path, body) = (path.to_owned(), body.to_string().into_bytes());
        let request = Request { method, path, token: Some(self.token.clone()), body };
        let response = self.connection.send(request).await.unwrap();
        match response.status {
            204 => Ok(Value::Null),
            200 => Ok(serde_json::from_slice(&response.body).unwrap()),
            _ => Err(support::code(&response.body)),
        }
    }

    async fn get(&self, path: &str) -> Result<Value, String> {
        self.ask(Method::Get, path, Value::Null).await
    }

    async fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        self.ask(Method::Post, path, body).await
    }

    async fn listed(&self, id: &ConversationId) -> Value {
        let changes = self.get("/v1/changes?since=0").await.unwrap();
        let listed = changes["conversations"].as_array().unwrap().iter();
        listed.clone().find(|listed| listed["id"] == id.to_string()).unwrap().clone()
    }

    /// Dépose un changement de clés après l'entrée `after`.
    async fn change(
        &self,
        id: &ConversationId,
        kind: &str,
        after: u64,
        members: &[&Device],
    ) -> Result<u64, String> {
        let members: Vec<_> = members.iter().map(|device| &device.id).collect();
        let mut body = json!({
            "kind": kind, "after": after, "group_info": block("groupe"), "members": members,
        });
        if kind == "change" {
            body["mls"] = block("changement").into();
        }
        let sent = self.post(&format!("/v1/conversations/{id}/changes"), body).await?;
        Ok(sent["seq"].as_u64().unwrap())
    }

    /// Envoie un message, avec une copie par compte.
    async fn message(
        &self,
        id: &ConversationId,
        last_change: u64,
        friend: &Device,
        text: &str,
    ) -> Result<u64, String> {
        let body = message(&MessageId::random(), last_change, [self, friend], text);
        let sent = self.post(&format!("/v1/conversations/{id}/messages"), body).await?;
        Ok(sent["seq"].as_u64().unwrap())
    }

    async fn entries(&self, id: &ConversationId, after: u64) -> Result<Value, String> {
        self.get(&format!("/v1/conversations/{id}/entries?after={after}")).await
    }
}

fn block(text: &str) -> String {
    URL_SAFE_NO_PAD.encode(text)
}

fn message(id: &MessageId, last_change: u64, people: [&Device; 2], text: &str) -> Value {
    let copies: serde_json::Map<_, _> = people
        .iter()
        .map(|person| {
            let copy = block(&format!("{text} pour {}", person.account));
            (person.account.to_string(), copy.into())
        })
        .collect();
    json!({ "message_id": id, "last_change": last_change, "mls": block(text), "copies": copies })
}

/// Deux amis, chacun avec un appareil, dans une discussion déjà commencée : le
/// dernier changement de clés est le numéro 1.
async fn friends(server: &TestServer) -> (Device, Device, ConversationId) {
    let (lea, zoe) = (Device::new_account(server).await, Device::new_account(server).await);
    let id = befriend(&lea, &zoe).await;
    assert_eq!(lea.change(&id, "start", 0, &[&lea, &zoe]).await, Ok(1));
    (lea, zoe, id)
}

async fn befriend(inviter: &Device, invited: &Device) -> ConversationId {
    let id = URL_SAFE_NO_PAD.encode(Fixed::<16>::random().0);
    let link = json!({ "id": id, "card": block("carte"), "sealed_secret": block("secret") });
    inviter.post("/v1/invitations", link).await.unwrap();
    let answer = json!({ "card": block("carte"), "contact": block("fiche") });
    invited.post(&format!("/v1/invitations/{id}/accept"), answer).await.unwrap();
    ConversationId::between(&inviter.account, &invited.account)
}

fn seqs(answer: &Value) -> Vec<u64> {
    let entries = answer["entries"].as_array().unwrap().iter();
    entries.map(|entry| entry["seq"].as_u64().unwrap()).collect()
}

fn refused<T>(code: &str) -> Result<T, String> {
    Err(code.to_owned())
}

#[tokio::test]
async fn entries_are_numbered_in_order() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    assert_eq!(lea.message(&id, 1, &zoe, "un").await, Ok(2));
    assert_eq!(zoe.message(&id, 1, &lea, "deux").await, Ok(3));
    assert_eq!(zoe.change(&id, "change", 3, &[&lea, &zoe]).await, Ok(4));

    let read = zoe.entries(&id, 0).await.unwrap();
    assert_eq!(seqs(&read), [1, 2, 3, 4]);
    assert_eq!((&read["more"], &read["last_seq"]), (&json!(false), &json!(4)));
    assert_eq!((&read["last_change"], &read["gone"]), (&json!(4), &json!([])));
    let [start, first, second, change] = &read["entries"].as_array().unwrap()[..] else {
        panic!("quatre entrées");
    };
    assert_eq!((&start["kind"], &start["mls"]), (&json!("start"), &Value::Null));
    assert_eq!((&change["kind"], &change["mls"]), (&json!("change"), &json!(block("changement"))));
    assert_eq!(first["from"], json!(lea.account));
    assert_eq!((&first["device_id"], &first["mls"]), (&json!(lea.id), &json!(block("un"))));
    assert_eq!(first["at"], json!(1_800_000_000));
    assert_eq!(first["copy"], json!(block(&format!("un pour {}", zoe.account))));
    assert_eq!(second["copy"], json!(block(&format!("deux pour {}", zoe.account))));
    assert_eq!(seqs(&lea.entries(&id, 2).await.unwrap()), [3, 4]);

    let group = zoe.get(&format!("/v1/conversations/{id}/group")).await.unwrap();
    assert_eq!(group, json!({ "last_seq": 4, "group_info": block("groupe") }));
}

#[tokio::test]
async fn long_conversations_come_in_pages() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    for n in 0..210 {
        if n % 90 == 0 {
            server.clock.advance(100);
        }
        lea.message(&id, 1, &zoe, "oui").await.unwrap();
    }
    let first = zoe.entries(&id, 0).await.unwrap();
    assert_eq!((seqs(&first), &first["more"]), ((1..=200).collect(), &json!(true)));
    let second = zoe.entries(&id, 200).await.unwrap();
    assert_eq!((seqs(&second), &second["more"]), ((201..=211).collect(), &json!(false)));

    let page = async |before: &str| {
        zoe.get(&format!("/v1/conversations/{id}/messages{before}")).await.unwrap()
    };
    let latest = page("").await;
    assert_eq!((seqs(&latest), &latest["more"]), ((162..=211).rev().collect(), &json!(true)));
    assert!(latest["entries"][0]["mls"].is_null() && latest["entries"][0]["copy"].is_string());
    let oldest = page("?before=52").await;
    assert_eq!((seqs(&oldest), &oldest["more"]), ((2..=51).rev().collect(), &json!(false)));
}

#[tokio::test]
async fn a_change_needs_everything_read() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    lea.message(&id, 1, &zoe, "un").await.unwrap();
    for kind in ["start", "change"] {
        assert_eq!(zoe.change(&id, kind, 1, &[&lea, &zoe]).await, refused("outdated"));
        assert_eq!(zoe.change(&id, kind, 3, &[&lea, &zoe]).await, refused("outdated"));
    }
    assert_eq!(zoe.change(&id, "message", 2, &[&lea, &zoe]).await, refused("invalid_request"));
    assert_eq!(seqs(&lea.entries(&id, 0).await.unwrap()), [1, 2], "rien n'est écrit");
    assert_eq!(zoe.change(&id, "change", 2, &[&lea, &zoe]).await, Ok(3));
}

#[tokio::test]
async fn a_message_needs_the_current_keys() {
    let server = TestServer::start();
    let (lea, zoe) = (Device::new_account(&server).await, Device::new_account(&server).await);
    let id = befriend(&lea, &zoe).await;
    assert_eq!(lea.message(&id, 0, &zoe, "trop tôt").await, refused("outdated"));
    lea.change(&id, "start", 0, &[&lea, &zoe]).await.unwrap();
    zoe.change(&id, "change", 1, &[&lea, &zoe]).await.unwrap();
    assert_eq!(lea.message(&id, 1, &zoe, "anciennes clés").await, refused("outdated"));
    assert_eq!(lea.message(&id, 2, &zoe, "oui").await, Ok(3));
}

#[tokio::test]
async fn a_disconnected_device_must_be_excluded_first() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let phone = lea.second(&server).await;
    lea.change(&id, "change", 1, &[&lea, &phone, &zoe]).await.unwrap();
    lea.ask(Method::Delete, &format!("/v1/devices/{}", phone.id), Value::Null).await.unwrap();

    assert_eq!(zoe.message(&id, 2, &lea, "oui").await, refused("outdated"));
    assert_eq!(zoe.entries(&id, 0).await.unwrap()["gone"], json!([phone.id]));
    zoe.change(&id, "change", 2, &[&lea, &zoe]).await.unwrap();
    assert_eq!(zoe.entries(&id, 0).await.unwrap()["gone"], json!([]));
    assert_eq!(zoe.message(&id, 3, &lea, "oui").await, Ok(4));
}

#[tokio::test]
async fn sending_twice_keeps_one_message() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let path = format!("/v1/conversations/{id}/messages");
    let body = message(&MessageId::random(), 1, [&lea, &zoe], "un");
    let first = lea.post(&path, body.clone()).await.unwrap();
    assert_eq!(first, json!({ "seq": 2, "at": 1_800_000_000 }));

    server.clock.advance(60);
    assert_eq!(lea.post(&path, body.clone()).await, Ok(first.clone()));
    zoe.change(&id, "change", 2, &[&lea, &zoe]).await.unwrap();
    assert_eq!(lea.post(&path, body.clone()).await, Ok(first.clone()));
    zoe.ask(Method::Delete, &format!("/v1/conversations/{id}"), Value::Null).await.unwrap();
    assert_eq!(lea.post(&path, body).await, Ok(first), "retirée entre-temps");
    assert_eq!(seqs(&lea.entries(&id, 0).await.unwrap()), [1, 2, 3]);
}

#[tokio::test]
async fn every_participant_gets_a_copy() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let path = format!("/v1/conversations/{id}/messages");
    let stranger = "2345-678A";
    for edit in [
        |copies: &mut Value, friend: &str, _: &str| {
            copies.as_object_mut().unwrap().remove(friend);
        },
        |copies: &mut Value, _: &str, stranger: &str| copies[stranger] = "AAAA".into(),
        |copies: &mut Value, friend: &str, stranger: &str| {
            let copy = copies.as_object_mut().unwrap().remove(friend).unwrap();
            copies[stranger] = copy;
        },
    ] {
        let mut body = message(&MessageId::random(), 1, [&lea, &zoe], "un");
        edit(&mut body["copies"], &zoe.account.to_string(), stranger);
        assert_eq!(lea.post(&path, body).await, refused("invalid_request"));
    }
    assert_eq!(seqs(&zoe.entries(&id, 0).await.unwrap()), [1]);
}

#[tokio::test]
async fn strangers_see_nothing() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let max = Device::new_account(&server).await;
    befriend(&lea, &max).await;
    // Quelqu'un qui a quitté la discussion n'y voit plus rien non plus.
    let gone = Device::new_account(&server).await;
    let left = befriend(&lea, &gone).await;
    gone.ask(Method::Delete, &format!("/v1/conversations/{left}"), Value::Null).await.unwrap();

    for (device, id) in [(&max, id), (&gone, left)] {
        let path = format!("/v1/conversations/{id}");
        let nothing = refused("not_found");
        assert_eq!(device.get(&format!("{path}/group")).await, nothing);
        assert_eq!(device.get(&format!("{path}/entries?after=0")).await, nothing);
        assert_eq!(device.get(&format!("{path}/messages")).await, nothing);
        assert_eq!(device.post(&format!("{path}/read"), json!({ "seq": 1 })).await, nothing);
        assert_eq!(device.change(&id, "start", 0, &[device]).await, refused("not_found"));
        assert_eq!(device.message(&id, 1, &zoe, "oui").await, refused("not_found"));
    }
}

#[tokio::test]
async fn no_writing_without_friendship() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    zoe.message(&id, 1, &lea, "un").await.unwrap();
    zoe.ask(Method::Delete, &format!("/v1/conversations/{id}"), Value::Null).await.unwrap();

    assert_eq!(lea.message(&id, 1, &zoe, "deux").await, refused("not_friends"));
    assert_eq!(lea.change(&id, "change", 2, &[&lea]).await, refused("not_friends"));
    let read = lea.entries(&id, 0).await.unwrap();
    assert_eq!(read["entries"][1]["copy"], json!(block(&format!("un pour {}", lea.account))));
    let history = lea.get(&format!("/v1/conversations/{id}/messages")).await.unwrap();
    assert_eq!(seqs(&history), [2]);
}

#[tokio::test]
async fn unread_messages_are_counted() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    for text in ["un", "deux", "trois"] {
        lea.message(&id, 1, &zoe, text).await.unwrap();
    }
    zoe.message(&id, 1, &lea, "moi").await.unwrap();
    let listed = zoe.listed(&id).await;
    assert_eq!((&listed["unread"], &listed["last_seq"]), (&json!(3), &json!(5)));
    assert_eq!(listed["last"]["copy"], json!(block(&format!("moi pour {}", zoe.account))));
    assert_eq!(lea.listed(&id).await["unread"], json!(1));

    let read = format!("/v1/conversations/{id}/read");
    for (seq, unread) in [(3, 1), (2, 1), (1_000, 0)] {
        zoe.post(&read, json!({ "seq": seq })).await.unwrap();
        assert_eq!(zoe.listed(&id).await["unread"], json!(unread), "lu jusqu'à {seq}");
    }
    lea.message(&id, 1, &zoe, "quatre").await.unwrap();
    assert_eq!(zoe.listed(&id).await["unread"], json!(1));
}

#[tokio::test]
async fn each_entry_is_announced() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let mut since = 0;
    for step in ["message", "changement", "lecture"] {
        since = zoe.get(&format!("/v1/changes?since={since}")).await.unwrap()["version"]
            .as_u64()
            .unwrap();
        let path = format!("/v1/changes?since={since}");
        assert_eq!(zoe.get(&path).await.unwrap()["conversations"], json!([]));
        match step {
            "message" => drop(lea.message(&id, 1, &zoe, "un").await.unwrap()),
            "changement" => drop(lea.change(&id, "change", 2, &[&lea, &zoe]).await.unwrap()),
            _ => {
                let read = format!("/v1/conversations/{id}/read");
                zoe.post(&read, json!({ "seq": 2 })).await.unwrap();
            }
        }
        let news = zoe.get(&path).await.unwrap();
        assert_eq!(news["conversations"].as_array().unwrap().len(), 1, "{step}");
        assert_eq!(news["complete"], json!(false));
    }
}

#[tokio::test]
async fn an_abandoned_conversation_is_erased() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    lea.message(&id, 1, &zoe, "un").await.unwrap();
    let count = |table: &str| -> i64 {
        let sql = format!("SELECT count(*) FROM {table}");
        server.database().query_row(&sql, [], |row| row.get(0)).unwrap()
    };
    let path = format!("/v1/conversations/{id}");
    lea.ask(Method::Delete, &path, Value::Null).await.unwrap();
    assert_eq!((count("entries"), count("copies")), (2, 1));
    zoe.ask(Method::Delete, &path, Value::Null).await.unwrap();
    assert_eq!([count("entries"), count("copies"), count("group_members")], [0, 0, 0]);

    befriend(&lea, &zoe).await;
    let group = zoe.get(&format!("{path}/group")).await.unwrap();
    assert_eq!(group, json!({ "last_seq": 2, "group_info": null }));
    assert_eq!(zoe.message(&id, 1, &lea, "anciennes clés").await, refused("outdated"));
    assert_eq!(zoe.change(&id, "change", 2, &[&lea, &zoe]).await, refused("outdated"));
    assert_eq!(zoe.change(&id, "start", 2, &[&lea, &zoe]).await, Ok(3));
}

#[tokio::test]
async fn old_blocks_are_erased() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    lea.message(&id, 1, &zoe, "ancien").await.unwrap();
    let link = json!({ "id": block("seize caracteres"), "card": "", "sealed_secret": "" });
    lea.post("/v1/invitations", link).await.unwrap();
    server.clock.advance(30 * DAY - 1);
    zoe.message(&id, 1, &lea, "récent").await.unwrap();
    server.cleanup().await;
    let mls = |answer: &Value, index: usize| answer["entries"][index]["mls"].is_string();
    assert!(mls(&zoe.entries(&id, 0).await.unwrap(), 1), "pas encore");

    server.clock.advance(1);
    server.cleanup().await;
    let read = zoe.entries(&id, 0).await.unwrap();
    assert!(!mls(&read, 1) && mls(&read, 2));
    assert!(read["entries"][1]["copy"].is_string(), "l'historique reste");
    let links: i64 = server
        .database()
        .query_row("SELECT count(*) FROM invitations", [], |row| row.get(0))
        .unwrap();
    assert_eq!(links, 0);
}

#[tokio::test]
async fn forgotten_devices_are_disconnected() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let used = "/v1/changes?since=0";
    server.clock.advance(182 * DAY);
    server.cleanup().await;
    zoe.get(used).await.unwrap();
    server.clock.advance(2 * DAY);
    server.cleanup().await;
    assert_eq!(lea.get(used).await, refused("session_revoked"));
    assert_eq!(zoe.entries(&id, 0).await.unwrap()["gone"], json!([lea.id]));
}

#[tokio::test]
async fn the_longest_message_fits() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    // Le texte, complété, et ce que le chiffrement y ajoute.
    let longest = "\u{1f33b}".repeat(4_000) + &" ".repeat(512);
    assert_eq!(lea.message(&id, 1, &zoe, &longest).await, Ok(2));

    let path = format!("/v1/conversations/{id}/messages");
    let mut huge = message(&MessageId::random(), 1, [&lea, &zoe], "");
    huge["mls"] = "A".repeat(129 * 1024).into();
    assert_eq!(lea.post(&path, huge).await, refused("invalid_request"));
}

#[tokio::test]
async fn sending_is_limited() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    server.clock.advance(1);
    for n in 0..100 {
        // Les changements de clés comptent aussi.
        let sent = if n == 50 {
            lea.change(&id, "change", 51, &[&lea, &zoe]).await
        } else {
            lea.message(&id, if n < 50 { 1 } else { 52 }, &zoe, "oui").await
        };
        assert_eq!(sent, Ok(n + 2));
    }
    assert_eq!(lea.message(&id, 52, &zoe, "trop").await, refused("rate_limited"));
    assert!(zoe.message(&id, 52, &lea, "oui").await.is_ok(), "chacun a sa limite");
    server.clock.advance(1);
    assert!(lea.message(&id, 52, &zoe, "oui").await.is_ok());
}
