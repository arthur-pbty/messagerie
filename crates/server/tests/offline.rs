//! Ce qu'un appareil montre avant que le serveur ait répondu.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use messagerie_core::{Error, SendState};
use messagerie_proto::ConversationId;
use support::{
    TestServer,
    phone::{Phone, friends, settle, text},
};

/// Ferme l'app et la rouvre sans réseau.
async fn reopened_offline(phone: &mut Phone) {
    phone.link.cut(|_| true, false);
    phone.reopen().await;
}

async fn kept(phone: &mut Phone, id: &ConversationId) -> Vec<String> {
    phone.app.kept(id).await.unwrap().messages.iter().map(text).collect()
}

#[tokio::test]
async fn friends_and_messages_are_there_without_network() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "bonjour").await;
    zoe.sync().await.unwrap();
    // Relue une fois, puis suivie de loin.
    zoe.app.messages(&id, None).await.unwrap();
    lea.send(&id, "tu viens ?").await;
    zoe.sync().await.unwrap();
    zoe.app.set_nickname(&id, Some("Lélé")).await.unwrap();
    zoe.sync().await.unwrap();

    reopened_offline(&mut zoe).await;
    assert!(zoe.app.knows_friends());
    let [shown] = zoe.app.conversations()[..] else { panic!("une seule amie") };
    assert_eq!((shown.nickname.as_deref(), shown.unread), (Some("Lélé"), 2));
    assert_eq!(text(shown.last.as_ref().unwrap()), "< tu viens ?");
    assert_eq!(kept(&mut zoe, &id).await, ["< bonjour", "< tu viens ?"]);

    zoe.app.compose(&id, "oui !".into()).await.unwrap();
    let page = zoe.app.kept(&id).await.unwrap();
    assert!(page.messages.last().unwrap().state == SendState::Pending);
    zoe.reopen().await;
    let shown = ["< bonjour", "< tu viens ?", "> oui ! (en attente)"];
    assert_eq!(kept(&mut zoe, &id).await, shown);
    zoe.link.repair();
    settle(&mut [&mut zoe, &mut lea]).await;
    assert_eq!(lea.texts(&id).last().unwrap(), "< oui !");
    reopened_offline(&mut zoe).await;
    assert_eq!(kept(&mut zoe, &id).await, ["< bonjour", "< tu viens ?", "> oui !"]);
}

#[tokio::test]
async fn nobody_yet_is_not_the_same_as_unknown() {
    let server = TestServer::start();
    let mut lea = Phone::new_account(&server, "Léa").await;
    reopened_offline(&mut lea).await;
    assert!(!lea.app.knows_friends(), "le serveur n'a jamais rien dit");
    lea.link.repair();
    lea.sync().await.unwrap();
    reopened_offline(&mut lea).await;
    assert!(lea.app.knows_friends() && lea.app.conversations().is_empty());
}

#[tokio::test]
async fn nothing_vanishing_is_kept() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "reste").await;
    lea.app.set_timer(&id, Some(3_600)).await.unwrap();
    lea.sync().await.unwrap();
    lea.send(&id, "s'efface").await;
    settle(&mut [&mut lea, &mut zoe]).await;
    for phone in [&mut lea, &mut zoe] {
        phone.app.messages(&id, None).await.unwrap();
        reopened_offline(phone).await;
        assert!(kept(phone, &id).await.iter().all(|text| !text.contains("s'efface")));
        let last = phone.app.conversations()[0].last.as_ref().map(text);
        assert!(!last.unwrap().contains("s'efface"));
    }
}

#[tokio::test]
async fn what_is_deleted_is_not_kept() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "un secret").await;
    lea.send(&id, "le reste").await;
    zoe.sync().await.unwrap();
    zoe.app.messages(&id, None).await.unwrap();
    let secret = lea.find(&id, "un secret");
    lea.app.delete_for_all(&id, &secret).await.unwrap();
    settle(&mut [&mut lea, &mut zoe]).await;
    reopened_offline(&mut zoe).await;
    assert!(kept(&mut zoe, &id).await.iter().all(|text| !text.contains("secret")));
    zoe.link.repair();

    // Effacé pour soi, depuis un autre appareil.
    let mut tablet = zoe.second(&server).await;
    settle(&mut [&mut tablet, &mut zoe]).await;
    zoe.app.messages(&id, None).await.unwrap();
    let rest = tablet.app.messages(&id, None).await.unwrap().messages;
    let rest = rest.iter().find(|message| text(message).contains("le reste")).unwrap().id;
    tablet.app.delete_for_me(&id, &rest).await.unwrap();
    zoe.sync().await.unwrap();
    reopened_offline(&mut zoe).await;
    assert!(kept(&mut zoe, &id).await.iter().all(|text| !text.contains("le reste")));
}

#[tokio::test]
async fn a_removed_friend_leaves_nothing() {
    let server = TestServer::start();
    let (mut lea, mut zoe, id) = friends(&server).await;
    lea.send(&id, "bonjour").await;
    zoe.sync().await.unwrap();
    zoe.app.messages(&id, None).await.unwrap();
    zoe.app.remove_friend(&id).await.unwrap();
    assert!(zoe.disk.records().keys().all(|key| !key.contains(&id.to_string())));
    reopened_offline(&mut zoe).await;
    assert!(zoe.app.conversations().is_empty());
    assert!(matches!(zoe.app.kept(&id).await, Err(Error::NotFriends)));

    zoe.link.repair();
    zoe.app.logout().await.unwrap();
    assert!(zoe.disk.records().is_empty());
}
