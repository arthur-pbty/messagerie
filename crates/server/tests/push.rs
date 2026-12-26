//! Réveiller les appareils dont l'app est fermée.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use std::time::Duration;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_core::{CallSignal, Draft, Error, Method, Outcome, Request, Transport};
use messagerie_proto::MessageId;
use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
use serde_json::{Value, json};
use support::{
    TestServer,
    phone::{Phone, friends},
};
use tokio::time::Instant;

const ZOE: &str = "https://fcm.googleapis.com/fcm/send/zoe";
const LEA: &str = "https://updates.push.services.mozilla.com/wpush/v2/lea";
const TABLET: &str = "https://web.push.apple.com/tablette";
const AUTH: &str = "secret";
const NOBODY: [&str; 0] = [];

/// Les adresses où le serveur vient d'envoyer.
async fn woken(server: &TestServer) -> Vec<String> {
    server.push().await;
    let mut woken: Vec<_> = server.courier.take().into_iter().map(|push| push.endpoint).collect();
    woken.sort();
    woken
}

/// Ce qu'apprend l'appareil en se réveillant.
async fn why(server: &TestServer, endpoint: &str) -> (u16, Value) {
    ask_why(server, endpoint, AUTH).await
}

async fn ask_why(server: &TestServer, endpoint: &str, auth: &str) -> (u16, Value) {
    let request = Request {
        method: Method::Post,
        path: "/v1/push/why".to_owned(),
        token: None,
        body: json!({ "endpoint": endpoint, "auth": auth }).to_string().into_bytes(),
        binary: false,
    };
    let response = server.visitor("203.0.113.1").send(request).await.unwrap();
    (response.status, serde_json::from_slice(&response.body).unwrap())
}

#[tokio::test]
async fn a_message_wakes_every_device_of_the_friend_only() {
    let server = TestServer::with_push();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = zoe.second(&server).await;
    lea.app.subscribe(LEA.to_owned(), AUTH.to_owned(), false).await.unwrap();
    zoe.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), false).await.unwrap();
    tablet.app.subscribe(TABLET.to_owned(), AUTH.to_owned(), false).await.unwrap();
    assert_eq!(woken(&server).await, NOBODY);

    lea.send(&id, "coucou").await;
    assert_eq!(woken(&server).await, [ZOE, TABLET]);
    assert_eq!(woken(&server).await, NOBODY, "une seule fois");
    assert_eq!(why(&server, ZOE).await, (200, json!({ "call": false })));

    // Rien de tout cela ne mérite de déranger.
    let message = lea.find(&id, "coucou");
    lea.edit(&id, message, "coucou toi").await;
    lea.react(&id, message, Some("👍")).await;
    lea.app.set_timer(&id, Some(3_600)).await.unwrap();
    lea.app
        .log_call(&id, MessageId::random(), false, Outcome::Answered { seconds: 5 })
        .await
        .unwrap();
    lea.sync().await.unwrap();
    lea.app.typing(&id).await.unwrap();
    assert_eq!(woken(&server).await, NOBODY);
    lea.app.log_call(&id, MessageId::random(), false, Outcome::Missed).await.unwrap();
    lea.sync().await.unwrap();
    assert_eq!(woken(&server).await, [ZOE, TABLET]);
}

/// Une notification déjà montrée doit suivre ce que devient son message.
#[tokio::test]
async fn an_installed_app_also_learns_that_a_message_is_no_longer_to_announce() {
    let server = TestServer::with_push();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let mut tablet = zoe.second(&server).await;
    lea.app.subscribe(LEA.to_owned(), AUTH.to_owned(), true).await.unwrap();
    zoe.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), true).await.unwrap();
    // Un navigateur montrerait quelque chose à chaque réveil.
    tablet.app.subscribe(TABLET.to_owned(), AUTH.to_owned(), false).await.unwrap();

    lea.send(&id, "coucou").await;
    server.push().await;
    let sent = server.courier.take();
    assert!(sent.len() == 2 && sent.iter().all(|push| push.urgent));

    let message = lea.find(&id, "coucou");
    lea.edit(&id, message, "coucou toi").await;
    lea.sync().await.unwrap();
    server.push().await;
    let sent = server.courier.take();
    assert_eq!(
        sent.iter().map(|push| (&*push.endpoint, push.urgent)).collect::<Vec<_>>(),
        [(ZOE, false)]
    );
    lea.react(&id, message, Some("👍")).await;
    lea.sync().await.unwrap();
    assert_eq!(woken(&server).await, NOBODY);

    // Lu sur la tablette : le téléphone l'apprend, une fois. Celui qui lit le sait déjà.
    tablet.sync().await.unwrap();
    tablet.app.mark_read(&id).await.unwrap();
    assert_eq!(woken(&server).await, [ZOE]);
    tablet.app.mark_read(&id).await.unwrap();
    assert_eq!(woken(&server).await, NOBODY);
    lea.send(&id, "encore").await;
    assert_eq!(woken(&server).await, [ZOE, TABLET]);
    zoe.sync().await.unwrap();
    zoe.app.mark_read(&id).await.unwrap();
    assert_eq!(woken(&server).await, NOBODY);

    // Rien à corriger pour qui a tout lu, ou n'a lu que ses propres messages.
    zoe.send(&id, "oui").await;
    assert_eq!(woken(&server).await, [LEA]);
    zoe.app.mark_read(&id).await.unwrap();
    assert_eq!(woken(&server).await, NOBODY);
}

#[tokio::test]
async fn a_correction_does_not_hide_a_call() {
    let server = TestServer::with_push();
    let (mut lea, mut zoe, id) = friends(&server).await;
    zoe.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), true).await.unwrap();
    lea.send(&id, "coucou").await;
    let message = lea.find(&id, "coucou");
    assert_eq!(woken(&server).await, [ZOE]);
    let ring = CallSignal::Ring { video: false, sdp: "v=0".into(), at: 1_800_000_000 };
    lea.app.signal(&id, &MessageId::random(), ring).await.unwrap();
    assert_eq!(woken(&server).await, [ZOE]);
    lea.edit(&id, message, "coucou toi").await;
    lea.sync().await.unwrap();
    assert_eq!(woken(&server).await, [ZOE]);
    assert_eq!(why(&server, ZOE).await, (200, json!({ "call": true })));
}

#[tokio::test]
async fn a_scheduled_message_wakes_when_it_leaves() {
    let server = TestServer::with_push();
    let (mut lea, mut zoe, id) = friends(&server).await;
    zoe.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), false).await.unwrap();
    let draft = Draft { at: Some(1_800_000_060), .."plus tard".into() };
    lea.app.compose(&id, draft).await.unwrap();
    lea.sync().await.unwrap();
    assert_eq!(woken(&server).await, NOBODY);
    server.clock.advance(60);
    server.release().await;
    assert_eq!(woken(&server).await, [ZOE]);
}

#[tokio::test]
async fn a_call_says_so_only_to_the_device_and_while_it_rings() {
    let server = TestServer::with_push();
    let (mut lea, mut zoe, id) = friends(&server).await;
    zoe.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), false).await.unwrap();
    let call = MessageId::random();
    let ring = CallSignal::Ring { video: false, sdp: "sdp".to_owned(), at: 5 };
    lea.app.signal(&id, &call, ring.clone()).await.unwrap();
    assert_eq!(woken(&server).await, [ZOE]);
    assert_eq!(why(&server, ZOE).await, (200, json!({ "call": true })));
    // Le service de notification connaît l'adresse, mais pas le secret.
    assert_eq!(ask_why(&server, ZOE, "autre").await.0, 404);
    server.clock.advance(45);
    assert_eq!(why(&server, ZOE).await, (200, json!({ "call": false })));

    lea.app.signal(&id, &call, ring).await.unwrap();
    woken(&server).await;
    // Il a raccroché : la ligne « Appel manqué » arrive.
    lea.app.signal(&id, &call, CallSignal::End).await.unwrap();
    assert_eq!(woken(&server).await, NOBODY);
    lea.app.log_call(&id, call, false, Outcome::Missed).await.unwrap();
    lea.sync().await.unwrap();
    assert_eq!(woken(&server).await, [ZOE]);
    assert_eq!(why(&server, ZOE).await, (200, json!({ "call": false })));
}

#[tokio::test]
async fn every_push_proves_where_it_comes_from() {
    let mut server = TestServer::with_push();
    let (mut lea, mut zoe, id) = friends(&server).await;
    let key = zoe.app.push_key().await.unwrap().unwrap();
    zoe.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), false).await.unwrap();
    server.restart();
    for phone in [&lea, &zoe] {
        phone.link.connect(server.visitor("203.0.113.1"));
    }
    assert_eq!(zoe.app.push_key().await.unwrap().unwrap(), key, "les abonnements en dépendent");
    lea.send(&id, "coucou").await;
    server.push().await;
    let push = server.courier.take().pop().unwrap();
    let (token, shown) =
        push.authorization.strip_prefix("vapid t=").unwrap().split_once(", k=").unwrap();
    assert_eq!(shown, key);
    let (signed, signature) = token.rsplit_once('.').unwrap();
    let decode = |part: &str| URL_SAFE_NO_PAD.decode(part).unwrap();
    let signature = Signature::from_slice(&decode(signature)).unwrap();
    let known = VerifyingKey::from_sec1_bytes(&decode(&key)).unwrap();
    known.verify(signed.as_bytes(), &signature).unwrap();
    let (head, claims) = signed.split_once('.').unwrap();
    let head: Value = serde_json::from_slice(&decode(head)).unwrap();
    let claims: Value = serde_json::from_slice(&decode(claims)).unwrap();
    assert_eq!(head, json!({ "typ": "JWT", "alg": "ES256" }));
    let expected = json!({
        "aud": "https://fcm.googleapis.com",
        "exp": 1_800_000_000 + 12 * 3_600,
        "sub": "https://messagerie.example",
    });
    assert_eq!(claims, expected);
}

#[tokio::test(start_paused = true)]
async fn an_address_too_new_is_tried_again() {
    let server = TestServer::with_push();
    let (mut lea, mut zoe, id) = friends(&server).await;
    zoe.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), false).await.unwrap();
    server.courier.late(3);
    lea.send(&id, "un").await;
    let before = Instant::now();
    assert_eq!(woken(&server).await, [ZOE; 4]);
    assert!(before.elapsed() >= Duration::from_secs(10), "{:?}", before.elapsed());
    assert_eq!(why(&server, ZOE).await.0, 200);
    lea.send(&id, "deux").await;
    assert_eq!(woken(&server).await, [ZOE]);
}

#[tokio::test(start_paused = true)]
async fn a_dead_subscription_is_forgotten_and_a_failure_is_not() {
    let server = TestServer::with_push();
    let (mut lea, mut zoe, id) = friends(&server).await;
    zoe.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), false).await.unwrap();
    for (status, still) in [(500, true), (0, true), (410, false)] {
        server.courier.answer(status);
        lea.send(&id, "coucou").await;
        let mut woken = woken(&server).await;
        woken.dedup();
        assert_eq!(woken, [ZOE]);
        assert_eq!(why(&server, ZOE).await.0 == 200, still, "{status}");
    }
    lea.send(&id, "coucou").await;
    assert_eq!(woken(&server).await, NOBODY);
}

#[tokio::test]
async fn leaving_stops_the_notifications() {
    let server = TestServer::with_push();
    let (mut lea, mut zoe, id) = friends(&server).await;
    zoe.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), false).await.unwrap();
    zoe.app.unsubscribe().await.unwrap();
    lea.send(&id, "un").await;
    assert_eq!(woken(&server).await, NOBODY);

    let mut tablet = zoe.second(&server).await;
    tablet.app.subscribe(TABLET.to_owned(), AUTH.to_owned(), false).await.unwrap();
    tablet.app.logout().await.unwrap();
    lea.send(&id, "deux").await;
    assert_eq!(woken(&server).await, NOBODY);

    // Le même navigateur change de compte.
    zoe.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), false).await.unwrap();
    lea.app.subscribe(ZOE.to_owned(), AUTH.to_owned(), false).await.unwrap();
    lea.send(&id, "trois").await;
    assert_eq!(woken(&server).await, NOBODY, "Zoé n'y est plus");
    zoe.send(&id, "quatre").await;
    assert_eq!(woken(&server).await, [ZOE]);
}

#[tokio::test]
async fn a_strange_address_is_refused_and_a_silent_server_says_so() {
    let server = TestServer::with_push();
    let mut zoe = Phone::new_account(&server, "Zoé").await;
    let strange = "https://10.0.0.1/".to_owned();
    assert!(
        zoe.app
            .subscribe(strange, AUTH.to_owned(), false)
            .await
            .is_err_and(|error| error != Error::SessionRevoked)
    );
    assert_eq!(why(&server, ZOE).await.0, 404);

    let silent = TestServer::start();
    let mut zoe = Phone::new_account(&silent, "Zoé").await;
    assert_eq!(zoe.app.push_key().await.unwrap(), None);
}
