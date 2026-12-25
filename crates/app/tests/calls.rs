//! Les appels du moteur, contre un vrai serveur. Le micro et la liaison sont joués ici.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

mod support;

use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use messagerie_app::{CallAct, Content, LinkState, LinkTold, Outcome, Reason, Stage};
use support::{PASSWORD, Phone, Server};
use tempfile::TempDir;
use tokio::time::sleep;

impl Phone {
    fn stage(&self) -> Option<Stage> {
        self.screen.call.lock().unwrap().as_ref().map(|call| call.stage)
    }

    async fn reaches(&self, stage: Stage) {
        let is = |screen: &support::Screen| {
            screen.call.lock().unwrap().as_ref().is_some_and(|call| call.stage == stage)
        };
        self.eventually(&format!("{stage:?}"), is).await;
    }

    /// Attend que le moteur demande quelque chose, et l'oublie.
    async fn asked<R>(&self, what: &str, find: impl Fn(&CallAct) -> Option<R>) -> R {
        self.eventually(what, |screen| {
            screen.acts.lock().unwrap().iter().any(|act| find(act).is_some())
        })
        .await;
        let mut acts = self.screen.acts.lock().unwrap();
        let place = acts.iter().position(|act| find(act).is_some()).unwrap();
        find(&acts.drain(..=place).next_back().unwrap()).unwrap()
    }

    async fn opens(&self) {
        let ask = self.asked("micro", |act| match act {
            CallAct::Open { ask, .. } => Some(*ask),
            _ => None,
        });
        self.engine.media_opened(ask.await, None, false);
    }
}

/// Deux amis en train de parler. Rend le numéro de l'appel.
async fn talk(lea: &Phone, tom: &Phone, id: &str) -> String {
    lea.engine.call(id.to_owned(), false).unwrap();
    lea.opens().await;
    let offer = |act: &CallAct| match act {
        CallAct::Offer { call } => Some(call.clone()),
        _ => None,
    };
    let call = lea.asked("offre", offer).await;
    assert!(lea.engine.relays().await.is_empty(), "ce serveur n'a pas de relais");
    lea.engine.described(call.clone(), Some("offre de Léa".into()));
    tom.reaches(Stage::Ringing).await;
    assert!(tom.screen.acts.lock().unwrap().is_empty());
    tom.engine.answer_call(false);
    tom.opens().await;
    let offered = tom.asked("réponse", |act| match act {
        CallAct::Answer { call, sdp } => Some((call.clone(), sdp.clone())),
        _ => None,
    });
    assert_eq!(offered.await, (call.clone(), "offre de Léa".to_owned()));
    tom.engine.described(call.clone(), Some("réponse de Tom".into()));
    let answered = lea.asked("accord", |act| match act {
        CallAct::Accept { sdp, .. } => Some(sdp.clone()),
        _ => None,
    });
    assert_eq!(answered.await, "réponse de Tom");
    for phone in [lea, tom] {
        phone.engine.call_link(call.clone(), LinkState::Connected);
        phone.reaches(Stage::Talking).await;
    }
    call
}

/// `from` appelle, et cela sonne vite chez `to`.
async fn rings(from: &Phone, to: &Phone, id: &str) {
    let start = Instant::now();
    from.engine.call(id.to_owned(), false).unwrap();
    from.opens().await;
    let offer = |act: &CallAct| match act {
        CallAct::Offer { call } => Some(call.clone()),
        _ => None,
    };
    from.engine.described(from.asked("offre", offer).await, Some("offre".into()));
    to.reaches(Stage::Ringing).await;
    assert!(start.elapsed() < Duration::from_secs(6), "{:?}", start.elapsed());
}

/// Les lignes d'appel de la discussion.
async fn lines(phone: &Phone, id: &str) -> Vec<(bool, Outcome)> {
    let page = phone.engine.messages(id.to_owned(), None).await.unwrap();
    let calls = page.messages.into_iter().filter_map(|message| match message.content {
        Content::Call { video, outcome } => Some((video, outcome)),
        _ => None,
    });
    calls.collect()
}

async fn has_line(phone: &Phone, id: &str) -> Vec<(bool, Outcome)> {
    for _ in 0..200 {
        let found = lines(phone, id).await;
        if !found.is_empty() {
            return found;
        }
        sleep(Duration::from_millis(25)).await;
    }
    panic!("pas de ligne");
}

#[tokio::test(flavor = "multi_thread")]
async fn two_friends_talk_and_the_call_leaves_a_line() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    let call = talk(&lea, &tom, &id).await;
    tom.engine.toggle_micro();
    let muted = tom.asked("muet", |act| match act {
        CallAct::Send { micro: false, camera, .. } => Some(*camera),
        _ => None,
    });
    assert!(!muted.await);
    lea.engine.call_told(call, LinkTold::Media { micro: false, camera: false });
    lea.eventually("Tom est muet", |screen| {
        screen.call.lock().unwrap().as_ref().is_some_and(|call| !call.friend_micro)
    })
    .await;
    sleep(Duration::from_millis(1_100)).await;
    tom.engine.hang_up();
    lea.reaches(Stage::Over).await;
    assert_eq!(lea.screen.call.lock().unwrap().as_ref().unwrap().reason, Some(Reason::Ended));
    for phone in [&lea, &tom] {
        phone.asked("tout refermer", |act| (*act == CallAct::Release).then_some(())).await;
        let found = has_line(phone, &id).await;
        assert!(matches!(found[..], [(false, Outcome::Answered { seconds: 1..=3 })]), "{found:?}");
    }
    lea.eventually("la fin s'efface", |screen| screen.call.lock().unwrap().is_none()).await;
}

/// Un nouvel appareil relit chaque discussion, et doit écouter pendant ce temps.
#[tokio::test(flavor = "multi_thread")]
async fn a_call_rings_while_the_engine_reads_a_page_that_never_comes() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    tom.write(&id, "Bonjour").await;
    lea.receives("Bonjour").await;
    server.no_pages.store(true, Ordering::SeqCst);
    let dir = TempDir::new().unwrap();
    let tablet = server.open(dir.path()).await;
    tablet.engine.set_active(true);
    let account = lea.engine.account().await.unwrap().id;
    tablet.engine.login(account, PASSWORD.to_owned()).await.unwrap();
    // Le temps d'entrer dans la discussion, et de commencer à la relire.
    sleep(Duration::from_secs(1)).await;
    rings(&tom, &tablet, &id).await;
    server.no_pages.store(false, Ordering::SeqCst);
    tablet.engine.decline_call();
    tom.write(&id, "Tu dormais ?").await;
    tablet.receives("Tu dormais ?").await;
    // D'avant son arrivée : seule la relecture interrompue pouvait le lui apprendre.
    for _ in 0..200 {
        let kept = tablet.engine.kept(id.clone()).await.unwrap().messages;
        if kept.iter().any(|one| one.text == "Bonjour") {
            return;
        }
        sleep(Duration::from_millis(25)).await;
    }
    panic!("la relecture n'est pas reprise");
}

/// Un message fait sortir de l'attente : il faut s'y remettre malgré la longue demande.
#[tokio::test(flavor = "multi_thread")]
async fn a_call_rings_behind_a_page_that_never_comes() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    server.no_pages.store(true, Ordering::SeqCst);
    let (engine, asked) = (lea.engine.clone(), id.clone());
    let page = tokio::spawn(async move { engine.messages(asked, None).await });
    sleep(Duration::from_millis(200)).await;
    tom.write(&id, "Je t'appelle").await;
    rings(&tom, &lea, &id).await;
    server.no_pages.store(false, Ordering::SeqCst);
    assert!(!page.await.unwrap().unwrap().messages.is_empty(), "la demande coupée est refaite");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_cut_by_a_closed_app_has_its_line() {
    let server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    talk(&lea, &tom, &id).await;
    sleep(Duration::from_millis(200)).await;
    drop(lea);
    sleep(Duration::from_millis(300)).await;
    let lea = server.open(dirs[0].path()).await;
    assert_eq!(lea.stage(), None);
    lea.engine.set_active(true);
    assert!(matches!(has_line(&tom, &id).await[..], [(false, Outcome::Answered { .. })]));
    drop(lea);
    sleep(Duration::from_millis(300)).await;
    let lea = server.open(dirs[0].path()).await;
    lea.engine.set_active(true);
    sleep(Duration::from_millis(500)).await;
    assert_eq!(lines(&lea, &id).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_friend_or_account_ends_the_call() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    talk(&lea, &tom, &id).await;
    tom.engine.logout().await.unwrap();
    assert_eq!(tom.stage(), None);
    tom.asked("tout refermer", |act| (*act == CallAct::Release).then_some(())).await;
    // Prévenue avant le départ.
    lea.reaches(Stage::Over).await;
    lea.engine.dismiss_call();

    let (lea, tom, id, _dirs) = server.friends().await;
    talk(&lea, &tom, &id).await;
    lea.engine.remove_friend(id.clone()).await.unwrap();
    for phone in [&lea, &tom] {
        phone.eventually("plus d'appel", |screen| screen.call.lock().unwrap().is_none()).await;
        phone.asked("tout refermer", |act| (*act == CallAct::Release).then_some(())).await;
    }
    assert!(lea.engine.call("n'importe quoi".into(), false).is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dead_server_does_not_leave_a_call_hanging() {
    let mut server = Server::start().await;
    let (lea, _tom, id, _dirs) = server.friends().await;
    server.go_away().await;
    lea.engine.call(id, true).unwrap();
    lea.opens().await;
    let offer = |act: &CallAct| match act {
        CallAct::Offer { call } => Some(call.clone()),
        _ => None,
    };
    let call = lea.asked("offre", offer).await;
    lea.engine.described(call, Some("offre".into()));
    lea.reaches(Stage::Over).await;
    assert_eq!(lea.screen.call.lock().unwrap().as_ref().unwrap().reason, Some(Reason::Failed));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_goes_on_in_the_background() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    talk(&lea, &tom, &id).await;
    lea.engine.set_active(false);
    sleep(Duration::from_millis(500)).await;
    tom.engine.hang_up();
    lea.reaches(Stage::Over).await;
    // Ensuite, elle ne demande plus rien.
    sleep(Duration::from_millis(500)).await;
    tom.engine.set_active(false);
    sleep(Duration::from_millis(500)).await;
    let before = server.requests.load(Ordering::SeqCst);
    sleep(Duration::from_millis(500)).await;
    assert_eq!(server.requests.load(Ordering::SeqCst), before);
    tom.engine.set_active(true);
    tom.write(&id, "tu es là ?").await;
    sleep(Duration::from_millis(500)).await;
    let told = |screen: &support::Screen| screen.has("tu es là ?");
    assert!(!told(&lea.screen));
    lea.engine.set_active(true);
    lea.eventually("reçu au retour", told).await;
}
