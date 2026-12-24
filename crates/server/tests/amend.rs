//! Ce qui change un message déjà là : réactions, modifications et suppressions.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use messagerie_core::Method;
use messagerie_proto::{ConversationId, MessageId};
use serde_json::{Value, json};
use support::{
    TestServer,
    device::{Device, befriend, block, friends, message, refused, seqs},
};

/// Envoie un message, et rend son identifiant.
async fn say(from: &Device, id: &ConversationId, to: &Device, text: &str) -> MessageId {
    let message_id = MessageId::random();
    let body = message(&message_id, 1, [from, to], text);
    from.post(&format!("/v1/conversations/{id}/messages"), body).await.unwrap();
    message_id
}

async fn erase(device: &Device, id: &ConversationId, message: &MessageId) -> Result<Value, String> {
    let path = format!("/v1/conversations/{id}/messages/{message}");
    device.ask(Method::Delete, &path, Value::Null).await
}

fn plain(texts: &[&str]) -> Vec<(String, Vec<String>)> {
    texts.iter().map(|text| ((*text).to_owned(), Vec::new())).collect()
}

/// Tout ce que la base contient, table par table.
fn everything(server: &TestServer) -> Vec<Vec<u8>> {
    let db = server.database();
    let mut tables = db.prepare("SELECT name FROM sqlite_schema WHERE type = 'table'").unwrap();
    let tables = tables.query_map([], |row| row.get::<_, String>(0)).unwrap();
    let mut found = Vec::new();
    for table in tables {
        let mut rows = db.prepare(&format!("SELECT * FROM {}", table.unwrap())).unwrap();
        let columns = rows.column_count();
        let mut rows = rows.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            for column in 0..columns {
                if let Ok(bytes) = row.get_ref(column).unwrap().as_bytes() {
                    found.push(bytes.to_vec());
                }
            }
        }
    }
    found
}

fn contains(server: &TestServer, text: &str) -> bool {
    let text = text.as_bytes();
    everything(server).iter().any(|value| value.windows(text.len()).any(|part| part == text))
}

#[tokio::test]
async fn an_edit_replaces_both_copies() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let first = say(&lea, &id, &zoe, "un").await;
    say(&zoe, &id, &lea, "deux").await;
    assert_eq!(lea.about(&id, "edit", &first, &zoe, "un, corrigé").await, Ok(4));

    for device in [&lea, &zoe] {
        assert_eq!(device.history(&id).await, plain(&["deux", "un, corrigé"]));
    }
    let read = zoe.entries(&id, 0).await.unwrap();
    assert_eq!(seqs(&read), [1, 2, 3, 4]);
    let [_, edited, _, edit] = &read["entries"].as_array().unwrap()[..] else {
        panic!("quatre entrées");
    };
    assert_eq!((&edited["mls"], &edited["about"]), (&Value::Null, &Value::Null));
    assert_eq!(zoe.unsealed(&edited["copy"]), "un, corrigé");
    assert_eq!((&edit["mls"], &edit["about"]), (&json!(block("un, corrigé")), &json!(first)));
    assert!(edit["copy"].is_null());

    lea.about(&id, "edit", &first, &zoe, "un, encore").await.unwrap();
    let read = zoe.entries(&id, 3).await.unwrap();
    assert!(read["entries"][0]["mls"].is_null(), "l'ancienne modification est effacée aussi");
    assert_eq!(zoe.history(&id).await, plain(&["deux", "un, encore"]));
}

#[tokio::test]
async fn a_deletion_leaves_nothing_readable() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let secret = say(&lea, &id, &zoe, "secret-initial").await;
    lea.about(&id, "edit", &secret, &zoe, "secret-corrige").await.unwrap();
    zoe.about(&id, "reaction", &secret, &lea, "secret-emoji").await.unwrap();
    assert!(contains(&server, "secret-corrige") && contains(&server, "secret-emoji"));

    lea.about(&id, "deletion", &secret, &zoe, "efface").await.unwrap();
    assert!(!contains(&server, "secret-"));
    for device in [&lea, &zoe] {
        assert_eq!(device.history(&id).await, plain(&["efface"]));
        assert_eq!(device.listed(&id).await["last"]["reactions"], json!([]));
    }
}

#[tokio::test]
async fn only_the_author_can_edit_or_delete() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let first = say(&lea, &id, &zoe, "un").await;
    for kind in ["edit", "deletion"] {
        let answer = zoe.about(&id, kind, &first, &lea, "autre chose").await;
        assert_eq!(answer, refused("invalid_request"), "{kind}");
    }
    assert_eq!(lea.history(&id).await, plain(&["un"]));
    assert_eq!(seqs(&lea.entries(&id, 0).await.unwrap()), [1, 2], "rien n'est écrit");
}

#[tokio::test]
async fn one_reaction_per_person() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let first = say(&lea, &id, &zoe, "un").await;
    let second = say(&lea, &id, &zoe, "deux").await;
    for (device, friend, emoji) in [(&zoe, &lea, "pouce"), (&zoe, &lea, "rire"), (&lea, &zoe, "z")]
    {
        device.about(&id, "reaction", &first, friend, emoji).await.unwrap();
    }
    zoe.about(&id, "reaction", &second, &lea, "coeur").await.unwrap();
    let texts = |texts: &[&str]| texts.iter().map(|text| (*text).to_owned()).collect::<Vec<_>>();
    for device in [&lea, &zoe] {
        let expected =
            [("deux".to_owned(), texts(&["coeur"])), ("un".to_owned(), texts(&["rire", "z"]))];
        assert_eq!(device.history(&id).await, expected);
    }
    let path = format!("/v1/conversations/{id}/messages");
    let history = lea.get(&path).await.unwrap();
    assert_eq!(history["entries"][0]["reactions"][0]["from"], json!(zoe.account));
}

#[tokio::test]
async fn reacting_is_not_an_unread_message() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let first = say(&lea, &id, &zoe, "un").await;
    let second = say(&zoe, &id, &lea, "deux").await;
    zoe.about(&id, "reaction", &first, &lea, "pouce").await.unwrap();
    zoe.about(&id, "edit", &second, &lea, "deux !").await.unwrap();
    let listed = lea.listed(&id).await;
    assert_eq!((&listed["unread"], &listed["last_seq"]), (&json!(1), &json!(5)));
    assert_eq!(lea.unsealed(&listed["last"]["copy"]), "deux !");

    zoe.about(&id, "deletion", &second, &lea, "efface").await.unwrap();
    assert_eq!(lea.listed(&id).await["unread"], json!(0), "il n'y a plus rien à lire");
}

#[tokio::test]
async fn nothing_applies_to_a_deleted_message() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let first = say(&lea, &id, &zoe, "un").await;
    let reaction = MessageId::random();
    let mut body = message(&reaction, 1, [&zoe, &lea], "pouce");
    body["about"] = json!({ "message": first, "kind": "reaction" });
    zoe.post(&format!("/v1/conversations/{id}/messages"), body).await.unwrap();
    // Une réaction n'est pas un message.
    let answer = zoe.about(&id, "edit", &reaction, &lea, "coeur").await;
    assert_eq!(answer, refused("message_gone"));

    lea.about(&id, "deletion", &first, &zoe, "efface").await.unwrap();
    for kind in ["edit", "deletion", "reaction"] {
        let answer = lea.about(&id, kind, &first, &zoe, "trop tard").await;
        assert_eq!(answer, refused("message_gone"), "{kind}");
        let answer = lea.about(&id, kind, &MessageId::random(), &zoe, "inconnu").await;
        assert_eq!(answer, refused("message_gone"), "{kind}, message inconnu");
    }
    assert_eq!(zoe.history(&id).await, plain(&["efface"]));
}

#[tokio::test]
async fn erasing_for_oneself_spares_the_friend() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let first = say(&lea, &id, &zoe, "un").await;
    say(&lea, &id, &zoe, "deux").await;
    let news = async |device: &Device, since: &Value| {
        device.get(&format!("/v1/changes?since={since}")).await.unwrap()
    };
    let lea_knows = news(&lea, &json!(0)).await["version"].clone();
    let before = zoe.listed(&id).await["revision"].as_u64().unwrap();

    erase(&zoe, &id, &first).await.unwrap();
    assert_eq!(zoe.history(&id).await, plain(&["deux"]));
    assert_eq!(lea.history(&id).await, plain(&["deux", "un"]));
    assert_eq!(zoe.listed(&id).await["revision"], json!(before + 1));
    assert_eq!(news(&lea, &lea_knows).await["conversations"], json!([]), "elle n'en sait rien");
    let read = zoe.entries(&id, 0).await.unwrap();
    assert!(read["entries"][1]["copy"].is_null());

    assert_eq!(erase(&zoe, &id, &first).await, refused("not_found"));
    assert_eq!(erase(&zoe, &id, &MessageId::random()).await, refused("not_found"));
    let answer = zoe.about(&id, "reaction", &first, &lea, "pouce").await;
    assert_eq!(answer, refused("message_gone"));
    let max = Device::new_account(&server).await;
    befriend(&max, &lea).await;
    assert_eq!(erase(&max, &id, &first).await, refused("not_found"));
    assert_eq!(lea.history(&id).await, plain(&["deux", "un"]));
}

#[tokio::test]
async fn an_edit_does_not_bring_back_an_erased_message() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let first = say(&lea, &id, &zoe, "un").await;
    erase(&zoe, &id, &first).await.unwrap();
    lea.about(&id, "edit", &first, &zoe, "un, corrigé").await.unwrap();
    lea.about(&id, "reaction", &first, &zoe, "pouce").await.unwrap();
    assert_eq!(zoe.history(&id).await, []);
    assert_eq!(lea.history(&id).await, [("un, corrigé".to_owned(), vec!["pouce".to_owned()])]);
    lea.about(&id, "deletion", &first, &zoe, "efface").await.unwrap();
    assert_eq!(zoe.history(&id).await, []);
}

#[tokio::test]
async fn quoted_messages_are_found_by_id() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let first = say(&lea, &id, &zoe, "un").await;
    let second = say(&lea, &id, &zoe, "deux").await;
    let third = say(&zoe, &id, &lea, "trois").await;
    lea.about(&id, "reaction", &third, &zoe, "pouce").await.unwrap();
    erase(&zoe, &id, &second).await.unwrap();

    let find = async |device: &Device, ids: &[MessageId]| {
        let ids: Vec<_> = ids.iter().map(MessageId::to_string).collect();
        device.get(&format!("/v1/conversations/{id}/messages?ids={}", ids.join(","))).await
    };
    let unknown = MessageId::random();
    let found = find(&zoe, &[first, unknown, third, second]).await.unwrap();
    assert_eq!((seqs(&found), &found["more"]), (vec![4, 2], &json!(false)));
    assert_eq!(zoe.unsealed(&found["entries"][0]["reactions"][0]["copy"]), "pouce");
    assert_eq!(seqs(&find(&lea, &[first, second]).await.unwrap()), [3, 2]);

    assert_eq!(seqs(&find(&zoe, &[first; 50]).await.unwrap()), [2]);
    assert_eq!(find(&zoe, &[first; 51]).await, refused("invalid_request"));
    let garbage = format!("/v1/conversations/{id}/messages?ids=oui");
    assert_eq!(zoe.get(&garbage).await, refused("invalid_request"));
    let max = Device::new_account(&server).await;
    assert_eq!(find(&max, &[first]).await, refused("not_found"));
}

#[tokio::test]
async fn sending_a_change_twice_applies_it_once() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let first = say(&lea, &id, &zoe, "un").await;
    let path = format!("/v1/conversations/{id}/messages");
    let mut body = message(&MessageId::random(), 1, [&lea, &zoe], "deux");
    body["about"] = json!({ "message": first, "kind": "edit" });
    let answer = lea.post(&path, body.clone()).await.unwrap();
    lea.about(&id, "edit", &first, &zoe, "trois").await.unwrap();
    assert_eq!(lea.post(&path, body.clone()).await, Ok(answer.clone()));
    assert_eq!(zoe.history(&id).await, plain(&["trois"]), "la réponse s'était perdue");

    lea.about(&id, "deletion", &first, &zoe, "efface").await.unwrap();
    assert_eq!(lea.post(&path, body).await, Ok(answer));
    assert_eq!(zoe.history(&id).await, plain(&["efface"]));
}
