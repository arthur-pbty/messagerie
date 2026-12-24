//! Les fichiers que le serveur garde, sans savoir ce qu'ils contiennent.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use std::time::{Duration, Instant};

use messagerie_core::Method;
use messagerie_proto::{
    ConversationId, FileId, MessageId,
    api::{CHUNK_BYTES, LARGEST_FILE},
};
use serde_json::{Value, json};
use support::{
    TestServer,
    device::{Device, befriend, friends, message, refused},
};

const CHUNK: usize = CHUNK_BYTES as usize;
const DAY: i64 = 24 * 3_600;

/// Des octets qui diffèrent d'un morceau à l'autre.
fn bytes(length: usize) -> Vec<u8> {
    (0..length).map(|place| (place / 7 + place / CHUNK) as u8).collect()
}

async fn create(from: &Device, id: &ConversationId, size: u64) -> Result<FileId, String> {
    let path = format!("/v1/conversations/{id}/files");
    Ok(from.post(&path, json!({ "size": size })).await?["id"].as_str().unwrap().parse().unwrap())
}

async fn push(from: &Device, file: &FileId, place: usize, bytes: &[u8]) -> Result<(), String> {
    let path = format!("/v1/files/{file}/{place}");
    from.raw(Method::Post, &path, bytes.to_vec()).await.map(drop)
}

async fn pull(device: &Device, file: &FileId, place: usize) -> Result<Vec<u8>, String> {
    device.raw(Method::Get, &format!("/v1/files/{file}/{place}"), Vec::new()).await
}

async fn upload(from: &Device, id: &ConversationId, content: &[u8]) -> FileId {
    let file = create(from, id, content.len() as u64).await.unwrap();
    for (place, chunk) in content.chunks(CHUNK).enumerate() {
        push(from, &file, place, chunk).await.unwrap();
    }
    file
}

/// Envoie un message avec ce fichier.
async fn send(
    from: &Device,
    id: &ConversationId,
    to: &Device,
    file: &FileId,
) -> Result<MessageId, String> {
    let message_id = MessageId::random();
    let mut body = message(&message_id, 1, [from, to], "une photo");
    body["file"] = json!(file);
    from.post(&format!("/v1/conversations/{id}/messages"), body).await?;
    Ok(message_id)
}

async fn erase(device: &Device, id: &ConversationId, message: &MessageId) {
    let path = format!("/v1/conversations/{id}/messages/{message}");
    device.ask(Method::Delete, &path, Value::Null).await.unwrap();
}

async fn used(device: &Device) -> u64 {
    device.get("/v1/account/storage").await.unwrap()["used"].as_u64().unwrap()
}

/// Les fichiers et les morceaux dans la base.
fn kept(server: &TestServer) -> (u64, u64) {
    let sql = "SELECT (SELECT count(*) FROM files), (SELECT count(*) FROM chunks)";
    server.database().query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?))).unwrap()
}

#[tokio::test]
async fn a_file_comes_back_intact() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let content = bytes(2 * CHUNK + CHUNK / 2);
    let file = upload(&lea, &id, &content).await;
    send(&lea, &id, &zoe, &file).await.unwrap();

    for device in [&lea, &zoe, &zoe.second(&server).await] {
        let mut read = Vec::new();
        for place in 0..3 {
            read.extend(pull(device, &file, place).await.unwrap());
        }
        assert!(read == content, "{}", device.account);
        assert_eq!(pull(device, &file, 3).await, refused("file_gone"));
    }
}

#[tokio::test]
async fn chunks_have_exact_sizes() {
    let server = TestServer::start();
    let (lea, _, id) = friends(&server).await;
    for size in [0, LARGEST_FILE + 1, u64::MAX] {
        let created = create(&lea, &id, size).await;
        assert!(created == refused("invalid_request"), "{size}");
    }

    let content = bytes(CHUNK + 100);
    let (first, last) = content.split_at(CHUNK);
    let file = create(&lea, &id, content.len() as u64).await.unwrap();
    let longer = bytes(CHUNK + 1);
    for (place, chunk) in [
        (0, &first[1..]),
        (0, &longer[..]),
        (1, &last[1..]),
        (1, first),
        (2, last),
        (usize::MAX, last),
        (0, &[]),
    ] {
        let pushed = push(&lea, &file, place, chunk).await;
        assert_eq!(pushed, refused("invalid_request"), "{place}, {}", chunk.len());
    }
    assert_eq!(kept(&server), (1, 0));

    push(&lea, &file, 1, last).await.unwrap();
    push(&lea, &file, 0, first).await.unwrap();
    // Notre réponse s'est perdue, et l'app renvoie le même morceau.
    push(&lea, &file, 0, &bytes(2 * CHUNK)[CHUNK..]).await.unwrap();
    assert!(pull(&lea, &file, 0).await.unwrap() == first, "le premier reçu reste");
}

#[tokio::test]
async fn a_message_never_leaves_without_its_file() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let content = bytes(CHUNK + 100);
    let file = create(&lea, &id, content.len() as u64).await.unwrap();
    push(&lea, &file, 0, &content[..CHUNK]).await.unwrap();

    assert_eq!(send(&lea, &id, &zoe, &file).await, refused("file_gone"));
    assert!(lea.history(&id).await.is_empty());
    assert_eq!(lea.listed(&id).await["last_seq"], 1, "rien dans le journal");

    push(&lea, &file, 1, &content[CHUNK..]).await.unwrap();
    send(&lea, &id, &zoe, &file).await.unwrap();
    assert_eq!(zoe.history(&id).await.len(), 1);
}

#[tokio::test]
async fn a_file_belongs_to_one_message_and_one_sender() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let noe = Device::new_account(&server).await;
    let elsewhere = befriend(&lea, &noe).await;
    lea.change(&elsewhere, "start", 0, &[&lea, &noe]).await.unwrap();

    let content = bytes(100);
    let file = upload(&lea, &id, &content).await;
    assert_eq!(push(&zoe, &file, 0, &content).await, refused("file_gone"), "à une autre");
    assert_eq!(send(&zoe, &id, &lea, &file).await, refused("file_gone"), "à une autre");
    assert_eq!(send(&lea, &elsewhere, &noe, &file).await, refused("file_gone"), "ailleurs");
    let unknown = FileId::random();
    assert_eq!(send(&lea, &id, &zoe, &unknown).await, refused("file_gone"));

    // Une réaction ou une modification ne transporte rien.
    let about = send(&lea, &id, &zoe, &upload(&lea, &id, &content).await).await.unwrap();
    let mut body = message(&MessageId::random(), 1, [&lea, &zoe], "modifié");
    body["file"] = json!(file);
    body["about"] = json!({ "message": about, "kind": "edit" });
    let path = format!("/v1/conversations/{id}/messages");
    assert_eq!(lea.post(&path, body).await, refused("invalid_request"));

    let message_id = MessageId::random();
    let mut body = message(&message_id, 1, [&lea, &zoe], "une photo");
    body["file"] = json!(file);
    let sent = lea.post(&path, body.clone()).await.unwrap();
    assert_eq!(lea.post(&path, body).await.unwrap(), sent, "envoyé deux fois, parti une fois");
    assert_eq!(send(&lea, &id, &zoe, &file).await, refused("file_gone"), "déjà parti");
    assert_eq!(push(&lea, &file, 0, &content).await, refused("file_gone"), "déjà parti");
}

#[tokio::test]
async fn strangers_cannot_read_a_file() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let stranger = Device::new_account(&server).await;
    let file = upload(&lea, &id, &bytes(100)).await;
    send(&lea, &id, &zoe, &file).await.unwrap();

    assert_eq!(pull(&stranger, &file, 0).await, refused("file_gone"));
    assert_eq!(create(&stranger, &id, 100).await, refused("not_found"));
    let nobody = Device { token: "inconnu".into(), ..stranger };
    assert_eq!(pull(&nobody, &file, 0).await, refused("session_revoked"));

    zoe.ask(Method::Delete, &format!("/v1/conversations/{id}"), Value::Null).await.unwrap();
    assert_eq!(pull(&zoe, &file, 0).await, refused("file_gone"));
    assert!(pull(&lea, &file, 0).await.is_ok(), "elle garde la discussion");
    assert_eq!(create(&lea, &id, 100).await, refused("not_friends"));
}

#[tokio::test]
async fn deleting_for_all_erases_the_file() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let other = upload(&lea, &id, &bytes(100)).await;
    send(&lea, &id, &zoe, &other).await.unwrap();
    let file = upload(&lea, &id, &bytes(CHUNK + 1)).await;
    let sent = send(&lea, &id, &zoe, &file).await.unwrap();
    assert_eq!(kept(&server), (2, 3));

    lea.about(&id, "reaction", &sent, &zoe, "👍").await.unwrap();
    lea.about(&id, "edit", &sent, &zoe, "une autre légende").await.unwrap();
    assert!(pull(&zoe, &file, 1).await.is_ok(), "modifier garde le fichier");

    lea.about(&id, "deletion", &sent, &zoe, "").await.unwrap();
    assert_eq!(kept(&server), (1, 1));
    assert_eq!(pull(&zoe, &file, 0).await, refused("file_gone"));
    assert!(pull(&zoe, &other, 0).await.is_ok());
}

#[tokio::test]
async fn a_file_stays_while_someone_has_it() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let file = upload(&lea, &id, &bytes(100)).await;
    let sent = send(&lea, &id, &zoe, &file).await.unwrap();
    erase(&lea, &id, &sent).await;
    assert!(pull(&zoe, &file, 0).await.is_ok());
    erase(&zoe, &id, &sent).await;
    assert_eq!(kept(&server), (0, 0));

    // Quitter la discussion, c'est tout effacer pour soi.
    let file = upload(&lea, &id, &bytes(100)).await;
    send(&lea, &id, &zoe, &file).await.unwrap();
    upload(&zoe, &id, &bytes(100)).await;
    for (device, left) in [(&lea, 1), (&zoe, 0)] {
        device.ask(Method::Delete, &format!("/v1/conversations/{id}"), Value::Null).await.unwrap();
        assert_eq!(kept(&server), (left, left));
    }
}

#[tokio::test]
async fn a_deleted_account_leaves_its_photos_to_friends() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let file = upload(&lea, &id, &bytes(100)).await;
    send(&lea, &id, &zoe, &file).await.unwrap();
    upload(&lea, &id, &bytes(100)).await;

    lea.delete_account(&server).await;
    assert_eq!(kept(&server), (1, 1), "sans message, plus personne n'en a besoin");
    assert!(pull(&zoe, &file, 0).await.unwrap() == bytes(100));

    zoe.delete_account(&server).await;
    assert_eq!(kept(&server), (0, 0));
}

#[tokio::test]
async fn the_account_limit_is_enforced() {
    let server = TestServer::with_room(1_000);
    let (lea, zoe, id) = friends(&server).await;
    let storage = lea.get("/v1/account/storage").await.unwrap();
    assert_eq!(storage, json!({ "used": 0, "limit": 1_000 }));

    // La place est prise avant le premier morceau.
    create(&lea, &id, 400).await.unwrap();
    let file = upload(&lea, &id, &bytes(600)).await;
    let sent = send(&lea, &id, &zoe, &file).await.unwrap();
    assert_eq!(used(&lea).await, 1_000);
    assert_eq!(create(&lea, &id, 1).await, refused("storage_full"));
    assert_eq!(used(&zoe).await, 0, "chacun la sienne");

    lea.about(&id, "deletion", &sent, &zoe, "").await.unwrap();
    assert_eq!(used(&lea).await, 400);

    let file = upload(&lea, &id, &bytes(600)).await;
    let sent = send(&lea, &id, &zoe, &file).await.unwrap();
    erase(&lea, &id, &sent).await;
    assert_eq!(used(&lea).await, 400, "elle ne l'a plus");
    assert!(pull(&zoe, &file, 0).await.is_ok(), "mais l'autre, si");
}

#[tokio::test]
async fn an_abandoned_upload_is_erased_after_a_week() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let abandoned = upload(&lea, &id, &bytes(100)).await;
    let file = upload(&lea, &id, &bytes(100)).await;
    send(&lea, &id, &zoe, &file).await.unwrap();

    server.clock.advance(7 * DAY - 1);
    server.cleanup().await;
    assert_eq!(kept(&server), (2, 2));
    server.clock.advance(1);
    server.cleanup().await;
    assert_eq!(kept(&server), (1, 1));
    assert_eq!(send(&lea, &id, &zoe, &abandoned).await, refused("file_gone"));
    assert!(pull(&zoe, &file, 0).await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn others_are_served_during_a_long_upload() {
    let server = TestServer::start();
    let (lea, zoe, id) = friends(&server).await;
    let (max, noe) = (Device::new_account(&server).await, Device::new_account(&server).await);
    let elsewhere = befriend(&max, &noe).await;
    max.change(&elsewhere, "start", 0, &[&max, &noe]).await.unwrap();

    let file = create(&lea, &id, LARGEST_FILE).await.unwrap();
    let uploading = tokio::spawn(async move {
        let chunk = bytes(CHUNK);
        for place in 0..usize::try_from(LARGEST_FILE / CHUNK_BYTES).unwrap() {
            push(&lea, &file, place, &chunk).await.unwrap();
        }
        send(&lea, &id, &zoe, &file).await.unwrap();
    });
    let mut answers = 0;
    while !uploading.is_finished() {
        let asked = Instant::now();
        max.message(&elsewhere, 1, &noe, "tu es là ?").await.unwrap();
        assert!(asked.elapsed() < Duration::from_secs(1), "{:?}", asked.elapsed());
        answers += 1;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    uploading.await.unwrap();
    assert!(answers > 1, "les deux ont bien eu lieu en même temps");
}
