//! Les fichiers que le serveur garde, sans savoir ce qu'ils contiennent.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use std::time::{Duration, Instant};

use messagerie_core::{
    Attachment, AttachmentKind, Body, CLEAR_CHUNK, Client, Draft, Error, ImageFormat, Message,
    Method, Request, SendState, Transfers,
};
use messagerie_proto::{
    Bytes, ConversationId, FileId, MessageId,
    api::{CHUNK_BYTES, LARGEST_FILE},
};
use serde_json::{Value, json};
use support::{
    Disk, Link, TestServer,
    device::{Device, befriend, friends, message, refused},
    open,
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
async fn files_never_fill_the_disk() {
    let server = TestServer::with_a_full_disk();
    let (lea, zoe, id) = friends(&server).await;
    assert_eq!(create(&lea, &id, 1).await, refused("storage_full"));
    let text = lea.message(&id, 1, &zoe, "sans photo").await;
    assert!(text.is_ok(), "les messages passent encore");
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

/// Une vraie app, et son réseau.
struct App {
    link: Link,
    client: Client<Link, Disk>,
}

impl App {
    async fn open(server: &TestServer) -> Self {
        let link = Link::new(server.visitor("203.0.113.1"));
        Self { client: open(link.clone(), &Disk::default()).await, link }
    }

    async fn new_account(server: &TestServer, name: &str) -> Self {
        let mut app = Self::open(server).await;
        app.client.register(name, PASSWORD, "Chrome").await.unwrap();
        app
    }

    async fn second(&self, server: &TestServer) -> Self {
        let mut app = Self::open(server).await;
        let id = self.client.account().unwrap().account_id.to_string();
        app.client.login(&id, PASSWORD, "Safari").await.unwrap();
        app
    }

    async fn sync(&mut self) {
        while self.client.sync().await.unwrap().more {}
    }

    async fn messages(&mut self, id: &ConversationId) -> Vec<Message> {
        self.client.messages(id, None).await.unwrap().messages
    }

    fn transfers(&self) -> Transfers<Link> {
        self.client.transfers(self.link.clone()).unwrap()
    }

    async fn upload(&self, id: &ConversationId, content: &[u8], name: &str) -> Attachment {
        let transfers = self.transfers();
        let mut upload = transfers.start(id, content.len() as u64).await.unwrap();
        for chunk in chunks(content) {
            transfers.push(&mut upload, chunk).await.unwrap();
        }
        upload.finish(name, AttachmentKind::File).unwrap()
    }

    async fn download(&self, file: &Attachment) -> Result<Vec<u8>, Error> {
        let mut content = Vec::new();
        for place in 0..file.chunks() {
            content.extend_from_slice(&self.transfers().pull(file, place).await?);
        }
        Ok(content)
    }
}

const PASSWORD: &str = "trois chats dorment";

/// Un fichier vide a un morceau, vide.
fn chunks(content: &[u8]) -> Vec<&[u8]> {
    if content.is_empty() { vec![content] } else { content.chunks(CLEAR_CHUNK).collect() }
}

/// Léa et Zoé, amies.
async fn apps(server: &TestServer) -> (App, App, ConversationId) {
    let mut lea = App::new_account(server, "Léa").await;
    let mut zoe = App::new_account(server, "Zoé").await;
    let secret = lea.client.invite().await.unwrap().secret;
    zoe.client.open_invitation(&secret).await.unwrap();
    let id = zoe.client.accept_invitation().await.unwrap();
    settle(&mut [&mut lea, &mut zoe]).await;
    (lea, zoe, id)
}

async fn settle(apps: &mut [&mut App]) {
    for _ in 0..3 {
        for app in apps.iter_mut() {
            app.sync().await;
        }
    }
}

fn with(file: Attachment, text: &str) -> Draft {
    Draft { file: Some(file), ..text.into() }
}

fn is_chunk(request: &Request) -> bool {
    request.method == Method::Post && request.path.starts_with("/v1/files/")
}

#[tokio::test]
async fn every_size_survives() {
    let server = TestServer::start();
    let (lea, zoe, id) = apps(&server).await;
    let sizes =
        [0, 1, 64 * 1024, CLEAR_CHUNK - 1, CLEAR_CHUNK, CLEAR_CHUNK + 1, 5 * CLEAR_CHUNK / 2];
    for size in sizes {
        let content = bytes(size);
        let mut file = lea.upload(&id, &content, "a.bin").await;
        assert!(zoe.download(&file).await.unwrap() == content, "{size}");
        file.id = FileId::random();
        assert_eq!(zoe.download(&file).await.err(), Some(Error::FileGone));
    }
    let too_large = 100 * CLEAR_CHUNK as u64 + 1;
    lea.link.sent();
    assert_eq!(lea.transfers().start(&id, too_large).await.err(), Some(Error::FileTooLarge));
    assert!(lea.link.sent().is_empty(), "inutile de demander");
}

#[tokio::test]
async fn a_cut_upload_resumes_with_the_same_bytes() {
    let server = TestServer::start();
    let (lea, zoe, id) = apps(&server).await;
    let content = bytes(3 * CLEAR_CHUNK);
    for delivered in [false, true] {
        let transfers = lea.transfers();
        let mut upload = transfers.start(&id, content.len() as u64).await.unwrap();
        lea.link.sent();
        for chunk in chunks(&content) {
            lea.link.cut(is_chunk, delivered);
            assert_eq!(transfers.push(&mut upload, chunk).await, Err(Error::Network));
            assert_eq!(transfers.resend(&mut upload).await, Err(Error::Network));
            lea.link.repair();
            let refused = transfers.push(&mut upload, &vec![0; CLEAR_CHUNK]).await;
            assert_eq!(refused, Err(Error::InvalidFile), "un autre contenu, à la même place");
            transfers.resend(&mut upload).await.unwrap();
            transfers.resend(&mut upload).await.unwrap();

            let sent = lea.link.sent();
            assert_eq!(sent.len(), 3);
            assert!(sent.iter().all(|request| request.path == sent[0].path));
            assert!(sent.iter().all(|request| request.body == sent[0].body), "{delivered}");
        }
        let file = upload.finish("a.bin", AttachmentKind::File).unwrap();
        assert!(zoe.download(&file).await.unwrap() == content);
    }

    let upload = lea.transfers().start(&id, 10).await.unwrap();
    assert!(upload.finish("a.bin", AttachmentKind::File).err() == Some(Error::InvalidFile));
}

#[tokio::test]
async fn a_photo_reaches_every_device() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = apps(&server).await;
    let mut tablet = zoe.second(&server).await;
    settle(&mut [&mut tablet, &mut lea, &mut zoe]).await;

    let kind = AttachmentKind::Image {
        format: ImageFormat::Jpeg,
        width: 1920,
        height: 2560,
        preview: Bytes(vec![7; 4_000]),
    };
    let content = bytes(300_000);
    let file = Attachment { kind, ..lea.upload(&id, &content, "photo.jpg").await };
    let waiting = lea.client.compose(&id, with(file.clone(), "")).await.unwrap();
    let shown =
        |message: &Message| message.body == Body::File { file: file.clone(), text: "".into() };
    assert!(shown(&waiting) && waiting.state == SendState::Pending);
    settle(&mut [&mut lea, &mut zoe, &mut tablet]).await;

    let mut new = zoe.second(&server).await;
    new.sync().await;
    for app in [&mut lea, &mut zoe, &mut tablet, &mut new] {
        assert!(shown(app.client.conversations()[0].last.as_ref().unwrap()));
        let messages = app.messages(&id).await;
        assert!(messages.len() == 1 && shown(&messages[0]));
        assert!(app.download(&file).await.unwrap() == content);
    }

    // Avec une légende, en réponse.
    let to = lea.messages(&id).await[0].id;
    let file = lea.upload(&id, &content, "b.pdf").await;
    let draft = Draft { reply_to: Some(to), ..with(file, "  la suite ") };
    lea.client.compose(&id, draft).await.unwrap();
    settle(&mut [&mut lea, &mut zoe]).await;
    let last = zoe.messages(&id).await.pop().unwrap();
    assert_eq!(last.reply_to, Some(to));
    let Body::File { file, text } = last.body else { panic!("pas un fichier") };
    assert_eq!((file.name.as_str(), text.as_str()), ("b.pdf", "la suite"));

    let too_long = Draft { file: Some(file), ..Draft::from("a".repeat(4_001).as_str()) };
    assert_eq!(lea.client.compose(&id, too_long).await.err(), Some(Error::InvalidMessage));
    let storage = lea.client.storage_use().await.unwrap();
    assert!(storage.used > 600_000 && storage.limit == 5 << 30);
}

#[tokio::test]
async fn a_message_whose_file_is_gone_blocks_nothing() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = apps(&server).await;
    let file = lea.upload(&id, &bytes(100), "a.pdf").await;
    lea.link.cut(|_| true, false);
    lea.client.compose(&id, with(file, "tiens")).await.unwrap();
    lea.client.compose(&id, "et voilà".into()).await.unwrap();
    server.clock.advance(8 * DAY);
    server.cleanup().await;

    lea.link.repair();
    let mut lost = Vec::new();
    loop {
        let update = lea.client.sync().await.unwrap();
        let messages = update.messages.into_iter().map(|(_, message)| message);
        lost.extend(messages.filter(|message| message.state == SendState::Lost));
        if !update.more {
            break;
        }
    }
    assert_eq!(lost.len(), 1);
    let states =
        |messages: &[Message]| -> Vec<_> { messages.iter().map(|message| message.state).collect() };
    let shown = lea.messages(&id).await;
    assert_eq!(states(&shown), [SendState::Sent, SendState::Lost]);
    zoe.sync().await;
    let received = zoe.messages(&id).await;
    assert!(
        received.len() == 1
            && matches!(&received[0].body, Body::Text { text, .. } if text == "et voilà")
    );

    lea.link.sent();
    lea.sync().await;
    let again = lea.link.sent().iter().any(|request| request.path.ends_with("/messages"));
    assert!(!again, "il n'est pas renvoyé sans fin");
    lea.client.discard(&id, &lost[0].id).await.unwrap();
    assert_eq!(states(&lea.messages(&id).await), [SendState::Sent]);
}

#[tokio::test]
async fn the_server_never_sees_a_name_or_a_key() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = apps(&server).await;
    let content = "le code du portail est 4271 ".repeat(5_000);
    let file = lea.upload(&id, content.as_bytes(), "ordonnance.pdf").await;
    lea.client.compose(&id, with(file.clone(), "confidentiel")).await.unwrap();
    settle(&mut [&mut lea, &mut zoe]).await;
    assert!(zoe.download(&file).await.unwrap() == content.as_bytes());

    let mut seen = Vec::new();
    for app in [&lea, &zoe] {
        app.link.sent().into_iter().for_each(|request| seen.extend(request.body));
    }
    for file in ["messagerie.db", "messagerie.db-wal"] {
        seen.extend(std::fs::read(server.data_dir.path().join(file)).unwrap());
    }
    let key = json!(file.key).as_str().unwrap().to_owned();
    let secrets = [&b"ordonnance"[..], b"confidentiel", b"portail", key.as_bytes(), &file.key.0];
    for (place, secret) in secrets.iter().enumerate() {
        assert!(!seen.windows(secret.len()).any(|bytes| bytes == *secret), "secret n° {place}");
    }
}
