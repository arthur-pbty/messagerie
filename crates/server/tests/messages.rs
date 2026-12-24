//! Écrire et recevoir, avec plusieurs appareils, des coupures et des disques pleins.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, AtomicUsize, Ordering},
};

use messagerie_core::{
    Body, Change, Changed, Client, DeviceKeys, Draft, Error, Message, Method, Request, Response,
    SendState, Status, Transport, Vault,
};
use messagerie_proto::{
    AccountId, Bytes, ConversationId, DeviceCertificate, MessageId,
    api::{ChangeKind, NewChange},
};
use openmls::prelude::{
    BasicCredential, Ciphersuite, CredentialWithKey, GroupId, MlsGroup, MlsGroupJoinConfig,
    MlsMessageBodyIn, MlsMessageIn, OpenMlsProvider,
    tls_codec::{DeserializeBytes, Serialize as _},
};
use openmls_rust_crypto::OpenMlsRustCrypto;
use rusqlite::params;
use support::{Disk, Journal, Link, TestServer, open};
use tokio::runtime::Builder;

const PASSWORD: &str = "trois chats dorment";
const NEW_PASSWORD: &str = "quatre chiens courent";
const DAY: i64 = 24 * 3_600;

/// Un appareil, et ce que son écran montre.
struct Phone {
    link: Link,
    disk: Disk,
    app: Client<Link, Disk>,
    screen: BTreeMap<ConversationId, Vec<Message>>,
    /// L'app vient de s'ouvrir : rien n'est encore affiché.
    blank: bool,
    /// Les messages que cette personne n'a pas encore vus partir.
    waiting: BTreeSet<MessageId>,
}

impl Phone {
    async fn new(server: &TestServer) -> Self {
        let (link, disk) = (Link::new(server.visitor("203.0.113.1")), Disk::default());
        let app = open(link.clone(), &disk).await;
        let (screen, waiting) = (BTreeMap::new(), BTreeSet::new());
        Self { link, disk, app, screen, blank: false, waiting }
    }

    async fn new_account(server: &TestServer, name: &str) -> Self {
        let mut phone = Self::new(server).await;
        phone.app.register(name, PASSWORD, "Chrome").await.unwrap();
        phone
    }

    /// Un autre appareil du même compte.
    async fn second(&self, server: &TestServer) -> Self {
        let mut phone = Self::new(server).await;
        phone.login(self.account()).await;
        phone
    }

    async fn login(&mut self, account: AccountId) {
        self.app.login(&account.to_string(), PASSWORD, "Safari").await.unwrap();
    }

    fn account(&self) -> AccountId {
        self.app.account().unwrap().account_id
    }

    /// L'app est fermée, puis rouverte.
    async fn reopen(&mut self) {
        self.app = open(self.link.clone(), &self.disk).await;
        self.screen.clear();
        self.blank = true;
    }

    /// Fait tout ce qu'il y a à faire, comme l'interface quand elle est réveillée.
    async fn sync(&mut self) -> Result<(), Error> {
        for _ in 0..200 {
            let update = self.app.sync().await?;
            let before = self.screen.clone();
            for id in update.reload {
                self.load(&id).await?;
            }
            for (id, message) in update.messages {
                self.show(&id, message);
            }
            for (id, change) in update.changes {
                self.change(&id, &change);
            }
            let quiet = !update.more && self.screen == before;
            if quiet && self.blank {
                let shown = self.app.conversations();
                for id in shown.iter().map(|shown| shown.id).collect::<Vec<_>>() {
                    self.load(&id).await?;
                }
                self.blank = false;
            } else if quiet {
                return Ok(());
            }
        }
        panic!("cet appareil n'arrive pas au repos");
    }

    /// Toute la discussion, page par page.
    async fn load(&mut self, id: &ConversationId) -> Result<(), Error> {
        let mut page = self.app.messages(id, None).await?;
        let mut messages = page.messages;
        while page.more {
            page = self.app.messages(id, messages[0].seq).await?;
            messages.splice(0..0, page.messages);
        }
        messages.iter().for_each(|message| self.follow(message));
        self.screen.insert(*id, messages);
        Ok(())
    }

    fn follow(&mut self, message: &Message) {
        if message.from_me {
            match message.state {
                SendState::Pending => drop(self.waiting.insert(message.id)),
                _ => drop(self.waiting.remove(&message.id)),
            }
        }
    }

    fn change(&mut self, id: &ConversationId, change: &Change) {
        let shown = self.screen.get_mut(id).into_iter().flatten();
        shown.filter(|shown| shown.id == change.message).for_each(|shown| change.apply(shown));
    }

    fn show(&mut self, id: &ConversationId, message: Message) {
        self.follow(&message);
        let messages = self.screen.entry(*id).or_default();
        messages.retain(|shown| shown.id != message.id);
        messages.push(message);
        messages.sort_by_key(|message| message.seq.unwrap_or(u64::MAX));
    }

    async fn write(&mut self, id: &ConversationId, text: &str) {
        self.reply(id, text, None).await;
    }

    async fn reply(&mut self, id: &ConversationId, text: &str, to: Option<MessageId>) {
        let draft = Draft { reply_to: to, ..text.into() };
        let message = self.app.compose(id, draft).await.unwrap();
        self.show(id, message);
    }

    /// Le message affiché qui contient ce texte.
    fn find(&self, id: &ConversationId, text: &str) -> MessageId {
        let is_it = |message: &&Message| matches!(&message.body, Body::Text { text: shown, .. } if shown == text);
        self.screen[id].iter().find(is_it).unwrap().id
    }

    /// Ces trois-là se voient tout de suite, sans attendre l'envoi.
    async fn react(&mut self, id: &ConversationId, to: MessageId, emoji: Option<&str>) {
        self.app.react(id, &to, emoji).await.unwrap();
        self.did(id, to, Changed::Reaction(emoji.map(str::to_owned)));
    }

    async fn edit(&mut self, id: &ConversationId, to: MessageId, text: &str) {
        self.app.edit(id, &to, text, None).await.unwrap();
        self.did(id, to, Changed::Edited(text.to_owned()));
    }

    async fn delete(&mut self, id: &ConversationId, to: MessageId) {
        self.app.delete_for_all(id, &to).await.unwrap();
        self.did(id, to, Changed::Deleted);
    }

    fn did(&mut self, id: &ConversationId, message: MessageId, what: Changed) {
        self.change(id, &Change { message, from_me: true, what });
    }

    /// Écrit et envoie.
    async fn send(&mut self, id: &ConversationId, text: &str) {
        self.write(id, text).await;
        self.sync().await.unwrap();
    }

    fn texts(&self, id: &ConversationId) -> Vec<String> {
        self.screen.get(id).into_iter().flatten().map(text).collect()
    }

    /// Les demandes qui changent quelque chose sur le serveur.
    fn posts(&self) -> Vec<String> {
        let posts = self.link.sent().into_iter();
        posts.filter(|sent| sent.method == Method::Post).map(|sent| sent.path).collect()
    }
}

fn side(from_me: bool) -> char {
    if from_me { '>' } else { '<' }
}

/// « > » pour moi, « < » pour l'autre, puis l'état s'il n'est pas envoyé, et les
/// réactions : « > oui (modifié) <👍 ».
fn text(message: &Message) -> String {
    let from = side(message.from_me);
    let body = match &message.body {
        Body::Text { text, edited: false } => text,
        Body::Text { text, edited: true } => &format!("{text} (modifié)"),
        Body::File { file, text } => &format!("[{}] {text}", file.name),
        Body::Deleted => "[supprimé]",
        Body::Unknown => "[inconnu]",
        Body::Unreadable => "[illisible]",
    };
    let state = match message.state {
        SendState::Sent => "",
        SendState::Pending => " (en attente)",
        SendState::Refused => " (refusé)",
        SendState::Lost => " (perdu)",
    };
    assert_eq!(message.seq.is_some(), message.state == SendState::Sent);
    assert_eq!(message.at.is_some(), message.state == SendState::Sent);
    // L'auteur d'abord : le même ordre, vu des deux comptes.
    let mut reactions = message.reactions.clone();
    reactions.sort_by_key(|reaction| reaction.from_me != message.from_me);
    let reactions = reactions.iter();
    let reactions: Vec<_> = reactions
        .map(|reaction| format!(" {}{}", side(reaction.from_me), reaction.emoji))
        .collect();
    format!("{from} {body}{state}{}", reactions.concat())
}

/// Le même écran, vu de l'autre compte.
fn seen_by_the_other(texts: &[String]) -> Vec<String> {
    let flip = |letter| match letter {
        '>' => '<',
        '<' => '>',
        letter => letter,
    };
    texts.iter().map(|text| text.chars().map(flip).collect()).collect()
}

async fn befriend(inviter: &mut Phone, invited: &mut Phone) -> ConversationId {
    let secret = inviter.app.invite().await.unwrap().secret;
    invited.app.open_invitation(&secret).await.unwrap();
    invited.app.accept_invitation().await.unwrap()
}

/// Léa et Zoé, amies, avec un appareil chacune.
async fn friends(server: &TestServer) -> (Phone, Phone, ConversationId) {
    let mut lea = Phone::new_account(server, "Léa").await;
    let mut zoe = Phone::new_account(server, "Zoé").await;
    let id = befriend(&mut lea, &mut zoe).await;
    settle(&mut [&mut lea, &mut zoe]).await;
    (lea, zoe, id)
}

/// Laisse chacun apprendre ce que les autres viennent de faire.
async fn settle(phones: &mut [&mut Phone]) {
    for _ in 0..3 {
        for phone in phones.iter_mut() {
            phone.sync().await.unwrap();
        }
    }
}

/// Les deux peuvent s'écrire, et chacun lit l'autre.
async fn they_can_talk(lea: &mut Phone, zoe: &mut Phone, id: &ConversationId, about: &str) {
    lea.send(id, &format!("{about}, ça va ?")).await;
    zoe.sync().await.unwrap();
    zoe.send(id, &format!("{about}, oui")).await;
    lea.sync().await.unwrap();
    let expected = [format!("> {about}, ça va ?"), format!("< {about}, oui")];
    assert!(lea.texts(id).ends_with(&expected), "{:?}", lea.texts(id));
    assert!(zoe.texts(id).ends_with(&seen_by_the_other(&expected)), "{:?}", zoe.texts(id));
    assert_eq!(seen_by_the_other(&lea.texts(id)), zoe.texts(id));
}

fn is_message(request: &Request) -> bool {
    request.method == Method::Post && request.path.ends_with("/messages")
}

fn is_change(request: &Request) -> bool {
    request.method == Method::Post && request.path.ends_with("/changes")
}

fn everything(_: &Request) -> bool {
    true
}

fn count(server: &TestServer, condition: &str) -> i64 {
    let sql = format!("SELECT count(*) FROM entries WHERE {condition}");
    server.database().query_row(&sql, [], |row| row.get(0)).unwrap()
}

#[tokio::test]
async fn a_message_reaches_every_device() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = lea.second(&server).await;
    let mut computer = zoe.second(&server).await;
    settle(&mut [&mut tablet, &mut computer, &mut lea, &mut zoe]).await;

    lea.send(&id, "  bonjour \n").await;
    computer.sync().await.unwrap();
    computer.send(&id, "salut").await;
    for phone in [&mut lea, &mut tablet, &mut zoe, &mut computer] {
        phone.sync().await.unwrap();
    }
    for phone in [&lea, &tablet] {
        assert_eq!(phone.texts(&id), ["> bonjour", "< salut"]);
    }
    for phone in [&mut zoe, &mut computer] {
        assert_eq!(phone.texts(&id), ["< bonjour", "> salut"]);
        let [shown] = phone.app.conversations()[..] else { panic!("un seul ami") };
        assert_eq!(shown.unread, 1);
        assert_eq!(text(shown.last.as_ref().unwrap()), "> salut");
    }
    computer.link.sent();
    computer.send(&id, "tu fais quoi ?").await;
    let sent = computer.link.sent();
    let read = sent.iter().filter(|request| request.path.contains("/entries"));
    assert_eq!(read.count(), 1, "son propre message n'est pas à relire");
    zoe.app.mark_read(&id).await.unwrap();
    assert_eq!(zoe.app.conversations()[0].unread, 0);
    computer.sync().await.unwrap();
    assert_eq!(computer.app.conversations()[0].unread, 0, "lu sur un autre appareil");
}

#[tokio::test]
async fn the_last_to_write_comes_first() {
    let server = TestServer::start();
    let (mut lea, mut zoe, with_zoe) = friends(&server).await;
    let mut max = Phone::new_account(&server, "Max").await;
    let mut ana = Phone::new_account(&server, "Ana").await;
    let with_max = befriend(&mut lea, &mut max).await;
    zoe.send(&with_zoe, "premier").await;
    server.clock.advance(60);
    max.send(&with_max, "deuxième").await;
    let with_ana = befriend(&mut lea, &mut ana).await;
    lea.sync().await.unwrap();
    let order = |phone: &Phone| -> Vec<_> {
        phone.app.conversations().iter().map(|conversation| conversation.id).collect()
    };
    assert_eq!(order(&lea), [with_ana, with_max, with_zoe], "une nouvelle amie est en haut");

    server.clock.advance(60);
    lea.write(&with_zoe, "troisième").await;
    assert_eq!(order(&lea)[1], with_zoe, "sans attendre l'envoi");
    lea.sync().await.unwrap();
    assert_eq!(order(&lea), [with_ana, with_zoe, with_max]);
}

#[tokio::test]
async fn the_server_learns_nothing() {
    let journal = Journal::start();
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Le code du portail est 4271803655").await;

    let mut seen = Vec::new();
    let mut tokens = Vec::new();
    for phone in [&lea, &zoe] {
        for request in phone.link.sent() {
            seen.extend(request.body);
            tokens.extend(request.token);
        }
    }
    for file in ["messagerie.db", "messagerie.db-wal"] {
        seen.extend(fs::read(server.data_dir.path().join(file)).unwrap());
    }
    // Plus court, le code finirait par apparaître par hasard dans ce qui est chiffré.
    for secret in ["portail", "4271803655", "Léa", "Zoé"] {
        assert!(!seen.windows(secret.len()).any(|bytes| bytes == secret.as_bytes()), "{secret}");
    }
    let journal = journal.text();
    let ids = [lea.account().to_string(), zoe.account().to_string(), id.to_string()];
    assert!(tokens.len() > 10);
    for personal in ids.iter().chain(&tokens) {
        assert!(!journal.contains(personal), "{personal} dans : {journal}");
    }
}

#[tokio::test]
async fn history_opens_on_a_new_device() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    for n in 0..30 {
        lea.send(&id, &format!("{n} de Léa")).await;
        zoe.send(&id, &format!("{n} de Zoé")).await;
    }
    lea.sync().await.unwrap();

    let mut new = lea.second(&server).await;
    new.sync().await.unwrap();
    let latest = new.app.messages(&id, None).await.unwrap();
    assert_eq!((latest.messages.len(), latest.more), (50, true));
    let oldest = new.app.messages(&id, latest.messages[0].seq).await.unwrap();
    assert_eq!((oldest.messages.len(), oldest.more), (10, false));
    let all: Vec<_> = oldest.messages.iter().chain(&latest.messages).map(text).collect();
    let expected = (0..30).flat_map(|n| [format!("> {n} de Léa"), format!("< {n} de Zoé")]);
    assert_eq!(all, expected.collect::<Vec<_>>());
    assert_eq!(new.texts(&id), all);
    assert_eq!(lea.texts(&id), all);
}

#[tokio::test]
async fn a_phone_off_for_two_months() {
    for new_keys_meanwhile in [false, true] {
        let server = TestServer::start();
        let (mut lea, mut zoe, id) = friends(&server).await;
        they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
        if new_keys_meanwhile {
            lea.second(&server).await.sync().await.unwrap();
        }
        for n in 0..40 {
            lea.send(&id, &format!("jour {n}")).await;
        }
        server.clock.advance(61 * DAY);
        server.cleanup().await;
        assert_eq!(count(&server, "mls IS NOT NULL"), 0);

        zoe.reopen().await;
        zoe.sync().await.unwrap();
        zoe.load(&id).await.unwrap();
        assert_eq!(zoe.texts(&id).len(), 42);
        assert_eq!(zoe.texts(&id)[41], "< jour 39");
        they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
    }
}

// Trop de retard : relire une à une des centaines d'entrées serait trop long.
#[tokio::test]
async fn a_phone_far_behind() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    for n in 0..5 {
        lea.send(&id, &n.to_string()).await;
        zoe.sync().await.unwrap();
    }
    for n in 5..230 {
        server.clock.advance(1);
        lea.send(&id, &n.to_string()).await;
    }
    zoe.link.sent();
    zoe.sync().await.unwrap();
    let entered = zoe.link.sent().iter().filter(|sent| sent.path.ends_with("/group")).count();
    assert_eq!(entered, 1);
    assert_eq!(zoe.texts(&id), (0..230).map(|n| format!("< {n}")).collect::<Vec<_>>());
    they_can_talk(&mut lea, &mut zoe, &id, "Rattrapé").await;
}

#[tokio::test]
async fn both_write_at_once() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    for n in 0..20 {
        lea.write(&id, &format!("{n} de Léa")).await;
        zoe.write(&id, &format!("{n} de Zoé")).await;
        let (first, second) = tokio::join!(lea.sync(), zoe.sync());
        first.unwrap();
        second.unwrap();
    }
    settle(&mut [&mut lea, &mut zoe]).await;
    let texts = lea.texts(&id);
    assert_eq!(texts.len(), 40);
    assert_eq!(seen_by_the_other(&texts), zoe.texts(&id));
    for name in ["Léa", "Zoé"] {
        let of: Vec<_> = texts.iter().filter(|text| text.contains(name)).collect();
        let expected = (0..20).map(|n| format!("{n} de {name}"));
        assert!(of.iter().zip(expected).all(|(text, expected)| text.ends_with(&expected)));
        assert_eq!(of.len(), 20);
    }
}

#[tokio::test]
async fn a_cut_while_sending() {
    type Concerns = fn(&Request) -> bool;
    let cases: [(Concerns, bool, usize); 3] =
        [(is_message, false, 1), (is_message, true, 0), (is_change, true, 2)];
    for (concerns, delivered, still_to_send) in cases {
        let server = TestServer::start();
        let (mut lea, mut zoe, id) = friends(&server).await;
        lea.link.cut(concerns, delivered);
        lea.write(&id, "bonjour").await;
        assert_eq!(lea.sync().await, Err(Error::Network));
        if !delivered {
            assert_eq!(lea.sync().await, Err(Error::Network), "toujours coupé");
        }
        assert_eq!(lea.texts(&id), ["> bonjour (en attente)"]);

        lea.link.repair();
        lea.link.sent();
        lea.sync().await.unwrap();
        assert_eq!(lea.texts(&id), ["> bonjour"]);
        assert_eq!(lea.posts().len(), still_to_send, "ce qui est arrivé ne repart pas");
        zoe.sync().await.unwrap();
        assert_eq!(zoe.texts(&id), ["< bonjour"]);
        they_can_talk(&mut lea, &mut zoe, &id, "Rétabli").await;
        assert_eq!(count(&server, "kind = 'message'"), 3);
    }
}

#[tokio::test]
async fn news_survive_a_cut() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    lea.send(&id, "reçu juste avant la coupure").await;
    zoe.link.cut(is_message, false);
    zoe.write(&id, "à envoyer").await;
    assert_eq!(zoe.sync().await, Err(Error::Network));
    zoe.link.repair();
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id)[2..], ["< reçu juste avant la coupure", "> à envoyer"]);
}

#[tokio::test]
async fn a_cut_after_entering_does_not_change_keys_twice() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    let mut tablet = lea.second(&server).await;
    let before = count(&server, "kind = 'change'");
    tablet.link.cut(|request| request.path.contains("/entries"), false);
    assert_eq!(tablet.sync().await, Err(Error::Network));
    tablet.reopen().await;
    tablet.link.repair();
    tablet.sync().await.unwrap();
    assert_eq!(count(&server, "kind = 'change'"), before + 1);
    assert_eq!(tablet.texts(&id), lea.texts(&id));
}

#[tokio::test]
async fn closing_between_saving_and_sending() {
    for delivered in [false, true] {
        let server = TestServer::start();
        let (mut lea, mut zoe, id) = friends(&server).await;
        they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
        lea.link.cut(is_message, delivered);
        lea.write(&id, "un").await;
        lea.write(&id, "deux").await;
        lea.sync().await.unwrap_err();

        lea.link.repair();
        lea.reopen().await;
        lea.app.refresh().await.unwrap();
        lea.load(&id).await.unwrap();
        let sent = if delivered { "> un" } else { "> un (en attente)" };
        assert_eq!(lea.texts(&id)[2..], [sent, "> deux (en attente)"]);
        assert_eq!(text(lea.app.conversations()[0].last.as_ref().unwrap()), "> deux (en attente)");
        lea.sync().await.unwrap();
        zoe.sync().await.unwrap();
        for (phone, expected) in [(&lea, ["> un", "> deux"]), (&zoe, ["< un", "< deux"])] {
            assert_eq!(phone.texts(&id)[2..], expected);
        }
        assert_eq!(count(&server, "kind = 'message'"), 4);
    }
}

#[tokio::test]
async fn nothing_leaves_unsaved() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.disk.refuse_writes(true);
    assert!(matches!(lea.app.compose(&id, "perdu".into()).await, Err(Error::Storage)));
    lea.disk.refuse_writes(false);
    lea.sync().await.unwrap();
    lea.load(&id).await.unwrap();
    assert!(lea.texts(&id).is_empty());

    for about in ["sans clés", "avec des clés"] {
        lea.write(&id, about).await;
        lea.disk.refuse_writes(true);
        lea.link.sent();
        lea.sync().await.unwrap();
        assert_eq!(lea.posts(), [""; 0], "{about}");
        assert_eq!(lea.texts(&id).last().unwrap(), &format!("> {about} (en attente)"));
        lea.disk.refuse_writes(false);
        lea.sync().await.unwrap();
        assert_eq!(lea.texts(&id).last().unwrap(), &format!("> {about}"));
        settle(&mut [&mut zoe, &mut lea]).await;
    }

    // Un disque plein n'empêche pas de lire.
    lea.disk.refuse_writes(true);
    zoe.send(&id, "tu me lis ?").await;
    lea.sync().await.unwrap();
    assert_eq!(lea.texts(&id).last().unwrap(), "< tu me lis ?");
    lea.disk.refuse_writes(false);
    they_can_talk(&mut lea, &mut zoe, &id, "De la place").await;

    let mut full = zoe.second(&server).await;
    full.disk.refuse_writes(true);
    full.link.sent();
    full.sync().await.unwrap();
    assert_eq!(full.posts(), [""; 0]);
    assert_eq!(full.texts(&id), zoe.texts(&id));
}

#[tokio::test]
async fn a_disconnected_device_is_shut_out() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut stolen = zoe.second(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    settle(&mut [&mut stolen, &mut lea, &mut zoe]).await;
    let (before, database) = (stolen.disk.records(), server.database());
    let member = "SELECT count(*) FROM group_members WHERE device_id = ?1";
    let device: Vec<u8> = database
        .query_row("SELECT id FROM devices ORDER BY rowid DESC LIMIT 1", [], |row| row.get(0))
        .unwrap();
    let is_member = |_: ()| -> i64 { database.query_row(member, [&device], |r| r.get(0)).unwrap() };
    assert_eq!(is_member(()), 1);
    database.execute_batch("CREATE TABLE kept AS SELECT * FROM devices").unwrap();

    let listed = zoe.app.devices().await.unwrap();
    zoe.app.disconnect(&listed[1].id.to_string()).await.unwrap();
    assert_eq!(stolen.sync().await, Err(Error::SessionRevoked));
    assert!(stolen.app.account().is_none() && stolen.disk.records().is_empty());

    lea.send(&id, "secret").await;
    assert_eq!(is_member(()), 0, "exclu avant le premier message");

    // Même avec une copie de son disque et un serveur complice, sans les copies.
    database.execute_batch("INSERT OR IGNORE INTO devices SELECT * FROM kept").unwrap();
    database.execute_batch("UPDATE copies SET content = x'00'").unwrap();
    stolen.disk = Disk::with(before);
    stolen.reopen().await;
    stolen.link.cut(is_change, false);
    let _ = stolen.sync().await;
    let _ = stolen.load(&id).await;
    assert!(!stolen.texts(&id).iter().any(|text| text.contains("secret")));
}

#[tokio::test]
async fn lost_keys_heal() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Au début").await;
    let key = format!("conversation/{id}");
    assert!(lea.disk.records().contains_key(&key));
    lea.disk.set(&key, None);
    they_can_talk(&mut lea, &mut zoe, &id, "Effacées").await;
    lea.disk.set(&key, Some(b"n'importe quoi"));
    zoe.disk.set(&key, Some(b"n'importe quoi"));
    they_can_talk(&mut lea, &mut zoe, &id, "Abîmées").await;
}

#[tokio::test]
async fn a_damaged_block_does_not_lose_the_message() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    for text in ["copie abîmée", "bloc effacé", "bloc abîmé", "rien ne reste", "intact"] {
        lea.send(&id, text).await;
    }
    let database = server.database();
    let first: i64 =
        database.query_row("SELECT max(seq) - 4 FROM entries", [], |row| row.get(0)).unwrap();
    for (sql, entry) in [
        ("UPDATE copies SET content = x'00' WHERE seq = ?1", 0),
        ("UPDATE entries SET mls = NULL WHERE seq = ?1", 1),
    ] {
        database.execute(sql, [first + entry]).unwrap();
    }
    zoe.sync().await.unwrap();
    let expected =
        ["< copie abîmée", "< bloc effacé", "< bloc abîmé", "< rien ne reste", "< intact"];
    assert_eq!(zoe.texts(&id)[2..], expected);

    let mut later = zoe.second(&server).await;
    later.sync().await.unwrap();
    assert_eq!(later.texts(&id)[2], "< [illisible]", "l'historique n'a que les copies");
    assert_eq!(later.texts(&id)[3..], expected[1..]);

    lea.sync().await.unwrap();
    lea.send(&id, "encore un bloc abîmé").await;
    database
        .execute("UPDATE entries SET mls = x'00' WHERE seq = (SELECT max(seq) FROM entries)", [])
        .unwrap();
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id).last().unwrap(), "< encore un bloc abîmé");
    zoe.load(&id).await.unwrap();
    lea.load(&id).await.unwrap();
    database.execute_batch("UPDATE copies SET content = x'00' WHERE seq = 3").unwrap();
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
}

/// L'état d'un groupe où quelqu'un s'est ajouté lui-même, avec un certificat au
/// nom de `account` que ce compte n'a pas signé.
struct Intruder {
    provider: OpenMlsRustCrypto,
    group: MlsGroup,
}

impl Intruder {
    /// Rend aussi le changement et l'état public à déposer sur le serveur.
    fn enter(account: AccountId, group_info: &[u8]) -> (Self, Vec<u8>, Vec<u8>) {
        let (keys, provider) = (DeviceKeys::generate(), OpenMlsRustCrypto::default());
        let certificate = Vault::generate().certify(&account, &keys);
        let mut identity = Vec::new();
        ciborium::into_writer(&certificate, &mut identity).unwrap();
        let credential = CredentialWithKey {
            credential: BasicCredential::new(identity).into(),
            signature_key: keys.public_key().to_vec().into(),
        };
        let message = MlsMessageIn::tls_deserialize_exact_bytes(group_info).unwrap();
        let MlsMessageBodyIn::GroupInfo(group_info) = message.extract() else { panic!() };
        let config = MlsGroupJoinConfig::builder().use_ratchet_tree_extension(true).build();
        let (group, commit) = MlsGroup::external_commit_builder()
            .with_config(config)
            .build_group(&provider, group_info, credential)
            .unwrap()
            .load_psks(provider.storage())
            .unwrap()
            .build(provider.rand(), provider.crypto(), &keys, |_| true)
            .unwrap()
            .finalize(&provider)
            .unwrap();
        let change = commit.into_commit().tls_serialize_detached().unwrap();
        let group_info = group.export_group_info(provider.crypto(), &keys, true).unwrap();
        (Self { provider, group }, change, group_info.tls_serialize_detached().unwrap())
    }

    fn opens(&mut self, mls: &[u8]) -> bool {
        let message = MlsMessageIn::tls_deserialize_exact_bytes(mls).unwrap();
        let message = message.try_into_protocol_message().unwrap();
        self.group.process_message(&self.provider, message).is_ok()
    }
}

#[tokio::test]
async fn a_forged_member_is_never_trusted() {
    // Au nom de Zoé, au nom de Léa, ou d'un inconnu.
    for who in 0..3 {
        let server = TestServer::start();
        let (mut lea, mut zoe, id) = friends(&server).await;
        they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
        let database = server.database();
        let group_info: Vec<u8> = database
            .query_row("SELECT group_info FROM conversations", [], |row| row.get(0))
            .unwrap();
        let name = [zoe.account(), lea.account(), AccountId::random()][who];
        let (mut intruder, change, group_info) = Intruder::enter(name, &group_info);
        let seq: i64 = database
            .query_row(
                "UPDATE conversations SET last_seq = last_seq + 1, last_change = last_seq + 1,
                    group_info = ?1 RETURNING last_seq",
                [group_info],
                |row| row.get(0),
            )
            .unwrap();
        database
            .execute(
                "INSERT INTO entries (conversation_id, seq, kind, account_id, device_id, mls, created_at)
                 SELECT id, ?1, 'change', ?2, zeroblob(16), ?3, 0 FROM conversations",
                params![seq, zoe.account().to_string(), change],
            )
            .unwrap();
        for sql in [
            "UPDATE accounts SET version = version + 1",
            "UPDATE participants SET version =
                (SELECT version FROM accounts WHERE id = account_id)",
        ] {
            database.execute(sql, []).unwrap();
        }

        settle(&mut [&mut lea, &mut zoe]).await;
        they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
        let mut statement =
            database.prepare("SELECT mls FROM entries WHERE seq > ?1 AND mls IS NOT NULL").unwrap();
        let blocks = statement.query_map([seq], |row| row.get(0)).unwrap();
        let blocks: Vec<Vec<u8>> = blocks.map(Result::unwrap).collect();
        assert!(blocks.len() >= 2);
        assert!(!blocks.iter().any(|block| intruder.opens(block)), "rien n'est chiffré pour lui");
    }
}

/// L'app de Zoé est trafiquée : son groupe n'a qu'un membre, bien à elle, mais
/// si gros que personne d'autre n'y tient.
async fn crowd_out(zoe: &Phone, id: &ConversationId, seq: u64) -> Response {
    let state = zoe.app.account().unwrap().to_bytes();
    let state: ciborium::Value = ciborium::from_reader(state.as_slice()).unwrap();
    let part = |name: &str| {
        let parts = state.as_map().unwrap().iter();
        let mut named = parts.filter(|(key, _)| key.as_text() == Some(name));
        named.next().unwrap().1.clone()
    };
    let keys: DeviceKeys = part("device").deserialized().unwrap();
    let certificate: DeviceCertificate = part("certificate").deserialized().unwrap();
    let token: String = part("token").deserialized().unwrap();

    let mut identity = Vec::new();
    ciborium::into_writer(&certificate, &mut identity).unwrap();
    identity.resize(97_500, 0);
    let credential = CredentialWithKey {
        credential: BasicCredential::new(identity).into(),
        signature_key: keys.public_key().to_vec().into(),
    };
    let provider = OpenMlsRustCrypto::default();
    let group = MlsGroup::builder()
        .with_group_id(GroupId::from_slice(&[&id.as_bytes()[..], &[0; 16]].concat()))
        .ciphersuite(Ciphersuite::MLS_128_DHKEMX25519_CHACHA20POLY1305_SHA256_Ed25519)
        .use_ratchet_tree_extension(true)
        .build(&provider, &keys, credential)
        .unwrap();
    let group_info = group.export_group_info(provider.crypto(), &keys, true).unwrap();
    let change = NewChange {
        kind: ChangeKind::Start,
        after: seq,
        mls: None,
        group_info: Bytes(group_info.tls_serialize_detached().unwrap()),
        members: vec![certificate.device_id],
    };
    let request = Request {
        method: Method::Post,
        path: format!("/v1/conversations/{id}/changes"),
        token: Some(token),
        body: serde_json::to_vec(&change).unwrap(),
        binary: false,
    };
    zoe.link.send(request).await.unwrap()
}

#[tokio::test]
async fn a_friend_cannot_crowd_us_out() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    settle(&mut [&mut lea, &mut zoe]).await;
    let seq = count(&server, "true").try_into().unwrap();
    assert_eq!(crowd_out(&zoe, &id, seq).await.status, 200);

    lea.send(&id, "tu es là ?").await;
    assert_eq!(lea.texts(&id).last().unwrap(), "> tu es là ?");
    settle(&mut [&mut lea, &mut zoe]).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
}

#[tokio::test]
async fn a_broken_conversation_does_not_stop_the_others() {
    let server = TestServer::start();
    let mut lea = Phone::new_account(&server, "Léa").await;
    let mut friends = Vec::new();
    for name in ["Zoé", "Max"] {
        let mut friend = Phone::new_account(&server, name).await;
        let id = befriend(&mut lea, &mut friend).await;
        settle(&mut [&mut lea, &mut friend]).await;
        they_can_talk(&mut lea, &mut friend, &id, "Avant").await;
        friends.push((id, friend));
    }
    lea.sync().await.unwrap();
    // Dans les deux ordres : la panne peut toucher la première ou la dernière.
    for (broken, other) in [(0, 1), (1, 0)] {
        for (id, friend) in &mut friends {
            friend.send(id, &format!("tu as vu ? {broken}")).await;
            friend.send(id, &format!("du nouveau {broken}")).await;
        }
        let news = [format!("< tu as vu ? {broken}"), format!("< du nouveau {broken}")];
        let ((broken, _), (other, _)) = (&friends[broken], &friends[other]);
        // Le serveur ne sait plus relire l'avant-dernière entrée.
        let database = server.database();
        let swap = "UPDATE entries SET device_id = ?2 WHERE conversation_id = ?1
            AND seq = (SELECT max(seq) - 1 FROM entries WHERE conversation_id = ?1)";
        let device = "SELECT device_id FROM entries WHERE conversation_id = ?1
            ORDER BY seq DESC LIMIT 1 OFFSET 1";
        let device: Vec<u8> =
            database.query_row(device, [broken.as_bytes()], |row| row.get(0)).unwrap();
        database.execute(swap, params![broken.as_bytes(), [0_u8; 3]]).unwrap();

        lea.sync().await.unwrap();
        assert!(lea.texts(other).ends_with(&news));
        lea.send(other, "bien reçu").await;
        assert_eq!(lea.texts(other).last().unwrap(), "> bien reçu");
        assert!(!lea.texts(broken).contains(&news[0]), "encore en panne");

        database.execute(swap, params![broken.as_bytes(), device]).unwrap();
        lea.sync().await.unwrap();
        assert!(lea.texts(broken).ends_with(&news));
        for (id, friend) in &mut friends {
            they_can_talk(&mut lea, friend, id, "Après").await;
        }
    }
}

#[tokio::test]
async fn an_exchange_cut_short_is_not_forgotten() {
    let server = TestServer::start();
    let mut lea = Phone::new_account(&server, "Léa").await;
    let mut friends = Vec::new();
    for name in ["Zoé", "Max"] {
        let mut friend = Phone::new_account(&server, name).await;
        let id = befriend(&mut lea, &mut friend).await;
        settle(&mut [&mut lea, &mut friend]).await;
        they_can_talk(&mut lea, &mut friend, &id, "Avant").await;
        friends.push((id, friend));
    }
    lea.sync().await.unwrap();
    for (id, friend) in &mut friends {
        friend.send(id, "coucou").await;
    }
    assert!(lea.app.sync().await.unwrap().more, "les deux discussions sont à lire");
    lea.link.cut(|_| true, false);
    assert!(matches!(lea.app.sync().await, Err(Error::Network)));
    lea.link.repair();

    // Quand il ne reste plus rien, l'app attend une nouveauté.
    let mut received = 0;
    let mut more = true;
    while more {
        let update = lea.app.sync().await.unwrap();
        received +=
            update.messages.iter().filter(|(_, message)| text(message) == "< coucou").count();
        more = update.more;
    }
    assert_eq!(received, 2);
}

#[tokio::test]
async fn reading_does_not_cover_what_is_still_coming() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    lea.app.mark_read(&id).await.unwrap();
    lea.sync().await.unwrap();
    let mut tablet = lea.second(&server).await;
    tablet.sync().await.unwrap();
    let unread = |phone: &Phone| phone.app.conversations()[0].unread;
    assert_eq!((unread(&lea), unread(&tablet)), (0, 0));

    // L'écran est ouvert sur cette discussion : il a appris qu'il y a un message,
    // mais ne l'a pas encore montré.
    zoe.send(&id, "encore là ?").await;
    assert!(lea.app.sync().await.unwrap().more);
    lea.app.mark_read(&id).await.unwrap();
    assert_eq!(unread(&lea), 1, "pas encore lu");
    lea.sync().await.unwrap();
    assert_eq!(unread(&lea), 1, "l'écran doit le redire");
    lea.app.mark_read(&id).await.unwrap();
    assert_eq!(unread(&lea), 0);
    tablet.sync().await.unwrap();
    lea.reopen().await;
    lea.sync().await.unwrap();
    assert_eq!((unread(&lea), unread(&tablet)), (0, 0));
}

/// Remet la base dans l'état de `backup`, puis relance le serveur.
fn restore(server: &mut TestServer, backup: &Path, phones: &[&Phone]) {
    for file in ["messagerie.db", "messagerie.db-wal", "messagerie.db-shm"] {
        let _ = fs::remove_file(server.data_dir.path().join(file));
    }
    fs::rename(backup, server.data_dir.path().join("messagerie.db")).unwrap();
    server.restart();
    for phone in phones {
        phone.link.connect(server.visitor("203.0.113.1"));
    }
}

/// Une copie de la base, comme celle de chaque nuit.
fn back_up(server: &TestServer) -> PathBuf {
    let backup = server.data_dir.path().join("sauvegarde.db");
    server.database().execute("VACUUM INTO ?1", [backup.to_str().unwrap()]).unwrap();
    backup
}

#[tokio::test]
async fn an_app_left_open_during_a_restore_misses_nothing() {
    // Selon le nombre de messages d'après, la version du compte reste en dessous
    // de celle que l'app connaît, la rejoint ou la dépasse.
    for messages in 0..6 {
        let mut server = TestServer::start();
        let (mut lea, mut zoe, with_zoe) = friends(&server).await;
        let mut max = Phone::new_account(&server, "Max").await;
        let with_max = befriend(&mut lea, &mut max).await;
        settle(&mut [&mut lea, &mut zoe, &mut max]).await;
        they_can_talk(&mut lea, &mut zoe, &with_zoe, "Avant").await;
        they_can_talk(&mut lea, &mut max, &with_max, "Avant").await;
        settle(&mut [&mut lea, &mut zoe, &mut max]).await;
        let backup = back_up(&server);
        for _ in 0..3 {
            max.send(&with_max, "perdu").await;
            lea.sync().await.unwrap();
        }

        restore(&mut server, &backup, &[&lea, &zoe, &max]);
        zoe.send(&with_zoe, "tu dors ?").await;
        for n in 0..messages {
            max.send(&with_max, &n.to_string()).await;
        }
        lea.sync().await.unwrap();
        assert_eq!(lea.texts(&with_zoe).last().unwrap(), "< tu dors ?", "{messages}");
        they_can_talk(&mut lea, &mut zoe, &with_zoe, "Après").await;
        they_can_talk(&mut lea, &mut max, &with_max, "Après").await;
    }
}

#[tokio::test]
async fn a_restored_backup() {
    // Avec 4 messages, la discussion a la même longueur qu'avant la panne. Et les
    // clés perdues portent le même numéro que les nouvelles, un autre, ou n'ont
    // pas changé.
    for (messages_before_zoe_returns, new_keys_at) in
        [(0, Some(0)), (0, None), (4, Some(0)), (4, Some(1)), (10, Some(0))]
    {
        let mut server = TestServer::start();
        let (mut lea, mut zoe, id) = friends(&server).await;
        they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
        settle(&mut [&mut lea, &mut zoe]).await;
        let backup = back_up(&server);

        // Quatre messages, et parfois un changement de clés : tout sera perdu.
        for step in 0..4 {
            if new_keys_at == Some(step) {
                lea.disk.set(&format!("conversation/{id}"), None);
                lea.send(&id, "perdu").await;
            } else {
                zoe.send(&id, "perdu").await;
            }
            settle(&mut [&mut zoe, &mut lea]).await;
        }

        restore(&mut server, &backup, &[&lea, &zoe]);
        lea.sync().await.unwrap();
        for n in 0..messages_before_zoe_returns {
            lea.send(&id, &n.to_string()).await;
        }
        zoe.sync().await.unwrap();
        settle(&mut [&mut lea, &mut zoe]).await;
        they_can_talk(&mut zoe, &mut lea, &id, "Après").await;
        assert_eq!(zoe.texts(&id).len(), 4 + messages_before_zoe_returns);
        they_can_talk(&mut lea, &mut zoe, &id, "Dans l'autre sens").await;
    }
}

#[tokio::test]
async fn the_first_messages_wait_for_the_friend() {
    let server = TestServer::start();
    let mut lea = Phone::new_account(&server, "Léa").await;
    let mut zoe = Phone::new_account(&server, "Zoé").await;
    let id = befriend(&mut lea, &mut zoe).await;
    zoe.send(&id, "coucou").await;
    zoe.send(&id, "c'est Zoé").await;
    lea.reopen().await;
    lea.sync().await.unwrap();
    assert_eq!(lea.texts(&id), ["< coucou", "< c'est Zoé"]);
    they_can_talk(&mut lea, &mut zoe, &id, "Ensemble").await;
}

#[tokio::test]
async fn refused_messages_stay_visible() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    lea.write(&id, "trop tard").await;
    lea.write(&id, "vraiment").await;
    zoe.app.remove_friend(&id).await.unwrap();
    assert!(!zoe.disk.records().contains_key(&format!("conversation/{id}")));
    lea.sync().await.unwrap();
    let refused = ["> trop tard (refusé)", "> vraiment (refusé)"];
    assert_eq!(lea.texts(&id)[2..], refused);
    assert_eq!(lea.app.conversations()[0].status, Status::Removed);
    assert!(matches!(lea.app.compose(&id, "allô ?".into()).await, Err(Error::NotFriends)));

    lea.reopen().await;
    lea.sync().await.unwrap();
    lea.load(&id).await.unwrap();
    assert_eq!(lea.texts(&id)[2..], refused);
    for left in [1, 0] {
        let message = lea.screen[&id].last().unwrap().id;
        lea.app.discard(&id, &message).await.unwrap();
        lea.load(&id).await.unwrap();
        assert_eq!(lea.texts(&id).len(), 2 + left);
    }
    assert_eq!(text(lea.app.conversations()[0].last.as_ref().unwrap()), "< Avant, oui");
    assert_eq!(count(&server, "kind = 'message'"), 2);

    // Zoé retirée puis revenue : tout repart.
    befriend(&mut lea, &mut zoe).await;
    settle(&mut [&mut lea, &mut zoe]).await;
    lea.send(&id, "te revoilà").await;
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id), ["< te revoilà"], "elle avait tout effacé");
}

#[tokio::test]
async fn a_message_still_waiting_is_not_discarded() {
    let server = TestServer::start();
    let (mut lea, _, id) = friends(&server).await;
    lea.write(&id, "attends").await;
    let message = lea.screen[&id][0].id;
    lea.app.discard(&id, &message).await.unwrap();
    lea.sync().await.unwrap();
    assert_eq!(lea.texts(&id), ["> attends"]);
}

#[tokio::test]
async fn a_new_device_after_the_friendship() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    zoe.app.remove_friend(&id).await.unwrap();
    let mut new = lea.second(&server).await;
    new.sync().await.unwrap();
    assert_eq!(new.texts(&id), lea.texts(&id));
    assert_eq!(new.app.conversations()[0].status, Status::Removed);
    new.reopen().await;
    new.sync().await.unwrap();
}

#[tokio::test]
async fn keys_are_renewed() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Au début").await;
    let changes = || count(&server, "kind = 'change'");
    let before = changes();
    let database = server.database();
    let last_of_lea: i64 = database
        .query_row(
            "SELECT max(seq) FROM entries WHERE kind != 'message' AND account_id = ?1",
            [lea.account().to_string()],
            |row| row.get(0),
        )
        .unwrap();
    let last_seq = || -> i64 {
        database.query_row("SELECT last_seq FROM conversations", [], |row| row.get(0)).unwrap()
    };
    while last_seq() < last_of_lea + 50 {
        assert_eq!(changes(), before);
        lea.send(&id, "encore").await;
    }
    assert_eq!(changes(), before);
    lea.send(&id, "avec de nouvelles clés").await;
    assert_eq!(changes(), before + 1);
    they_can_talk(&mut lea, &mut zoe, &id, "Toujours").await;
}

#[tokio::test]
async fn a_new_password_keeps_waiting_messages() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    lea.link.cut(is_message, false);
    lea.write(&id, "bientôt").await;
    lea.sync().await.unwrap_err();
    lea.link.repair();

    let code = lea.app.account().unwrap().unconfirmed_code.as_ref().unwrap().reveal();
    let account = lea.account().to_string();
    lea.app.recover(&account, &code, NEW_PASSWORD, "Chrome").await.unwrap();
    lea.sync().await.unwrap();
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id).last().unwrap(), "< bientôt");
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
}

// L'ancienne connexion n'a pas pu être fermée : ses clés ne servent plus pour autant.
#[tokio::test]
async fn a_new_password_means_new_keys() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    let code = lea.app.account().unwrap().unconfirmed_code.as_ref().unwrap().reveal();
    let account = lea.account().to_string();
    lea.link.cut(|request| request.method == Method::Delete, false);
    lea.app.recover(&account, &code, NEW_PASSWORD, "Chrome").await.unwrap();
    let by_zoe = format!("kind = 'change' AND account_id = '{}'", zoe.account());
    let before = count(&server, &by_zoe);
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
    assert_eq!(count(&server, &by_zoe), before, "Zoé a suivi sans rien refaire");
}

#[tokio::test]
async fn another_account_starts_from_nothing() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    let max = Phone::new_account(&server, "Max").await;
    let code = max.app.account().unwrap().unconfirmed_code.as_ref().unwrap().reveal();
    let account = max.account().to_string();
    lea.app.recover(&account, &code, NEW_PASSWORD, "Chrome").await.unwrap();
    assert!(lea.app.conversations().is_empty());
    assert!(!lea.disk.records().contains_key(&format!("conversation/{id}")));
    lea.sync().await.unwrap();
    assert!(matches!(lea.app.compose(&id, "allô ?".into()).await, Err(Error::NotFriends)));
}

#[tokio::test]
async fn a_reaction_reaches_every_device() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = lea.second(&server).await;
    lea.send(&id, "un").await;
    settle(&mut [&mut lea, &mut tablet, &mut zoe]).await;
    let first = zoe.find(&id, "un");

    zoe.react(&id, first, Some("👍")).await;
    assert_eq!(zoe.texts(&id), ["< un >👍"], "sans attendre l'envoi");
    zoe.sync().await.unwrap();
    settle(&mut [&mut tablet, &mut lea]).await;
    tablet.react(&id, first, Some("🎉")).await;
    settle(&mut [&mut tablet, &mut lea, &mut zoe]).await;
    for phone in [&lea, &tablet] {
        assert_eq!(phone.texts(&id), ["> un >🎉 <👍"]);
        assert_eq!(phone.app.conversations()[0].unread, 0);
    }

    zoe.react(&id, first, Some("😂")).await;
    lea.react(&id, first, None).await;
    settle(&mut [&mut lea, &mut tablet, &mut zoe]).await;
    for phone in [&mut lea, &mut tablet] {
        assert_eq!(phone.texts(&id), ["> un <😂"], "à l'écran");
        phone.load(&id).await.unwrap();
        assert_eq!(phone.texts(&id), ["> un <😂"], "relu");
    }
    assert_eq!(zoe.texts(&id), ["< un >😂"]);
    assert_eq!(lea.app.react(&id, &first, Some("bof")).await, Err(Error::InvalidMessage));
}

#[tokio::test]
async fn a_reply_finds_its_message() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "On mange quoi ?").await;
    zoe.sync().await.unwrap();
    let question = zoe.find(&id, "On mange quoi ?");
    zoe.reply(&id, "Des pâtes", Some(question)).await;
    zoe.sync().await.unwrap();
    lea.sync().await.unwrap();
    for phone in [&mut lea, &mut zoe] {
        for step in ["à l'écran", "relu"] {
            let answer = phone.screen[&id].last().unwrap();
            assert!(answer.reply_to == Some(question), "{step}");
            phone.load(&id).await.unwrap();
        }
    }

    // Modifier une réponse n'oublie pas à quoi elle répond.
    let answer = zoe.find(&id, "Des pâtes");
    zoe.app.edit(&id, &answer, "Des crêpes", Some(question)).await.unwrap();
    settle(&mut [&mut zoe, &mut lea]).await;
    lea.load(&id).await.unwrap();
    assert_eq!(lea.texts(&id)[1], "< Des crêpes (modifié)");
    assert!(lea.screen[&id][1].reply_to == Some(question));

    let mut wanted = vec![question, MessageId::random(), answer];
    let found = lea.app.find(&id, &wanted).await.unwrap();
    let texts: Vec<_> = found.iter().map(text).collect();
    assert_eq!(texts, ["> On mange quoi ?", "< Des crêpes (modifié)"]);
    wanted.resize(120, question);
    assert_eq!(lea.app.find(&id, &wanted).await.unwrap().len(), 2, "chacun une fois");
    assert_eq!(lea.app.find(&id, &[]).await.unwrap().len(), 0);
}

#[tokio::test]
async fn an_edit_shows_everywhere() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = lea.second(&server).await;
    lea.send(&id, "à demian").await;
    settle(&mut [&mut lea, &mut tablet, &mut zoe]).await;
    let first = lea.find(&id, "à demian");
    lea.edit(&id, first, "à demain").await;
    let last = |phone: &Phone| text(phone.app.conversations()[0].last.as_ref().unwrap());
    assert_eq!(last(&lea), "> à demain (modifié)", "sans attendre l'envoi");
    settle(&mut [&mut lea, &mut tablet, &mut zoe]).await;
    for (phone, expected) in [
        (&mut lea, "> à demain (modifié)"),
        (&mut tablet, "> à demain (modifié)"),
        (&mut zoe, "< à demain (modifié)"),
    ] {
        assert_eq!(
            (phone.texts(&id), last(phone)),
            (vec![expected.to_owned()], expected.to_owned())
        );
        phone.load(&id).await.unwrap();
        assert_eq!(phone.texts(&id), [expected]);
    }

    // Une app trafiquée : personne ne change ce que l'autre a écrit.
    let forged = Change { message: first, from_me: false, what: Changed::Deleted };
    lea.change(&id, &forged);
    assert_eq!(lea.texts(&id), ["> à demain (modifié)"]);
    zoe.app.delete_for_all(&id, &first).await.unwrap();
    settle(&mut [&mut zoe, &mut lea]).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
    assert_eq!(lea.texts(&id)[0], "> à demain (modifié)");
}

#[tokio::test]
async fn a_deleted_message_is_gone_everywhere() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = zoe.second(&server).await;
    lea.send(&id, "un secret").await;
    settle(&mut [&mut lea, &mut tablet, &mut zoe]).await;
    let first = lea.find(&id, "un secret");
    zoe.react(&id, first, Some("😮")).await;
    settle(&mut [&mut zoe, &mut lea]).await;
    lea.delete(&id, first).await;
    settle(&mut [&mut lea, &mut tablet, &mut zoe]).await;
    for phone in [&mut zoe, &mut tablet] {
        for step in ["à l'écran", "relu"] {
            assert_eq!(phone.texts(&id), ["< [supprimé]"], "{step}");
            phone.load(&id).await.unwrap();
        }
        assert_eq!(text(phone.app.conversations()[0].last.as_ref().unwrap()), "< [supprimé]");
    }
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
}

#[tokio::test]
async fn changes_made_offline_leave_in_order() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "un").await;
    lea.send(&id, "deux").await;
    zoe.send(&id, "trois").await;
    lea.sync().await.unwrap();
    lea.link.cut(everything, false);
    let [first, second, third] = ["un", "deux", "trois"].map(|text| lea.find(&id, text));
    lea.write(&id, "quatre").await;
    lea.edit(&id, first, "un !").await;
    lea.react(&id, third, Some("👍")).await;
    lea.delete(&id, second).await;
    lea.write(&id, "cinq").await;
    let last = text(lea.app.conversations()[0].last.as_ref().unwrap());
    assert_eq!(last, "> cinq (en attente)");

    // L'app se ferme et se rouvre : rien n'est oublié, et relire le montre aussi.
    lea.reopen().await;
    lea.link.repair();
    lea.link.cut(is_message, false);
    lea.sync().await.unwrap_err();
    lea.load(&id).await.unwrap();
    let mut expected =
        ["> un ! (modifié)", "> [supprimé]", "< trois >👍"].map(str::to_owned).to_vec();
    expected.extend(["> quatre (en attente)", "> cinq (en attente)"].map(str::to_owned));
    assert_eq!(lea.texts(&id), expected);

    lea.link.repair();
    settle(&mut [&mut lea, &mut zoe]).await;
    for text in &mut expected {
        *text = text.replace(" (en attente)", "");
    }
    assert_eq!(lea.texts(&id), expected);
    assert_eq!(zoe.texts(&id), seen_by_the_other(&expected));
}

#[tokio::test]
async fn a_change_to_a_deleted_message_blocks_nothing() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = zoe.second(&server).await;
    lea.send(&id, "un").await;
    zoe.send(&id, "deux").await;
    settle(&mut [&mut lea, &mut tablet, &mut zoe]).await;
    let (first, second) = (zoe.find(&id, "un"), zoe.find(&id, "deux"));
    zoe.link.cut(everything, false);
    zoe.react(&id, first, Some("👍")).await;
    zoe.edit(&id, second, "deux !").await;
    zoe.write(&id, "trois").await;
    lea.delete(&id, first).await;
    tablet.delete(&id, second).await;
    settle(&mut [&mut lea, &mut tablet]).await;

    zoe.link.repair();
    settle(&mut [&mut zoe, &mut lea]).await;
    assert_eq!(zoe.texts(&id), ["< [supprimé]", "> [supprimé]", "> trois"]);
    assert_eq!(lea.texts(&id), ["> [supprimé]", "< [supprimé]", "< trois"]);
}

#[tokio::test]
async fn changes_refused_after_the_friendship_are_undone() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "un").await;
    zoe.sync().await.unwrap();
    let first = zoe.find(&id, "un");
    zoe.link.cut(everything, false);
    zoe.react(&id, first, Some("👍")).await;
    lea.app.remove_friend(&id).await.unwrap();
    zoe.link.repair();
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id), ["< un"]);
    let refused = zoe.app.react(&id, &first, Some("👍")).await;
    assert_eq!(refused, Err(Error::NotFriends));
}

#[tokio::test]
async fn a_device_off_for_two_months_sees_the_final_text() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "un").await;
    lea.send(&id, "deux").await;
    zoe.sync().await.unwrap();
    let (first, second) = (lea.find(&id, "un"), lea.find(&id, "deux"));
    lea.edit(&id, first, "un !").await;
    lea.edit(&id, first, "un !!").await;
    lea.react(&id, second, Some("👍")).await;
    lea.sync().await.unwrap();
    server.clock.advance(61 * DAY);
    server.cleanup().await;
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id), ["< un !! (modifié)", "< deux <👍"]);
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
}

#[tokio::test]
async fn a_message_edited_before_being_read_is_read_once() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    for n in 0..30 {
        lea.send(&id, &n.to_string()).await;
        if n % 3 == 0 {
            let written = lea.find(&id, &n.to_string());
            lea.edit(&id, written, &format!("{n} !")).await;
        }
    }
    lea.sync().await.unwrap();
    zoe.link.sent();
    zoe.sync().await.unwrap();
    let expected = (0..30).map(|n| match n % 3 {
        0 => format!("< {n} ! (modifié)"),
        _ => format!("< {n}"),
    });
    assert_eq!(zoe.texts(&id)[2..], expected.collect::<Vec<_>>());
    let entered = zoe.link.sent().iter().filter(|sent| sent.path.ends_with("/group")).count();
    assert_eq!(entered, 0, "ses clés suivent toujours");
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
}

#[tokio::test]
async fn erasing_on_one_device_erases_on_the_other() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = zoe.second(&server).await;
    lea.send(&id, "un").await;
    lea.send(&id, "deux").await;
    settle(&mut [&mut lea, &mut tablet, &mut zoe]).await;
    lea.send(&id, "trois").await;
    zoe.sync().await.unwrap();
    // La tablette n'a pas encore reçu « trois » : elle ne doit jamais le montrer.
    let (first, third) = (zoe.find(&id, "un"), zoe.find(&id, "trois"));
    zoe.app.delete_for_me(&id, &first).await.unwrap();
    zoe.app.delete_for_me(&id, &third).await.unwrap();
    settle(&mut [&mut tablet, &mut zoe, &mut lea]).await;
    for phone in [&zoe, &tablet] {
        assert_eq!(phone.texts(&id), ["< deux"]);
        assert_eq!(text(phone.app.conversations()[0].last.as_ref().unwrap()), "< deux");
    }
    assert_eq!(lea.texts(&id), ["> un", "> deux", "> trois"]);
    assert_eq!(zoe.app.delete_for_me(&id, &first).await, Ok(()), "déjà fait");
    zoe.send(&id, "quatre").await;
    settle(&mut [&mut lea, &mut tablet]).await;
    assert_eq!(tablet.texts(&id), ["< deux", "> quatre"]);
    assert_eq!(lea.texts(&id)[3], "< quatre");
}

#[tokio::test]
async fn a_message_changed_before_leaving() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.link.cut(everything, false);
    lea.write(&id, "un").await;
    lea.write(&id, "deux").await;
    let (first, second) = (lea.find(&id, "un"), lea.find(&id, "deux"));
    lea.edit(&id, first, "un !").await;
    lea.delete(&id, second).await;
    let pending = ["> un ! (modifié) (en attente)", "> [supprimé] (en attente)"];
    assert_eq!(lea.texts(&id), pending);

    // Rouvrir la discussion les montre pareil. L'historique, lui, vient du serveur.
    lea.link.cut(is_message, false);
    lea.load(&id).await.unwrap();
    assert_eq!(lea.texts(&id), pending);

    lea.link.repair();
    settle(&mut [&mut lea, &mut zoe]).await;
    assert_eq!(lea.texts(&id), ["> un ! (modifié)", "> [supprimé]"]);
    assert_eq!(zoe.texts(&id), ["< un ! (modifié)", "< [supprimé]"]);
}

// Un serveur malveillant range les copies où il veut.
#[tokio::test]
async fn a_copy_moved_to_another_message_is_unreadable() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "un").await;
    lea.send(&id, "deux").await;
    zoe.sync().await.unwrap();
    let (first, second) = (zoe.find(&id, "un"), zoe.find(&id, "deux"));
    lea.edit(&id, first, "un !").await;
    lea.sync().await.unwrap();
    zoe.react(&id, second, Some("👍")).await;
    zoe.sync().await.unwrap();
    let seq = |phone: &Phone, place: usize| phone.screen[&id][place].seq.unwrap().cast_signed();
    let (first, second) = (seq(&zoe, 0), seq(&zoe, 1));
    let database = server.database();
    for sql in [
        // La réaction devient ce que Léa a écrit, attribué à elle.
        "UPDATE reactions SET content = (SELECT content FROM copies
         WHERE seq = ?1 AND account_id = reactions.account_id) WHERE seq = ?2",
        // La modification du premier message prend la place du second.
        "UPDATE copies SET content = (SELECT content FROM copies AS moved
         WHERE seq = ?1 AND moved.account_id = copies.account_id) WHERE seq = ?2",
    ] {
        assert_eq!(database.execute(sql, [first, second]).unwrap(), 2);
    }
    for phone in [&mut lea, &mut zoe] {
        phone.load(&id).await.unwrap();
    }
    assert_eq!(lea.texts(&id), ["> un ! (modifié)", "> [illisible]"]);
    assert_eq!(zoe.texts(&id), ["< un ! (modifié)", "< [illisible]"]);
}

/// Un hasard rejouable.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % sides as u64).unwrap()
    }
}

/// `STORMS` et `FIRST_STORM` choisissent combien de tirages, et le premier.
#[test]
fn nothing_is_lost_in_a_storm() {
    let setting = |name, default| std::env::var(name).map_or(default, |n| n.parse().unwrap());
    let (storms, first): (u64, u64) = (setting("STORMS", 30), setting("FIRST_STORM", 1));
    let next = AtomicU64::new(first);
    let changed = [const { AtomicUsize::new(0) }; 3];
    std::thread::scope(|threads| {
        for _ in 0..4 {
            threads.spawn(|| {
                let runtime = Builder::new_current_thread().enable_all().build().unwrap();
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= first + storms {
                        break;
                    }
                    for (total, times) in changed.iter().zip(runtime.block_on(storm(seed))) {
                        total.fetch_add(times, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    let changed = changed.map(AtomicUsize::into_inner);
    assert!(changed.iter().all(|times| *times > 0), "rien n'a été changé : {changed:?}");
}

/// Rend combien de messages finissent modifiés, supprimés, et avec une réaction.
async fn storm(seed: u64) -> [usize; 3] {
    let server = TestServer::start();
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let (lea, zoe, id) = friends(&server).await;
    let (tablet, computer) = (lea.second(&server).await, zoe.second(&server).await);
    let mut phones = [lea, zoe, tablet, computer];
    let accounts = phones.each_ref().map(Phone::account);
    let key = format!("conversation/{id}");
    let (mut written, mut maybe_lost) = (Vec::new(), BTreeSet::new());

    for step in 0..300 {
        server.clock.advance(1);
        let index = dice.roll(4);
        let phone = &mut phones[index];
        if phone.app.account().is_none() {
            // Déconnecté depuis un autre appareil : ce qui attendait est effacé.
            maybe_lost.append(&mut phone.waiting);
            phone.disk.refuse_writes(false);
            phone.link.repair();
            phone.login(accounts[index]).await;
            phone.screen.clear();
            continue;
        }
        match dice.roll(40) {
            0..11 => {
                let text = format!("{step} de {index}");
                if let Ok(message) = phone.app.compose(&id, text.as_str().into()).await {
                    written.push(message.id);
                    phone.show(&id, message);
                }
            }
            11..16 => change_something(phone, &id, &mut dice, &format!("{step} de {index}")).await,
            16..25 => drop(phone.sync().await),
            25..30 => {
                let [first, .., last] = &mut phones;
                let _ = tokio::join!(first.sync(), last.sync());
            }
            30..32 => phone.link.cut([everything, is_message, is_change][dice.roll(3)], false),
            32..34 => phone.link.cut([everything, is_message, is_change][dice.roll(3)], true),
            34..36 => phone.reopen().await,
            36..38 => phone.disk.refuse_writes(dice.roll(2) == 0),
            38 => {
                maybe_lost.append(&mut phone.waiting);
                phone.disk.set(&key, None);
            }
            _ => {
                let other = (index + 2) % 4;
                phones[index].link.repair();
                let listed = phones[index].app.devices().await;
                let mine = phones[other].app.account().map(|state| state.account_id);
                if let (Ok(listed), Some(_), 2) =
                    (&listed, mine, listed.as_ref().map_or(0, Vec::len))
                {
                    phones[index].app.disconnect(&listed[1].id.to_string()).await.unwrap();
                }
            }
        }
        for phone in &phones {
            if dice.roll(6) == 0 {
                phone.link.repair();
                phone.disk.refuse_writes(false);
            }
        }
    }

    for (phone, account) in phones.iter_mut().zip(accounts) {
        phone.link.repair();
        phone.disk.refuse_writes(false);
        if phone.sync().await == Err(Error::SessionRevoked) {
            maybe_lost.append(&mut phone.waiting);
            phone.screen.clear();
            phone.login(account).await;
        }
    }
    let [a, b, c, d] = &mut phones;
    settle(&mut [a, b, c, d]).await;
    let mut witness = phones[0].second(&server).await;
    witness.sync().await.unwrap();
    let truth = witness.texts(&id);
    let other_side = seen_by_the_other(&truth);
    for (index, phone) in phones.iter_mut().enumerate() {
        let expected = if index % 2 == 0 { &truth } else { &other_side };
        assert_eq!(&phone.texts(&id), expected, "tirage {seed}, appareil {index}, à l'écran");
        phone.load(&id).await.unwrap();
        assert_eq!(&phone.texts(&id), expected, "tirage {seed}, appareil {index}, relu");
    }
    for message in &written {
        let times = witness.screen[&id].iter().filter(|shown| shown.id == *message).count();
        let lost = times == 0 && maybe_lost.contains(message);
        assert!(times == 1 || lost, "tirage {seed} : « {message} » {times} fois");
    }
    assert!(truth.len() > 30, "tirage {seed} : {} messages", truth.len());
    let changed = |mark: &str| truth.iter().filter(|text| text.contains(mark)).count();
    [changed("(modifié)"), changed("[supprimé]"), changed("👍") + changed("😂")]
}

/// Réagit à un message pris au hasard, le modifie ou le supprime pour tous.
async fn change_something(phone: &mut Phone, id: &ConversationId, dice: &mut Dice, text: &str) {
    let sent = |message: &&Message| message.state == SendState::Sent;
    let messages = phone.screen.get(id).into_iter().flatten().filter(sent);
    let messages: Vec<_> = messages.map(|message| (message.id, message.from_me)).collect();
    if messages.is_empty() {
        return;
    }
    // Plutôt un récent : c'est là que les deux agissent en même temps.
    let place = messages.len() - 1 - dice.roll(messages.len().min(12));
    let (message, mine) = messages[place];
    let (done, what) = match dice.roll(if mine { 6 } else { 3 }) {
        0..3 => {
            let emoji = [Some("👍"), Some("😂"), None][dice.roll(3)];
            let done = phone.app.react(id, &message, emoji).await;
            (done, Changed::Reaction(emoji.map(str::to_owned)))
        }
        3..5 => {
            let done = phone.app.edit(id, &message, text, None).await;
            (done, Changed::Edited(text.to_owned()))
        }
        _ => (phone.app.delete_for_all(id, &message).await, Changed::Deleted),
    };
    if done.is_ok() {
        phone.did(id, message, what);
    }
}
