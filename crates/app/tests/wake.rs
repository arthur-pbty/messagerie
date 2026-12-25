//! Le réveil d'une app fermée, contre un vrai serveur.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

mod support;

use std::time::{Duration, Instant};

use messagerie_app::Stage;
use support::{Server, code};
use tokio::time::sleep;

const PATIENCE: u64 = 8_000;

#[tokio::test]
async fn a_woken_app_receives_then_sleeps_again() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    tom.engine.set_active(false);
    lea.write(&id, "Tu dors ?").await;
    sleep(Duration::from_millis(500)).await;
    assert!(!tom.screen.has("Tu dors ?"));
    assert!(tom.engine.wake(PATIENCE).await);
    tom.receives("Tu dors ?").await;
    lea.write(&id, "Bon, dors").await;
    sleep(Duration::from_millis(500)).await;
    assert!(!tom.screen.has("Bon, dors"));
}

#[tokio::test]
async fn a_woken_app_rings_until_the_call_ends() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    tom.engine.set_active(false);
    lea.engine.call(id, false).unwrap();
    let ask = |screen: &support::Screen| !screen.acts.lock().unwrap().is_empty();
    lea.eventually("micro", ask).await;
    let messagerie_app::CallAct::Open { ask, .. } = lea.screen.acts.lock().unwrap()[0] else {
        panic!("le micro d'abord")
    };
    lea.engine.media_opened(ask, None, false);
    let offers = |screen: &support::Screen| screen.acts.lock().unwrap().len() > 1;
    lea.eventually("offre", offers).await;
    let call = lea.screen.call.lock().unwrap().as_ref().unwrap().id.clone();
    lea.engine.described(call, Some("offre".into()));
    let stage =
        |screen: &support::Screen| screen.call.lock().unwrap().as_ref().map(|now| now.stage);
    let began = Instant::now();
    while stage(&tom.screen) != Some(Stage::Ringing) {
        assert!(tom.engine.wake(PATIENCE).await);
        assert!(began.elapsed() < Duration::from_secs(20));
    }
    // Rendormie, elle guette encore : l'appel n'est pas fini.
    lea.engine.hang_up();
    tom.eventually("la fin", move |screen| stage(screen) != Some(Stage::Ringing)).await;
}

#[tokio::test]
async fn without_a_network_the_app_says_so_in_time() {
    let mut server = Server::start().await;
    let (_lea, tom, _id, _dirs) = server.friends().await;
    tom.engine.set_active(false);
    server.go_away().await;
    let began = Instant::now();
    assert!(!tom.engine.wake(1_500).await);
    assert!(began.elapsed() < Duration::from_secs(3));
}

#[tokio::test]
async fn only_a_known_service_may_wake_the_app() {
    let server = Server::start().await;
    let (_lea, tom, _id, _dirs) = server.friends().await;
    // Ce serveur d'essai n'a pas d'adresse publique : il ne prévient personne.
    assert_eq!(tom.engine.push_key().await.unwrap(), None);
    tom.engine.subscribe("https://fcm.googleapis.com/fcm/send/abc".into()).await.unwrap();
    assert_eq!(code(tom.engine.subscribe("https://10.0.0.1/abc".into()).await), "server");
    tom.engine.unsubscribe().await.unwrap();
}

#[tokio::test]
async fn two_wakes_at_once_do_not_hinder_each_other() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    tom.engine.set_active(false);
    let second = async {
        // Juste avant que le premier se rendorme.
        sleep(Duration::from_millis(2_300)).await;
        tom.engine.wake(PATIENCE).await
    };
    let late = async {
        // Le premier est fini, le second veille encore.
        sleep(Duration::from_millis(3_500)).await;
        lea.write(&id, "Encore moi").await;
        let began = Instant::now();
        tom.receives("Encore moi").await;
        assert!(began.elapsed() < Duration::from_millis(700));
    };
    let (first, second, ()) = tokio::join!(tom.engine.wake(PATIENCE), second, late);
    assert!(first && second);
}
