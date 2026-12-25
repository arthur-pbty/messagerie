//! Le journal des discussions. Le serveur ne regarde pas ce que contiennent les
//! blocs : ici, ce sont des octets quelconques.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use messagerie_core::Method;
use messagerie_proto::MessageId;
use serde_json::{Value, json};
use support::{
    TestServer,
    device::{Device, befriend, block, friends, message, refused, seqs},
};

const DAY: i64 = 24 * 3_600;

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
    assert_eq!(first, json!({ "seq": 2, "at": 1_800_000_000, "lasts": null }));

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
