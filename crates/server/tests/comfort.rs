//! « Lu », « écrit… », messages éphémères, et ce que le serveur garde.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use messagerie_core::{AttachmentKind, Body, CallSignal, Draft, Error, SendState};
use messagerie_proto::{
    ConversationId, MessageId,
    api::{ChangeSettings, Settings},
};
use support::{
    TestServer,
    phone::{Phone, befriend, friends, settle},
};

const HOUR: i64 = 3_600;
const DAY: i64 = 24 * HOUR;
const NOTHING: [&str; 0] = [];

impl Phone {
    async fn read(&mut self, id: &ConversationId) {
        self.app.mark_read(id).await.unwrap();
    }

    /// Les textes que l'ami a lus, d'après cet appareil.
    async fn seen(&mut self, id: &ConversationId) -> Option<Vec<String>> {
        self.sync().await.unwrap();
        let conversations = self.app.conversations();
        let shown = conversations.iter().find(|shown| shown.id == *id).unwrap();
        let read = shown.friend_read?;
        let mine = self.screen[id].iter().filter(|message| message.from_me);
        let mine = mine.filter(|message| message.seq.is_some_and(|seq| seq <= read));
        Some(mine.map(|message| body(&message.body)).collect())
    }

    async fn show_presence(&mut self, presence: bool) {
        let change = ChangeSettings { presence: Some(presence), keep: None };
        self.app.change_settings(change).await.unwrap();
    }

    async fn keep(&mut self, keep: Option<u32>) {
        let change = ChangeSettings { presence: None, keep: Some(keep.unwrap_or(0)) };
        self.app.change_settings(change).await.unwrap();
    }

    async fn vanish_after(&mut self, id: &ConversationId, lasts: Option<u32>) {
        let message = self.app.set_timer(id, lasts).await.unwrap();
        self.show(id, message);
        self.sync().await.unwrap();
    }

    fn lasts(&self, id: &ConversationId) -> Option<u32> {
        self.app.conversations().iter().find(|shown| shown.id == *id).unwrap().lasts
    }

    /// Ce que l'historique contient encore, relu depuis le serveur.
    async fn left(&mut self, id: &ConversationId) -> Vec<String> {
        self.sync().await.unwrap();
        self.load(id).await.unwrap();
        self.bodies(id)
    }

    fn bodies(&self, id: &ConversationId) -> Vec<String> {
        self.screen.get(id).into_iter().flatten().map(|message| body(&message.body)).collect()
    }

    async fn hears_typing(&mut self) -> bool {
        let heard = self.app.signals().await.unwrap();
        heard.iter().any(|heard| heard.signal == CallSignal::Typing && !heard.from_me)
    }
}

fn body(body: &Body) -> String {
    match body {
        Body::Text { text, .. } => text.clone(),
        Body::Timer { lasts: Some(lasts) } => format!("[{lasts} s]"),
        Body::Timer { lasts: None } => "[jamais]".to_owned(),
        _ => "[autre]".to_owned(),
    }
}

async fn later(server: &TestServer, seconds: i64) {
    server.clock.advance(seconds);
    server.release().await;
    server.cleanup().await;
}

fn count(server: &TestServer, sql: &str) -> i64 {
    server.database().query_row(sql, [], |row| row.get(0)).unwrap()
}

#[tokio::test]
async fn the_friend_sees_what_was_read() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "un").await;
    zoe.sync().await.unwrap();
    assert_eq!(lea.seen(&id).await.unwrap(), NOTHING);
    zoe.read(&id).await;
    assert_eq!(lea.seen(&id).await.unwrap(), ["un"]);
    lea.send(&id, "deux").await;
    assert_eq!(lea.seen(&id).await.unwrap(), ["un"]);

    // L'ami retiré ne dit plus rien.
    zoe.app.remove_friend(&id).await.unwrap();
    assert_eq!(lea.seen(&id).await, None);
}

#[tokio::test]
async fn hiding_what_is_read_works_both_ways_and_is_never_revealed_later() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    assert_eq!(zoe.app.settings().await.unwrap(), Settings { presence: true, keep: None });
    lea.send(&id, "un").await;
    zoe.sync().await.unwrap();
    zoe.read(&id).await;
    zoe.show_presence(false).await;
    assert!(!zoe.second(&server).await.app.settings().await.unwrap().presence);
    assert_eq!(lea.seen(&id).await, None);
    assert_eq!(zoe.seen(&id).await, None);

    lea.send(&id, "deux").await;
    zoe.sync().await.unwrap();
    zoe.read(&id).await;
    zoe.show_presence(true).await;
    assert_eq!(lea.seen(&id).await.unwrap(), ["un"]);
    lea.send(&id, "trois").await;
    zoe.sync().await.unwrap();
    zoe.read(&id).await;
    assert_eq!(lea.seen(&id).await.unwrap(), ["un", "deux", "trois"]);
}

#[tokio::test]
async fn typing_is_heard_for_a_few_seconds() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.app.typing(&id).await.unwrap();
    assert!(zoe.hears_typing().await);
    assert!(!zoe.hears_typing().await);
    lea.app.typing(&id).await.unwrap();
    server.clock.advance(6);
    assert!(!zoe.hears_typing().await);

    for hidden in [true, false] {
        // Peu importe lequel des deux a coupé.
        let phone = if hidden { &mut lea } else { &mut zoe };
        phone.show_presence(false).await;
        lea.app.typing(&id).await.unwrap();
        assert!(!zoe.hears_typing().await);
        if hidden {
            lea.show_presence(true).await;
        }
    }
}

#[tokio::test]
async fn typing_a_lot_does_not_push_a_call_out() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let call = MessageId::random();
    lea.app.signal(&id, &call, CallSignal::End).await.unwrap();
    for _ in 0..150 {
        lea.app.typing(&id).await.ok();
    }
    // Ni l'un ni l'autre n'empêche d'appeler.
    lea.app.signal(&id, &call, CallSignal::Busy).await.unwrap();
    let heard: Vec<_> =
        zoe.app.signals().await.unwrap().into_iter().map(|one| one.signal).collect();
    assert_eq!(heard, [CallSignal::End, CallSignal::Typing, CallSignal::Busy]);
}

#[tokio::test]
async fn a_vanishing_message_waits_to_be_read() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "avant").await;
    lea.vanish_after(&id, Some(86_400)).await;
    lea.send(&id, "secret").await;
    assert_eq!(lea.screen[&id].last().unwrap().lasts, Some(86_400));

    later(&server, 8 * DAY).await;
    assert_eq!(lea.left(&id).await, ["avant", "[86400 s]"], "parti depuis plus d'un jour");
    zoe.sync().await.unwrap();
    assert_eq!(zoe.lasts(&id), Some(86_400));
    assert_eq!(zoe.left(&id).await, ["avant", "[86400 s]", "secret"]);
    assert_eq!(zoe.screen[&id].last().unwrap().lasts, Some(86_400));
    zoe.read(&id).await;
    later(&server, DAY - 1).await;
    assert_eq!(zoe.left(&id).await.len(), 3);
    later(&server, 1).await;
    // L'écran l'apprend sans rien demander.
    zoe.sync().await.unwrap();
    assert_eq!(zoe.bodies(&id), ["avant", "[86400 s]"]);
    assert_eq!(
        count(&server, "SELECT count(*) FROM entries WHERE mls IS NOT NULL AND lasts > 0"),
        0
    );
}

#[tokio::test]
async fn reading_again_does_not_buy_time() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.vanish_after(&id, Some(3_600)).await;
    let content = b"une photo";
    let transfers = lea.app.transfers(lea.link.clone()).unwrap();
    let mut upload = transfers.start(&id, content.len() as u64).await.unwrap();
    transfers.push(&mut upload, content).await.unwrap();
    let file = upload.finish("photo.jpg", AttachmentKind::File).unwrap();
    lea.app.compose(&id, Draft { file: Some(file), ..Draft::from("") }).await.unwrap();
    settle(&mut [&mut lea, &mut zoe]).await;
    zoe.read(&id).await;
    later(&server, HOUR / 2).await;
    lea.send(&id, "ensuite").await;
    zoe.sync().await.unwrap();
    zoe.read(&id).await;
    assert_eq!(count(&server, "SELECT count(*) FROM files"), 1);
    later(&server, HOUR / 2).await;
    assert_eq!(zoe.left(&id).await, ["[3600 s]", "ensuite"]);
    assert_eq!(count(&server, "SELECT count(*) FROM files"), 0);
}

#[tokio::test]
async fn either_friend_changes_the_timer_for_what_follows() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.vanish_after(&id, Some(3_600)).await;
    zoe.sync().await.unwrap();
    zoe.send(&id, "court").await;
    zoe.vanish_after(&id, None).await;
    zoe.send(&id, "long").await;
    settle(&mut [&mut lea, &mut zoe]).await;
    lea.read(&id).await;
    assert_eq!((lea.lasts(&id), zoe.lasts(&id)), (None, None));
    later(&server, HOUR).await;
    for phone in [&mut lea, &mut zoe] {
        assert_eq!(phone.left(&id).await, ["[3600 s]", "[jamais]", "long"]);
    }
    assert_eq!(lea.app.set_timer(&id, Some(0)).await.err(), Some(Error::InvalidMessage));
}

#[tokio::test]
async fn a_timer_set_offline_shows_at_once() {
    let server = TestServer::start();
    let (mut lea, _zoe, id) = friends(&server).await;
    lea.link.cut(|_| true, false);
    let message = lea.app.set_timer(&id, Some(3_600)).await.unwrap();
    assert!(message.state == SendState::Pending);
    assert_eq!(lea.lasts(&id), Some(3_600));
    lea.link.repair();
    lea.reopen().await;
    lea.sync().await.unwrap();
    assert_eq!(lea.lasts(&id), Some(3_600));
}

#[tokio::test]
async fn edits_and_reactions_vanish_with_the_message() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.vanish_after(&id, Some(3_600)).await;
    lea.send(&id, "secret").await;
    let message = lea.find(&id, "secret");
    settle(&mut [&mut lea, &mut zoe]).await;
    let mut tablet = zoe.second(&server).await;
    tablet.sync().await.unwrap();
    lea.edit(&id, message, "plus secret").await;
    zoe.react(&id, message, Some("👍")).await;
    settle(&mut [&mut lea, &mut zoe]).await;
    zoe.read(&id).await;
    later(&server, HOUR).await;
    // Cet appareil était éteint : il n'a pas vu passer la modification.
    for phone in [&mut lea, &mut zoe, &mut tablet] {
        assert_eq!(phone.left(&id).await, ["[3600 s]"]);
    }
    let about = "SELECT count(*) FROM entries WHERE mls IS NOT NULL AND about IS NOT NULL";
    assert_eq!(count(&server, about), 0);
    assert_eq!(count(&server, "SELECT count(*) FROM reactions"), 0);
    lea.send(&id, "encore là").await;
    settle(&mut [&mut lea, &mut zoe, &mut tablet]).await;
    assert_eq!(tablet.bodies(&id), ["[3600 s]", "encore là"]);
}

#[tokio::test]
async fn a_scheduled_message_vanishes_too() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.vanish_after(&id, Some(3_600)).await;
    let draft = Draft { at: Some(1_800_000_060), ..Draft::from("plus tard") };
    lea.app.compose(&id, draft).await.unwrap();
    lea.sync().await.unwrap();
    later(&server, 2 * HOUR).await;
    assert_eq!(zoe.left(&id).await, ["[3600 s]", "plus tard"]);
    zoe.read(&id).await;
    later(&server, HOUR).await;
    assert_eq!(zoe.left(&id).await, ["[3600 s]"]);
    assert_eq!(lea.left(&id).await, ["[3600 s]"]);
}

#[tokio::test]
async fn keeping_less_only_concerns_oneself_and_what_was_read() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "ancien").await;
    zoe.sync().await.unwrap();
    zoe.read(&id).await;
    later(&server, 10 * DAY).await;
    lea.send(&id, "pas lu").await;
    zoe.sync().await.unwrap();
    zoe.keep(Some(7 * 86_400)).await;
    assert_eq!(zoe.left(&id).await, ["pas lu"]);
    later(&server, 30 * DAY).await;
    assert_eq!(zoe.left(&id).await, ["pas lu"]);
    zoe.read(&id).await;
    later(&server, 7 * DAY).await;
    assert_eq!(zoe.left(&id).await, NOTHING);
    assert_eq!(lea.left(&id).await, ["ancien", "pas lu"]);

    // Garder toujours arrête tout de suite.
    zoe.send(&id, "gardé").await;
    zoe.keep(None).await;
    later(&server, 30 * DAY).await;
    assert_eq!(zoe.left(&id).await, ["gardé"]);
}

#[tokio::test]
async fn hiding_ones_own_reading_does_not_store_up_the_friends() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.show_presence(false).await;
    lea.send(&id, "un").await;
    zoe.sync().await.unwrap();
    zoe.read(&id).await;
    lea.show_presence(true).await;
    assert_eq!(lea.seen(&id).await.unwrap(), NOTHING);
}

#[tokio::test]
async fn typing_ends_with_the_message() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.app.typing(&id).await.unwrap();
    lea.send(&id, "ok").await;
    assert!(!zoe.hears_typing().await);
}

#[tokio::test]
async fn typing_never_takes_the_place_of_a_call() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let call = MessageId::random();
    // À eux deux, ils remplissent la boîte sans atteindre leur limite.
    for (phone, signals) in [(&mut lea, 60), (&mut zoe, 40)] {
        for _ in 0..signals {
            phone.app.signal(&id, &call, CallSignal::End).await.unwrap();
        }
    }
    lea.app.typing(&id).await.unwrap();
    let heard = zoe.app.signals().await.unwrap();
    assert_eq!(heard.iter().filter(|one| one.signal == CallSignal::End).count(), 60);
}

#[tokio::test]
async fn a_message_left_unread_survives_a_break_up() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.vanish_after(&id, Some(3_600)).await;
    lea.send(&id, "secret").await;
    zoe.sync().await.unwrap();
    lea.app.remove_friend(&id).await.unwrap();
    befriend(&mut lea, &mut zoe).await;
    zoe.sync().await.unwrap();
    zoe.read(&id).await;
    later(&server, HOUR).await;
    assert_eq!(zoe.left(&id).await, ["[3600 s]"]);
}

#[tokio::test]
async fn an_emptied_conversation_keeps_its_place() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    zoe.send(&id, "ancien").await;
    zoe.keep(Some(86_400)).await;
    later(&server, 2 * DAY).await;
    let mut max = Phone::new_account(&server, "Max").await;
    let other = befriend(&mut max, &mut zoe).await;
    zoe.send(&other, "récent").await;
    lea.sync().await.unwrap();
    zoe.sync().await.unwrap();
    let order: Vec<_> = zoe.app.conversations().iter().map(|one| one.id).collect();
    assert!(zoe.app.conversations().iter().any(|one| one.id == id && one.last.is_none()));
    assert_eq!(order, [other, id]);
}

#[tokio::test]
async fn one_setting_does_not_undo_the_other() {
    let server = TestServer::start();
    let (_lea, mut zoe, _) = friends(&server).await;
    let change = ChangeSettings { presence: Some(false), keep: None };
    zoe.app.change_settings(change).await.unwrap();
    let change = ChangeSettings { presence: None, keep: Some(86_400) };
    zoe.app.change_settings(change).await.unwrap();
    let both = Settings { presence: false, keep: Some(86_400) };
    assert_eq!(zoe.app.settings().await.unwrap(), both);
    let change = ChangeSettings { presence: None, keep: Some(0) };
    zoe.app.change_settings(change).await.unwrap();
    assert_eq!(zoe.app.settings().await.unwrap(), Settings { keep: None, ..both });
}
