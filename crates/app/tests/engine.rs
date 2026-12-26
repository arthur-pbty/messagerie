//! Le moteur, contre un vrai serveur.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

mod support;

use std::{
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

use messagerie_app::{Disk, Draft, Engine, Failure, Opened, Page, State};
use support::{PASSWORD, Screen, Server, code, draft};
use tempfile::TempDir;
use tokio::time::sleep;

#[tokio::test(flavor = "multi_thread")]
async fn an_account_survives_closing_the_app() {
    let server = Server::start().await;
    let dir = TempDir::new().unwrap();
    let phone = server.open(dir.path()).await;
    assert!(phone.engine.account().await.is_none());
    let account = phone.engine.register("Léa".into(), PASSWORD.into()).await.unwrap();
    assert_eq!(account.name, "Léa");
    assert!(account.unconfirmed_code.is_some(), "le code n'est pas encore noté");
    drop(phone);

    let phone = server.open(dir.path()).await;
    let again = phone.engine.account().await.unwrap();
    assert_eq!(again, account, "tuée avant d'avoir noté le code, elle le montre encore");
    phone.engine.confirm_code().await.unwrap();
    let id = again.id;
    drop(phone);

    let phone = server.open(dir.path()).await;
    let again = phone.engine.account().await.unwrap();
    assert_eq!((again.id, again.unconfirmed_code), (id, None));
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_answers_have_a_code() {
    let server = Server::start().await;
    let (phone, _dir) = server.person("Léa").await;
    let id = phone.engine.account().await.unwrap().id;
    let dir = TempDir::new().unwrap();
    let other = server.open(dir.path()).await;
    assert_eq!(code(other.engine.login(id, "pas le bon mot".into()).await), "invalid_credentials");
    assert_eq!(code(other.engine.login("ZZ".into(), PASSWORD.into()).await), "invalid_account_id");
    assert_eq!(
        code(other.engine.register("Tom".into(), "court".into()).await),
        "password_too_short"
    );
    assert_eq!(code(other.engine.messages("rien".into(), None).await), "not_friends");
}

#[tokio::test(flavor = "multi_thread")]
async fn two_friends_write_to_each_other() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    let sent = lea.engine.send(id.clone(), draft("Coucou !")).await.unwrap();
    assert!(sent.from_me && sent.state == State::Pending);
    tom.receives("Coucou !").await;
    let news = tom.until(|news| news.conversations[0].unread == 1).await;
    assert_eq!(news.conversations[0].name, "Léa");

    tom.engine.mark_read(id.clone()).await.unwrap();
    tom.until(|news| news.conversations[0].unread == 0).await;
    lea.until(|news| news.conversations[0].friend_read.is_some()).await;
    tom.engine
        .send(id.clone(), Draft { reply_to: Some(sent.id.clone()), ..draft("Salut") })
        .await
        .unwrap();
    lea.receives("Salut").await;

    let page = lea.engine.messages(id.clone(), None).await.unwrap();
    let texts: Vec<_> = page.messages.iter().map(|message| message.text.as_str()).collect();
    assert_eq!((texts, page.more), (vec!["Coucou !", "Salut"], false));
    assert_eq!(page.messages[1].reply_to.as_ref(), Some(&sent.id));

    tom.engine.set_nickname(id.clone(), Some("Lélé".into())).await.unwrap();
    tom.until(|news| news.conversations[0].nickname.as_deref() == Some("Lélé")).await;
    tom.engine.remove_friend(id).await.unwrap();
    tom.until(|news| news.conversations.is_empty()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn all_that_arrived_while_closed_is_told() {
    let server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    drop(tom);
    // Tom n'est encore jamais entré dans cette discussion : il va la relire entière.
    for text in ["Un", "Deux"] {
        lea.write(&id, text).await;
    }
    let tom = server.open(dirs[1].path()).await;
    assert!(tom.engine.wake(9_000).await);
    let news = tom.once(|news| news.missed.len() == 2).await;
    let texts: Vec<_> = news.missed.iter().map(|told| told.message.text.as_str()).collect();
    assert_eq!((texts, news.conversations[0].unread), (vec!["Un", "Deux"], 2));

    lea.write(&id, "Trois").await;
    assert!(tom.engine.wake(9_000).await);
    tom.once(|news| news.messages.iter().any(|told| told.message.text == "Trois")).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_invitation_waits_for_an_account() {
    let server = Server::start().await;
    let (lea, _one) = server.person("Léa").await;
    let secret = lea.engine.invite().await.unwrap().secret;
    assert_eq!(code(lea.engine.open_invitation(secret.clone()).await), "own_invitation");

    let dir = TempDir::new().unwrap();
    let phone = server.open(dir.path()).await;
    phone.engine.set_active(true);
    let Opened::Invited { from } = phone.engine.open_invitation(secret).await.unwrap() else {
        panic!("pas encore amis");
    };
    assert_eq!(from.name, "Léa");
    drop(phone);

    let phone = server.open(dir.path()).await;
    phone.engine.set_active(true);
    assert_eq!(phone.engine.pending_invitation().await.as_ref(), Some(&from));
    phone.engine.register("Tom".into(), PASSWORD.into()).await.unwrap();
    let id = phone.engine.accept_invitation().await.unwrap();
    phone.until(move |news| news.conversations.iter().any(|one| one.id == id)).await;
    assert!(phone.engine.pending_invitation().await.is_none());

    let secret = lea.engine.invite().await.unwrap().secret;
    let opened = phone.engine.open_invitation(secret).await.unwrap();
    assert!(matches!(opened, Opened::AlreadyFriends { .. }));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_leaves_when_the_server_comes_back() {
    let mut server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    server.go_away().await;
    lea.until(|news| !news.online).await;
    lea.engine.send(id.clone(), draft("Tu es là ?")).await.unwrap();
    drop(lea);

    server.come_back().await;
    tom.engine.network_changed();
    let lea = server.open(dirs[0].path()).await;
    lea.engine.set_active(true);
    tom.receives("Tu es là ?").await;
    lea.until(|news| news.online).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn writing_does_not_wait_for_the_network() {
    let server = Server::start().await;
    let (lea, _tom, id, _dirs) = server.friends().await;
    server.slowness.store(4_000, Ordering::SeqCst);
    let engine = lea.engine.clone();
    let asked = tokio::spawn(async move { engine.devices().await });
    sleep(Duration::from_millis(500)).await;
    let start = Instant::now();
    lea.engine.send(id, draft("Vite")).await.unwrap();
    assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
    server.slowness.store(0, Ordering::SeqCst);
    assert_eq!(asked.await.unwrap().unwrap().len(), 1, "la demande coupée est refaite");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_in_the_background_asks_nothing() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    tom.engine.set_active(false);
    lea.engine.set_active(false);
    sleep(Duration::from_secs(1)).await;
    let before = server.requests.load(Ordering::SeqCst);
    sleep(Duration::from_secs(2)).await;
    assert_eq!(server.requests.load(Ordering::SeqCst), before);

    // Écrit juste avant de quitter l'app : il part quand même.
    lea.engine.send(id, draft("À plus tard")).await.unwrap();
    lea.receives("À plus tard").await;
    tom.engine.set_active(true);
    tom.receives("À plus tard").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_is_not_a_busy_loop() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    lea.engine.typing(id).await.unwrap();
    tom.until(|news| !news.typing.is_empty()).await;
    sleep(Duration::from_secs(1)).await;
    let before = server.requests.load(Ordering::SeqCst);
    sleep(Duration::from_secs(2)).await;
    assert!(server.requests.load(Ordering::SeqCst) - before < 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn disconnected_from_elsewhere_the_account_goes_away() {
    let server = Server::start().await;
    let (lea, _dir) = server.person("Léa").await;
    let id = lea.engine.account().await.unwrap().id;
    let dir = TempDir::new().unwrap();
    let other = server.open(dir.path()).await;
    other.engine.set_active(true);
    other.engine.login(id, PASSWORD.into()).await.unwrap();
    let devices = lea.engine.devices().await.unwrap();
    let theirs = devices.iter().find(|device| !device.current).unwrap();
    assert!(theirs.verified && theirs.name.as_deref() == Some("Essai"));
    lea.engine.disconnect(theirs.id.clone()).await.unwrap();
    other.until(|news| news.account.is_none()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_and_a_code_can_change_and_an_account_can_go() {
    let server = Server::start().await;
    let (lea, _dir) = server.person("Léa").await;
    let renewed = lea.engine.renew_recovery_code(PASSWORD.into()).await.unwrap();
    let code = renewed.unconfirmed_code.unwrap();
    let new = "quatre grands choux rouges";
    lea.engine.recover(renewed.id, code, new.into()).await.unwrap();
    assert_eq!(
        support::code(lea.engine.delete_account(PASSWORD.into()).await),
        "invalid_credentials"
    );
    lea.engine.delete_account(new.into()).await.unwrap();
    assert!(lea.engine.account().await.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_app_opens_without_network() {
    let mut server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    lea.engine.send(id.clone(), draft("Coucou !")).await.unwrap();
    tom.receives("Coucou !").await;
    lea.engine.send(id.clone(), draft("Tu viens ?")).await.unwrap();
    tom.receives("Tu viens ?").await;
    // Jamais ouverte : la discussion est gardée quand même.
    let kept = |page: Page| page.messages.into_iter().map(|one| one.text).collect::<Vec<_>>();
    for _ in 0..100 {
        if kept(tom.engine.kept(id.clone()).await.unwrap()).len() == 2 {
            break;
        }
        sleep(Duration::from_millis(50)).await;
    }
    drop(tom);
    server.go_away().await;

    let tom = server.open(dirs[1].path()).await;
    let news = tom.until(|news| news.known).await;
    assert_eq!(news.conversations[0].last.as_ref().unwrap().text, "Tu viens ?");
    assert_eq!(kept(tom.engine.kept(id.clone()).await.unwrap()), ["Coucou !", "Tu viens ?"]);
    tom.engine.send(id.clone(), draft("J'arrive")).await.unwrap();
    assert_eq!(kept(tom.engine.kept(id).await.unwrap()).len(), 3);
    server.come_back().await;
    tom.engine.set_active(true);
    lea.receives("J'arrive").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn coming_back_does_not_break_what_is_asked() {
    let server = Server::start().await;
    let (lea, _dir) = server.person("Léa").await;
    for wait in 0..100 {
        let asked = tokio::spawn({
            let engine = lea.engine.clone();
            async move { engine.devices().await.map(drop) }
        });
        sleep(Duration::from_micros(wait * 50)).await;
        lea.engine.set_active(false);
        lea.engine.set_active(true);
        lea.engine.network_changed();
        assert_eq!(code(asked.await.unwrap()), "aucune erreur", "après {wait}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_newest_version_is_known_when_the_server_tells_it() {
    let mut server = Server::start().await;
    let dir = tempfile::tempdir().unwrap();
    let phone = server.open(dir.path()).await;
    assert_eq!(phone.engine.newest().await, None);
    server.publish("android/version.txt", "412\n");
    assert_eq!(phone.engine.newest().await, Some(412));
    server.publish("android/version.txt", "<!doctype html>");
    assert_eq!(phone.engine.newest().await, None);
    server.go_away().await;
    assert_eq!(phone.engine.newest().await, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_started_message_is_kept_until_its_friend_goes() {
    let server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    assert!(tom.engine.drafts().await.unwrap().is_empty());
    tom.engine.keep_draft(id.clone(), "Je pensais à".into()).await.unwrap();
    tom.engine.keep_draft(id.clone(), "Je pensais à toi".into()).await.unwrap();
    drop(tom);

    let tom = server.open(dirs[1].path()).await;
    let kept = tom.engine.drafts().await.unwrap();
    assert_eq!(kept.get(&id).map(String::as_str), Some("Je pensais à toi"));
    tom.engine.keep_draft(id.clone(), String::new()).await.unwrap();
    assert!(tom.engine.drafts().await.unwrap().is_empty());

    tom.engine.set_active(true);
    tom.engine.keep_draft(id.clone(), "Encore".into()).await.unwrap();
    tom.engine.remove_friend(id).await.unwrap();
    tom.until(|news| news.conversations.is_empty()).await;
    assert!(tom.engine.drafts().await.unwrap().is_empty(), "plus personne à qui l'envoyer");
    drop(lea);
}

/// Sinon, une panne passagère ferait tout effacer pour rien.
#[tokio::test(flavor = "multi_thread")]
async fn only_what_cannot_be_read_says_so() {
    let refused = async |dir: &TempDir| code(open(dir).await);
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("messagerie.db"), [7; 8_192]).unwrap();
    assert_eq!(refused(&dir).await, "unreadable");

    let dir = TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join("messagerie.db")).unwrap();
    assert_eq!(refused(&dir).await, "storage");

    // Le début du fichier est bon, la suite non.
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("messagerie.db");
    drop(Disk::open(&path, &[7; 32]).unwrap());
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[4_096..].fill(7);
    std::fs::write(&path, bytes).unwrap();
    assert_eq!(refused(&dir).await, "unreadable");
}

async fn open(dir: &TempDir) -> Result<Arc<Engine>, Failure> {
    let dir = dir.path().to_str().unwrap().to_owned();
    let server = "http://127.0.0.1:1".to_owned();
    Engine::open(dir, vec![7; 32], server, "Essai".to_owned(), Arc::new(Screen::default())).await
}
