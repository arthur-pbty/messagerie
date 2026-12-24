//! Les messages programmés : à l'heure, une seule fois, et jamais après avoir été
//! annulés.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use messagerie_core::{
    Attachment, AttachmentKind, Body, Draft, Error, Message, Method, Request, SendState,
};
use messagerie_proto::{ConversationId, MessageId};
use serde_json::{Value, json};
use support::{
    TestServer,
    device::{self, Device, refused},
    phone::{Phone, befriend, friends, settle, they_can_talk},
};

const START: i64 = 1_800_000_000;
const DAY: i64 = 24 * 3_600;

impl Phone {
    /// Sans réseau, comme `write`.
    async fn plan(&mut self, id: &ConversationId, text: &str, after: i64) -> MessageId {
        let draft = Draft { at: Some(START + after), ..text.into() };
        self.app.compose(id, draft).await.unwrap().id
    }

    /// Programme un message, `after` secondes après le début du test.
    async fn schedule(&mut self, id: &ConversationId, text: &str, after: i64) -> MessageId {
        let message = self.plan(id, text, after).await;
        self.sync().await.unwrap();
        message
    }

    async fn reschedule(
        &mut self,
        id: &ConversationId,
        message: &MessageId,
        text: &str,
        at: Option<i64>,
    ) -> Result<(), Error> {
        self.app.reschedule(id, message, Draft { at, ..text.into() }).await
    }

    /// La liste des messages programmés : « 60 bonjour », puis leur état s'il n'est
    /// pas habituel.
    async fn planned(&mut self, id: &ConversationId) -> Vec<String> {
        told(&self.app.scheduled(id).await.unwrap())
    }

    /// De même, pour ceux que le serveur n'a pas.
    async fn kept_here(&mut self, id: &ConversationId) -> Vec<String> {
        told(&self.app.scheduled_here(id).await.unwrap())
    }

    /// Le nombre annoncé dans la liste des discussions.
    fn announced(&self, id: &ConversationId) -> u32 {
        let conversations = self.app.conversations();
        conversations.iter().find(|conversation| conversation.id == *id).unwrap().scheduled
    }

    /// `true` si cet appareil apprend qu'il faut relire cette discussion.
    async fn must_reload(&mut self, id: &ConversationId) -> bool {
        let mut reload = false;
        loop {
            let update = self.app.sync().await.unwrap();
            reload |= update.reload.contains(id);
            if !update.more {
                return reload;
            }
        }
    }
}

const NOTHING: [&str; 0] = [];

fn told(planned: &[Message]) -> Vec<String> {
    assert!(planned.iter().all(|message| message.from_me && message.seq.is_none()));
    let planned = planned.iter().map(|message| {
        let text = match &message.body {
            Body::Text { text, .. } => text.clone(),
            Body::File { file, text } => format!("[{}] {text}", file.name),
            _ => "[illisible]".to_owned(),
        };
        let state = match message.state {
            SendState::Scheduled => "",
            SendState::Pending => " (en attente)",
            SendState::Missed => " (manqué)",
            SendState::Refused => " (refusé)",
            SendState::Lost => " (perdu)",
            SendState::Sent => " (parti)",
        };
        format!("{} {text}{state}", message.at.unwrap() - START)
    });
    planned.collect()
}

fn is_schedule(request: &Request) -> bool {
    request.method == Method::Post && request.path.ends_with("/scheduled")
}

fn rows(server: &TestServer, table: &str) -> i64 {
    let sql = format!("SELECT count(*) FROM {table}");
    server.database().query_row(&sql, [], |row| row.get(0)).unwrap()
}

/// Laisse passer le temps, puis envoie ce qui doit partir.
async fn wait(server: &TestServer, seconds: i64) {
    server.clock.advance(seconds);
    server.release().await;
}

#[tokio::test]
async fn a_scheduled_message_leaves_on_time() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    zoe.app.mark_read(&id).await.unwrap();
    let before = lea.texts(&id);
    let message = lea.schedule(&id, "  bon anniversaire \n", 60).await;
    assert_eq!(lea.planned(&id).await, ["60 bon anniversaire"]);
    assert_eq!((lea.announced(&id), zoe.announced(&id)), (1, 0));
    lea.load(&id).await.unwrap();
    assert_eq!(lea.texts(&id), before, "il a sa place à part");
    let last = lea.app.conversations()[0].last.clone().unwrap();
    assert_ne!(last.id, message);

    // L'app de Léa est fermée.
    wait(&server, 59).await;
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id).len(), 2, "une seconde avant");
    wait(&server, 1).await;
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id).last().unwrap(), "< bon anniversaire");
    let last = zoe.screen[&id].last().unwrap();
    assert_eq!((last.id, last.at), (message, Some(START + 60)));
    assert_eq!(zoe.app.conversations()[0].unread, 1);

    lea.reopen().await;
    lea.sync().await.unwrap();
    assert_eq!(lea.texts(&id).last().unwrap(), "> bon anniversaire");
    assert_eq!(lea.planned(&id).await, NOTHING);
    assert_eq!(lea.announced(&id), 0);
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
    assert_eq!((rows(&server, "scheduled"), rows(&server, "scheduled_copies")), (0, 0));
}

#[tokio::test]
async fn nothing_shows_before_the_hour() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    settle(&mut [&mut lea, &mut zoe]).await;
    let sees = |server: &TestServer, phone: &Phone| -> (u64, u64) {
        let sql =
            "SELECT version, (SELECT last_seq FROM conversations) FROM accounts WHERE id = ?1";
        let account = phone.account().to_string();
        server.database().query_row(sql, [account], |row| Ok((row.get(0)?, row.get(1)?))).unwrap()
    };
    let before = sees(&server, &zoe);
    let message = lea.schedule(&id, "surprise", 60).await;
    lea.reschedule(&id, &message, "grande surprise", Some(START + 90)).await.unwrap();
    let other = lea.schedule(&id, "autre", 60).await;
    lea.app.unschedule(&id, &other).await.unwrap();
    assert_eq!(sees(&server, &zoe), before, "rien n'a réveillé ses appareils");
    zoe.sync().await.unwrap();
    assert_eq!(zoe.planned(&id).await, NOTHING);
    assert_eq!((zoe.announced(&id), zoe.app.conversations()[0].unread), (0, 0));
    // Même en connaissant son numéro.
    zoe.app.unschedule(&id, &message).await.unwrap();
    assert_eq!(lea.planned(&id).await, ["90 grande surprise"]);
}

#[tokio::test]
async fn the_server_was_off_at_the_hour() {
    let mut server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.schedule(&id, "deuxième", 70).await;
    lea.schedule(&id, "premier", 60).await;
    lea.schedule(&id, "demain", DAY).await;
    server.clock.advance(3_600);
    server.restart();
    for phone in [&lea, &zoe] {
        phone.link.connect(server.visitor("203.0.113.1"));
    }
    server.release().await;
    server.release().await;
    settle(&mut [&mut zoe, &mut lea]).await;
    assert_eq!(zoe.texts(&id), ["< premier", "< deuxième"]);
    assert_eq!(lea.texts(&id), ["> premier", "> deuxième"]);
    let at: Vec<_> = zoe.screen[&id].iter().map(|message| message.at).collect();
    assert_eq!(at, [Some(START + 3_600); 2], "l'heure du vrai départ");
    assert_eq!(lea.planned(&id).await, ["86400 demain"]);
}

#[tokio::test]
async fn the_keys_changed_in_between() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.schedule(&id, "depuis longtemps", DAY).await;
    let mut tablet = zoe.second(&server).await;
    settle(&mut [&mut tablet, &mut lea, &mut zoe]).await;
    for number in 0..60 {
        server.clock.advance(1);
        zoe.send(&id, &format!("message {number}")).await;
    }
    lea.sync().await.unwrap();
    let code = lea.app.account().unwrap().unconfirmed_code.as_ref().unwrap().reveal();
    let account = lea.account().to_string();
    lea.app.recover(&account, &code, "quatre chiens courent", "Chrome").await.unwrap();
    they_can_talk(&mut lea, &mut zoe, &id, "Entre-temps").await;

    wait(&server, DAY).await;
    let mut new = zoe.second(&server).await;
    settle(&mut [&mut lea, &mut zoe, &mut tablet, &mut new]).await;
    for phone in [&zoe, &tablet, &new] {
        assert_eq!(phone.texts(&id).last().unwrap(), "< depuis longtemps");
    }
    assert_eq!(lea.texts(&id).last().unwrap(), "> depuis longtemps");
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
}

#[tokio::test]
async fn the_very_first_message_can_be_scheduled() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.link.sent();
    lea.schedule(&id, "bienvenue", 60).await;
    assert!(!lea.link.sent().iter().any(|request| request.path.ends_with("/changes")));
    wait(&server, 60).await;
    settle(&mut [&mut zoe, &mut lea]).await;
    assert_eq!(zoe.texts(&id), ["< bienvenue"]);
    they_can_talk(&mut lea, &mut zoe, &id, "Après").await;
}

#[tokio::test]
async fn changing_and_cancelling_from_another_device() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = lea.second(&server).await;
    settle(&mut [&mut tablet, &mut lea, &mut zoe]).await;
    let first = lea.schedule(&id, "à midi", 60).await;
    let second = lea.schedule(&id, "ce soir", 120).await;
    assert!(tablet.must_reload(&id).await);
    assert_eq!(tablet.planned(&id).await, ["60 à midi", "120 ce soir"]);
    lea.must_reload(&id).await;
    assert!(!lea.must_reload(&id).await);

    tablet.reschedule(&id, &first, "à minuit", Some(START + 180)).await.unwrap();
    assert!(lea.must_reload(&id).await, "le nombre n'a pas changé, mais le texte oui");
    assert_eq!(lea.planned(&id).await, ["120 ce soir", "180 à minuit"]);
    tablet.app.unschedule(&id, &second).await.unwrap();
    tablet.app.unschedule(&id, &second).await.unwrap();
    assert!(lea.must_reload(&id).await);
    assert_eq!(lea.planned(&id).await, ["180 à minuit"]);
    assert_eq!(lea.announced(&id), 1);
    assert_eq!(rows(&server, "scheduled_copies"), 2);

    wait(&server, 120).await;
    settle(&mut [&mut zoe, &mut lea, &mut tablet]).await;
    assert_eq!(zoe.texts(&id), NOTHING, "ni l'ancienne heure, ni l'annulé");
    // « Envoyer maintenant »
    tablet.reschedule(&id, &first, "tout de suite", None).await.unwrap();
    settle(&mut [&mut zoe, &mut lea, &mut tablet]).await;
    assert_eq!(zoe.texts(&id), ["< tout de suite"]);
    for phone in [&mut lea, &mut tablet] {
        assert_eq!(phone.texts(&id), ["> tout de suite"]);
        assert_eq!(phone.planned(&id).await, NOTHING);
    }
}

#[tokio::test]
async fn changed_at_the_last_second() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let message = lea.schedule(&id, "bonjour", 60).await;
    wait(&server, 60).await;
    // Son écran le montre encore dans la liste.
    let changed = lea.reschedule(&id, &message, "bonsoir", Some(START + 120)).await;
    assert_eq!(changed, Err(Error::MessageGone));
    assert_eq!(lea.app.unschedule(&id, &message).await, Err(Error::MessageGone));
    wait(&server, 120).await;
    settle(&mut [&mut zoe, &mut lea]).await;
    assert_eq!(zoe.texts(&id), ["< bonjour"]);
    assert_eq!(lea.texts(&id), ["> bonjour"]);

    let message = lea.schedule(&id, "à demain", 240).await;
    server.clock.advance(60);
    assert_eq!(lea.app.unschedule(&id, &message).await, Ok(()), "l'heure est là, mais pas parti");
    server.release().await;
    let changed = lea.reschedule(&id, &message, "à demain", None).await;
    assert_eq!(changed, Err(Error::MessageGone), "annulé, il ne revient pas");
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id).len(), 1);
}

#[tokio::test]
async fn sent_twice_leaves_once() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = lea.second(&server).await;
    settle(&mut [&mut tablet, &mut lea, &mut zoe]).await;
    // La réponse se perd, puis l'app renvoie le même message.
    lea.link.cut(is_schedule, true);
    let first = lea.plan(&id, "une fois", 60).await;
    let cancelled = lea.plan(&id, "jamais", 60).await;
    assert_eq!(lea.sync().await, Err(Error::Network));
    assert_eq!(lea.planned(&id).await, ["60 une fois", "60 jamais (en attente)"]);
    lea.link.repair();
    lea.link.cut(is_schedule, true);
    assert_eq!(lea.sync().await, Err(Error::Network), "le premier, à nouveau");

    // Entre-temps, la tablette a changé l'un, et l'autre part.
    tablet.sync().await.unwrap();
    tablet.reschedule(&id, &first, "une seule fois", Some(START + 90)).await.unwrap();
    lea.link.repair();
    lea.sync().await.unwrap();
    assert_eq!(lea.planned(&id).await, ["60 jamais", "90 une seule fois"]);
    lea.app.unschedule(&id, &cancelled).await.unwrap();
    wait(&server, 90).await;
    settle(&mut [&mut zoe, &mut lea, &mut tablet]).await;
    assert_eq!(zoe.texts(&id), ["< une seule fois"]);
    assert_eq!(lea.texts(&id), ["> une seule fois"]);
    assert_eq!(tablet.texts(&id), ["> une seule fois"]);
}

// La réponse au dépôt s'est perdue, et la tablette annule avant le nouvel essai.
#[tokio::test]
async fn a_cancelled_message_never_comes_back() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = lea.second(&server).await;
    settle(&mut [&mut tablet, &mut lea, &mut zoe]).await;
    lea.link.cut(is_schedule, true);
    let message = lea.plan(&id, "je t'en veux", 60).await;
    assert_eq!(lea.sync().await, Err(Error::Network));
    tablet.sync().await.unwrap();
    tablet.app.unschedule(&id, &message).await.unwrap();
    server.cleanup().await;
    lea.link.repair();
    lea.sync().await.unwrap();
    assert_eq!(lea.planned(&id).await, NOTHING);
    assert_eq!(lea.announced(&id), 0);

    // Même sans jamais avoir été déposé.
    lea.link.cut(is_schedule, false);
    let message = lea.plan(&id, "je retire", 60).await;
    assert_eq!(lea.sync().await, Err(Error::Network));
    lea.app.unschedule(&id, &message).await.unwrap();
    lea.link.repair();
    lea.link.sent();
    lea.sync().await.unwrap();
    assert!(!lea.link.sent().iter().any(is_schedule), "plus rien à déposer");
    assert_eq!(lea.planned(&id).await, NOTHING);
    wait(&server, 60).await;
    settle(&mut [&mut zoe, &mut lea]).await;
    assert_eq!(zoe.texts(&id), NOTHING);

    // Son numéro ne reste pas pour toujours.
    server.clock.advance(184 * DAY);
    server.cleanup().await;
    assert_eq!(rows(&server, "scheduled"), 0);
}

#[tokio::test]
async fn changing_one_that_never_reached_the_server() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.link.cut(is_schedule, false);
    let message = lea.plan(&id, "brouillon", 60).await;
    assert_eq!(lea.sync().await, Err(Error::Network));
    let changed = lea.reschedule(&id, &message, "propre", Some(START + 90)).await;
    assert_eq!(changed, Err(Error::Network));
    assert_eq!(lea.planned(&id).await, ["60 brouillon (en attente)"], "rien n'est promis");
    lea.link.repair();
    lea.reschedule(&id, &message, "propre", Some(START + 90)).await.unwrap();
    lea.sync().await.unwrap();
    assert_eq!(lea.planned(&id).await, ["90 propre"]);
    assert_eq!(lea.announced(&id), 1);

    // La réponse au dépôt s'est perdue, et il est parti depuis.
    lea.link.cut(is_schedule, true);
    let message = lea.plan(&id, "déjà loin", 60).await;
    assert_eq!(lea.sync().await, Err(Error::Network));
    wait(&server, 60).await;
    lea.link.repair();
    let changed = lea.reschedule(&id, &message, "trop tard", Some(START + 90)).await;
    assert_eq!(changed, Err(Error::MessageGone));
    settle(&mut [&mut zoe, &mut lea]).await;
    assert_eq!(zoe.texts(&id), ["< déjà loin"]);
}

#[tokio::test]
async fn no_longer_friends_at_the_hour() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    they_can_talk(&mut lea, &mut zoe, &id, "Avant").await;
    let mut tablet = lea.second(&server).await;
    tablet.sync().await.unwrap();
    let message = lea.schedule(&id, "à bientôt", 60).await;
    let other = lea.schedule(&id, "pour rien", 60).await;
    lea.link.cut(is_schedule, false);
    let late = lea.plan(&id, "écrit hors ligne", 60).await;
    zoe.app.remove_friend(&id).await.unwrap();
    lea.link.repair();
    lea.sync().await.unwrap();
    assert_eq!(
        lea.planned(&id).await,
        ["60 à bientôt", "60 pour rien", "60 écrit hors ligne (manqué)"]
    );
    assert_eq!(lea.texts(&id).len(), 2, "rien de plus dans la discussion");
    tablet.sync().await.unwrap();
    wait(&server, 60).await;
    assert!(tablet.must_reload(&id).await);
    assert_eq!(tablet.planned(&id).await, ["60 à bientôt (manqué)", "60 pour rien (manqué)"]);
    let changed = lea.reschedule(&id, &message, "à bientôt", Some(START + 120)).await;
    assert_eq!(changed, Err(Error::NotFriends));
    lea.app.unschedule(&id, &other).await.unwrap();
    lea.app.unschedule(&id, &late).await.unwrap();
    lea.sync().await.unwrap();
    assert_eq!(lea.announced(&id), 1);

    // Redevenir amis ne le fait pas partir.
    befriend(&mut lea, &mut zoe).await;
    wait(&server, 60).await;
    settle(&mut [&mut lea, &mut zoe]).await;
    assert_eq!(zoe.texts(&id), NOTHING);
    assert_eq!(lea.planned(&id).await, ["60 à bientôt (manqué)"]);
    lea.reschedule(&id, &message, "me revoilà", Some(START + 180)).await.unwrap();
    assert_eq!(lea.planned(&id).await, ["180 me revoilà"]);
    wait(&server, 60).await;
    settle(&mut [&mut lea, &mut zoe]).await;
    assert_eq!(zoe.texts(&id), ["< me revoilà"]);
}

/// Envoie `content` au serveur, sans encore de message.
async fn upload(phone: &Phone, id: &ConversationId, content: &[u8]) -> Attachment {
    let transfers = phone.app.transfers(phone.link.clone()).unwrap();
    let mut upload = transfers.start(id, content.len() as u64).await.unwrap();
    transfers.push(&mut upload, content).await.unwrap();
    upload.finish("photo.jpg", AttachmentKind::File).unwrap()
}

async fn download(phone: &Phone, file: &Attachment) -> Result<Vec<u8>, Error> {
    let transfers = phone.app.transfers(phone.link.clone()).unwrap();
    transfers.pull(file, 0).await.map(|content| content.to_vec())
}

fn photo(file: &Attachment, text: &str, after: i64) -> Draft {
    Draft { file: Some(file.clone()), at: Some(START + after), ..text.into() }
}

#[tokio::test]
async fn leaving_erases_scheduled_messages_and_files() {
    let server = TestServer::start();
    let kept = || ["scheduled", "scheduled_copies", "files"].map(|table| rows(&server, table));
    let (mut lea, mut zoe, id) = friends(&server).await;
    for (delete_account, hour) in [(false, 60), (true, 120)] {
        let file = upload(&lea, &id, b"une photo").await;
        lea.app.compose(&id, photo(&file, "", hour)).await.unwrap();
        lea.schedule(&id, "bonjour", hour).await;
        zoe.schedule(&id, "de Zoé", hour).await;
        assert_eq!(kept(), [3, 6, 1]);
        if delete_account {
            lea.app.delete_account(support::phone::PASSWORD).await.unwrap();
            assert_eq!(kept(), [1, 1, 0], "reste celui de Zoé, pour elle seule");
        } else {
            lea.app.remove_friend(&id).await.unwrap();
            assert_eq!(kept(), [1, 2, 0]);
            wait(&server, 60).await;
            zoe.sync().await.unwrap();
            assert_eq!(zoe.planned(&id).await, ["60 de Zoé (manqué)"]);
            zoe.app.remove_friend(&id).await.unwrap();
            assert_eq!(kept(), [0, 0, 0]);
            befriend(&mut lea, &mut zoe).await;
            settle(&mut [&mut lea, &mut zoe]).await;
        }
    }
}

#[tokio::test]
async fn scheduled_with_a_photo() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let content = b"une photo".repeat(20_000);
    let files = || rows(&server, "files");
    let file = upload(&lea, &id, &content).await;
    let message = lea.app.compose(&id, photo(&file, "tiens", 10 * DAY)).await.unwrap().id;
    lea.sync().await.unwrap();
    assert_eq!(lea.planned(&id).await, ["864000 [photo.jpg] tiens"]);
    // Le ménage ne le prend pas pour un envoi abandonné.
    server.clock.advance(9 * DAY);
    server.cleanup().await;
    lea.sync().await.unwrap();
    assert!(lea.app.storage_use().await.unwrap().used > content.len() as u64);
    lea.app.reschedule(&id, &message, photo(&file, "tiens donc", 11 * DAY)).await.unwrap();
    assert_eq!(download(&lea, &file).await.unwrap(), content);

    wait(&server, 2 * DAY).await;
    settle(&mut [&mut zoe, &mut lea]).await;
    assert_eq!(zoe.texts(&id), ["< [photo.jpg] tiens donc"]);
    assert_eq!(download(&zoe, &file).await.unwrap(), content);
    let sent = lea.screen[&id][0].id;
    lea.delete(&id, sent).await;
    lea.sync().await.unwrap();
    assert_eq!(files(), 0);

    // Annulé, son fichier s'en va. Remplacé, l'ancien aussi.
    let file = upload(&lea, &id, &content).await;
    let message = lea.app.compose(&id, photo(&file, "", 20 * DAY)).await.unwrap().id;
    lea.sync().await.unwrap();
    let better = upload(&lea, &id, &content).await;
    lea.app.reschedule(&id, &message, photo(&better, "", 20 * DAY)).await.unwrap();
    assert_eq!(files(), 1);
    assert_eq!(download(&lea, &file).await, Err(Error::FileGone));
    lea.app.unschedule(&id, &message).await.unwrap();
    assert_eq!(files(), 0);

    // Resté trop longtemps sans réseau : le fichier n'est plus là.
    let file = upload(&lea, &id, &content).await;
    lea.link.cut(is_schedule, false);
    let message = lea.app.compose(&id, photo(&file, "", 30 * DAY)).await.unwrap().id;
    server.clock.advance(8 * DAY);
    server.cleanup().await;
    lea.link.repair();
    lea.send(&id, "et voilà").await;
    assert_eq!(lea.planned(&id).await, ["2592000 [photo.jpg]  (perdu)"]);
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id).last().unwrap(), "< et voilà", "il ne bloque pas les autres");
    lea.app.unschedule(&id, &message).await.unwrap();
    assert_eq!(lea.planned(&id).await, NOTHING);
}

#[tokio::test]
async fn written_offline_and_due_already() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.link.cut(|_| true, false);
    let shown =
        lea.app.compose(&id, Draft { at: Some(START + 60), .."midi".into() }).await.unwrap();
    assert!(shown.state == SendState::Pending && shown.at == Some(START + 60));
    lea.plan(&id, "minuit", DAY).await;
    assert_eq!(lea.announced(&id), 2);
    assert_eq!(lea.app.scheduled(&id).await.err(), Some(Error::Network));
    assert_eq!(lea.kept_here(&id).await, ["60 midi (en attente)", "86400 minuit (en attente)"]);
    assert_eq!(lea.sync().await, Err(Error::Network));
    lea.reopen().await;
    server.clock.advance(3_600);
    lea.link.repair();
    settle(&mut [&mut lea, &mut zoe]).await;
    assert_eq!(zoe.texts(&id), ["< midi"], "sans attendre la seconde suivante");
    assert_eq!(lea.texts(&id), ["> midi"]);
    assert_eq!(zoe.screen[&id][0].at, Some(START + 3_600));
    assert_eq!(lea.planned(&id).await, ["86400 minuit"]);
    assert_eq!(lea.announced(&id), 1);
    assert_eq!(lea.kept_here(&id).await, NOTHING, "le serveur les a");
}

/// Dépose un message programmé sans passer par le noyau.
async fn deposit(
    from: &Device,
    id: &ConversationId,
    to: &Device,
    message: &MessageId,
    at: i64,
    edit: impl Fn(&mut Value),
) -> Result<Value, String> {
    let mut body = device::message(message, 1, [from, to], "programmé");
    body["at"] = at.into();
    body["replaces"] = false.into();
    body["file"] = Value::Null;
    edit(&mut body);
    from.post(&format!("/v1/conversations/{id}/scheduled"), body).await
}

#[tokio::test]
async fn scheduling_has_limits() {
    let server = TestServer::start();
    let (lea, zoe, id) = device::friends(&server).await;
    let max = Device::new_account(&server).await;
    let with_max = device::befriend(&lea, &max).await;
    let later = START + 30 * DAY;
    let untouched = |_: &mut Value| {};
    let mut last = MessageId::random();
    for _ in 0..100 {
        server.clock.advance(1);
        last = MessageId::random();
        deposit(&lea, &id, &zoe, &last, later, untouched).await.unwrap();
    }
    server.clock.advance(100);
    let one_more =
        |from, at| deposit(from, &id, if at { &zoe } else { &lea }, &last, later, untouched);
    assert_eq!(one_more(&lea, true).await, Ok(Value::Null), "le même, renvoyé");
    let new = MessageId::random();
    let full = deposit(&lea, &id, &zoe, &new, later, untouched).await;
    assert_eq!(full, refused("invalid_request"), "le 101e");
    deposit(&zoe, &id, &lea, &new, later, untouched).await.unwrap();
    let elsewhere = deposit(&lea, &with_max, &max, &new, later, untouched).await;
    assert_eq!(elsewhere, refused("invalid_request"), "100 par compte, pas par discussion");
    let path = format!("/v1/conversations/{id}/scheduled/{last}");
    lea.ask(Method::Delete, &path, Value::Null).await.unwrap();
    let new = MessageId::random();
    deposit(&lea, &id, &zoe, &new, later, untouched).await.unwrap();

    // 366 jours, à l'heure du serveur.
    let furthest = START + 200 + 366 * DAY;
    let new = MessageId::random();
    let far = deposit(&zoe, &id, &lea, &new, furthest + 1, untouched).await;
    assert_eq!(far, refused("invalid_request"));
    deposit(&zoe, &id, &lea, &new, furthest, untouched).await.unwrap();
    let mut listed: Vec<_> = lea
        .get(&format!("/v1/conversations/{id}/scheduled"))
        .await
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|message| message["at"].as_i64().unwrap())
        .collect();
    listed.dedup();
    assert_eq!(listed, [later]);
}

#[tokio::test]
async fn a_forged_deposit_is_refused() {
    let server = TestServer::start();
    let (lea, zoe, id) = device::friends(&server).await;
    let max = Device::new_account(&server).await;
    let later = START + 60;
    let refuse = async |from: &Device, message: &MessageId, edit: fn(&mut Value), code: &str| {
        let answer = deposit(from, &id, &zoe, message, later, edit).await;
        assert_eq!(answer, refused(code));
    };
    let new = MessageId::random();
    refuse(&lea, &new, |body| body["copies"] = json!({}), "invalid_request").await;
    refuse(&lea, &new, |body| body["replaces"] = true.into(), "message_gone").await;
    refuse(&lea, &new, |body| body["file"] = json!(MessageId::random()), "file_gone").await;
    let stranger = deposit(&max, &id, &zoe, &new, later, |_| {}).await;
    assert_eq!(stranger, refused("not_found"));
    let list = format!("/v1/conversations/{id}/scheduled");
    assert_eq!(max.get(&list).await, refused("not_found"));
    let one = format!("{list}/{new}");
    assert_eq!(max.ask(Method::Delete, &one, Value::Null).await, refused("not_found"));

    // Le numéro d'un message de l'autre, déjà là ou programmé.
    let by_zoe = MessageId::random();
    let sent = device::message(&by_zoe, 1, [&lea, &zoe], "bonjour");
    zoe.post(&format!("/v1/conversations/{id}/messages"), sent).await.unwrap();
    refuse(&lea, &by_zoe, |_| {}, "invalid_request").await;
    let by_zoe = MessageId::random();
    deposit(&zoe, &id, &lea, &by_zoe, later, |_| {}).await.unwrap();
    refuse(&lea, &by_zoe, |_| {}, "invalid_request").await;
    refuse(&lea, &by_zoe, |body| body["replaces"] = true.into(), "invalid_request").await;

    // Une app trafiquée envoie le même message des deux façons : les autres messages
    // partent quand même.
    let twice = MessageId::random();
    deposit(&lea, &id, &zoe, &twice, later, |_| {}).await.unwrap();
    let sent = device::message(&twice, 1, [&lea, &zoe], "une fois");
    lea.post(&format!("/v1/conversations/{id}/messages"), sent).await.unwrap();
    wait(&server, 60).await;
    let texts: Vec<_> = zoe.history(&id).await.into_iter().map(|(text, _)| text).collect();
    assert_eq!(texts, ["programmé", "une fois", "bonjour"]);
    assert_eq!(rows(&server, "scheduled"), 0);
}

// Refusé par le serveur, un message programmé n'arrête pas la discussion.
#[tokio::test]
async fn a_refused_schedule_blocks_nothing() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let message = lea.plan(&id, "dans deux ans", 730 * DAY).await;
    lea.send(&id, "bonjour").await;
    zoe.sync().await.unwrap();
    assert_eq!(zoe.texts(&id), ["< bonjour"]);
    assert_eq!(lea.planned(&id).await, [format!("{} dans deux ans (refusé)", 730 * DAY)]);
    lea.link.sent();
    lea.sync().await.unwrap();
    assert!(!lea.link.sent().iter().any(is_schedule), "il n'est pas renvoyé sans fin");
    lea.reschedule(&id, &message, "dans un an", Some(START + 365 * DAY)).await.unwrap();
    assert_eq!(lea.planned(&id).await, [format!("{} dans un an", 365 * DAY)]);
    assert_eq!(lea.reschedule(&id, &message, " ", None).await, Err(Error::InvalidMessage));
}

// Sans disque, l'appareil ne peut pas noter que le serveur a le message.
#[tokio::test]
async fn a_full_disk_does_not_send_it_endlessly() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.plan(&id, "bonjour", 60).await;
    lea.write(&id, "salut").await;
    lea.disk.refuse_writes(true);
    lea.link.sent();
    lea.sync().await.unwrap();
    let deposits = lea.link.sent().iter().filter(|request| is_schedule(request)).count();
    assert!((1..5).contains(&deposits), "{deposits}");
    assert_eq!(lea.planned(&id).await, ["60 bonjour"]);
    lea.disk.refuse_writes(false);
    wait(&server, 60).await;
    settle(&mut [&mut lea, &mut zoe]).await;
    let mut texts = zoe.texts(&id);
    texts.sort();
    assert_eq!(texts, ["< bonjour", "< salut"]);
    assert_eq!(lea.announced(&id), 0);
}
