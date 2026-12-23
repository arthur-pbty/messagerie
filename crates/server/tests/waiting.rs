//! Les nouveautés arrivent toutes seules, sans redemander sans arrêt.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use std::time::Duration;

use messagerie_core::{Client, Error, Waiter};
use messagerie_proto::ConversationId;
use support::{Disk, InProcess, TestServer, open};
use tokio::time::{Instant, sleep, timeout};

const PASSWORD: &str = "trois chats dorment";
const AT_ONCE: Duration = Duration::from_secs(1);
const A_WHILE: Duration = Duration::from_millis(300);

type App = Client<InProcess, Disk>;

async fn new_account(server: &TestServer, name: &str) -> App {
    let mut app = open(server.visitor("203.0.113.1"), &Disk::default()).await;
    app.register(name, PASSWORD, "Chrome").await.unwrap();
    app
}

async fn befriend(inviter: &mut App, invited: &mut App) -> ConversationId {
    let secret = inviter.invite().await.unwrap().secret;
    invited.open_invitation(&secret).await.unwrap();
    invited.accept_invitation().await.unwrap()
}

/// Fait tout ce qu'il y a à faire, puis rend de quoi attendre la suite.
async fn caught_up(server: &TestServer, app: &mut App) -> Waiter<InProcess> {
    while app.sync().await.unwrap().more {}
    waiter(server, app)
}

fn waiter(server: &TestServer, app: &App) -> Waiter<InProcess> {
    app.waiter(server.visitor("203.0.113.1")).unwrap()
}

/// Attend, provoque une nouveauté, et vérifie que la réponse la suit aussitôt.
async fn woken_by<R>(
    waiter: Waiter<InProcess>,
    news: impl Future<Output = R>,
) -> (Result<(), Error>, R) {
    let start = Instant::now();
    let waiting = async { (waiter.wait().await, start.elapsed()) };
    let arriving = async {
        sleep(A_WHILE).await;
        (news.await, start.elapsed())
    };
    let ((answer, answered), (news, arrived)) = tokio::join!(waiting, arriving);
    assert!(answered >= A_WHILE, "réponse sans nouveauté, après {answered:?}");
    assert!(answered < arrived + AT_ONCE, "arrivée à {arrived:?}, réponse à {answered:?}");
    (answer, news)
}

#[tokio::test]
async fn a_message_wakes_the_friend_at_once() {
    let server = TestServer::start();
    let mut lea = new_account(&server, "Léa").await;
    let mut zoe = new_account(&server, "Zoé").await;

    // Un lien accepté se voit aussi tout de suite.
    let waiter = waiter(&server, &lea);
    let (answer, id) = woken_by(waiter, befriend(&mut lea, &mut zoe)).await;
    assert_eq!(answer, Ok(()));
    for _ in 0..2 {
        caught_up(&server, &mut lea).await;
        caught_up(&server, &mut zoe).await;
    }

    let waiter = caught_up(&server, &mut zoe).await;
    lea.compose(&id, "coucou").await.unwrap();
    let (answer, _) = woken_by(waiter, caught_up(&server, &mut lea)).await;
    assert_eq!(answer, Ok(()));
    let mut received = 0;
    loop {
        let update = zoe.sync().await.unwrap();
        received += update.messages.len() + update.reload.len();
        if !update.more {
            break;
        }
    }
    assert!(received > 0, "le message est là");
}

#[tokio::test(start_paused = true)]
async fn nothing_new_answers_after_25_seconds() {
    let server = TestServer::start();
    let mut lea = new_account(&server, "Léa").await;
    let waiter = caught_up(&server, &mut lea).await;
    let start = Instant::now();
    assert_eq!(waiter.wait().await, Ok(()));
    let waited = start.elapsed();
    assert!((25..26).contains(&waited.as_secs()), "{waited:?}");
}

#[tokio::test]
async fn news_from_just_before_is_not_missed() {
    let server = TestServer::start();
    let mut lea = new_account(&server, "Léa").await;
    let mut zoe = new_account(&server, "Zoé").await;
    let before = waiter(&server, &lea);
    befriend(&mut lea, &mut zoe).await;
    assert_eq!(timeout(AT_ONCE, before.wait()).await, Ok(Ok(())));

    // Une base ramenée en arrière : la version connue n'existe plus.
    let ahead = caught_up(&server, &mut lea).await;
    server.database().execute("UPDATE accounts SET version = 0", []).unwrap();
    assert_eq!(timeout(AT_ONCE, ahead.wait()).await, Ok(Ok(())));
}

#[tokio::test]
async fn a_disconnected_device_is_told_at_once() {
    let server = TestServer::start();
    let mut lea = new_account(&server, "Léa").await;
    let account = lea.account().unwrap().account_id.to_string();
    let mut tablet = open(server.visitor("203.0.113.1"), &Disk::default()).await;
    tablet.login(&account, PASSWORD, "Safari").await.unwrap();
    let home = server.visitor("203.0.113.1");
    assert!(open(home.clone(), &Disk::default()).await.waiter(home).is_none());

    let waiter = caught_up(&server, &mut tablet).await;
    let device = lea.devices().await.unwrap().remove(1).id.to_string();
    let (answer, disconnected) = woken_by(waiter, lea.disconnect(&device)).await;
    assert_eq!((answer, disconnected), (Err(Error::SessionRevoked), Ok(())));
    assert_eq!(tablet.sync().await.err(), Some(Error::SessionRevoked));
    assert!(tablet.account().is_none(), "cet appareil a tout oublié");
}
