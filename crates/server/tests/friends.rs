//! Devenir amis grâce à un lien, se donner un surnom, se retirer.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_core::{Client, Error, Request, Status, Transport};
use messagerie_proto::{AccountId, ConversationId};
use serde_json::Value;
use support::{Cut, Disk, InProcess, Recording, Tampers, TestServer, open};

const PASSWORD: &str = "trois chats dorment";
const LINUX: &str = "Chrome sur Linux";
const IPHONE: &str = "Safari sur iPhone";
const HOME: &str = "203.0.113.1";

type App<T = InProcess> = Client<T, Disk>;

/// Quelqu'un qui vient de créer son compte.
async fn person(server: &TestServer, name: &str) -> App {
    person_on(server.visitor(HOME), &Disk::default(), name).await
}

async fn person_on<T: Transport>(connection: T, disk: &Disk, name: &str) -> App<T> {
    let mut app = open(connection, disk).await;
    app.register(name, PASSWORD, LINUX).await.unwrap();
    app
}

async fn other_device<T: Transport>(server: &TestServer, app: &App<T>) -> App {
    let mut device = open(server.visitor(HOME), &Disk::default()).await;
    device.login(&id(app).to_string(), PASSWORD, IPHONE).await.unwrap();
    device
}

fn id<T: Transport>(app: &App<T>) -> AccountId {
    app.account().unwrap().account_id
}

/// Le lien d'un inconnu.
async fn max_link(server: &TestServer) -> String {
    person(server, "Max").await.invite().await.unwrap().secret
}

async fn accept(app: &mut App<impl Transport>, secret: &str) -> ConversationId {
    app.open_invitation(secret).await.unwrap();
    app.accept_invitation().await.unwrap()
}

async fn befriend(inviter: &mut App, invited: &mut App) -> ConversationId {
    let secret = inviter.invite().await.unwrap().secret;
    let conversation = accept(invited, &secret).await;
    inviter.refresh().await.unwrap();
    conversation
}

/// Les amis tels que l'app les montre.
fn friends<T: Transport>(app: &App<T>) -> Vec<(&str, Status)> {
    let friends = app.conversations().into_iter();
    friends
        .map(|friend| (friend.nickname.as_ref().unwrap_or(&friend.name).as_str(), friend.status))
        .collect()
}

#[tokio::test]
async fn a_link_makes_friends_on_both_sides() {
    let server = TestServer::start();
    let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let link = lea.invite().await.unwrap();
    assert_eq!((link.secret.len(), link.expires_in), (22, 600));

    let invited = zoe.open_invitation(&link.secret).await.unwrap();
    assert_eq!((invited.account_id, invited.name.as_str()), (id(&lea), "Léa"));
    assert!(friends(&zoe).is_empty(), "ouvrir le lien n'est pas l'accepter");
    let conversation = zoe.accept_invitation().await.unwrap();
    lea.refresh().await.unwrap();

    for (app, friend, name) in [(&lea, id(&zoe), "Zoé"), (&zoe, id(&lea), "Léa")] {
        let [found] = app.conversations()[..] else { panic!("un seul ami") };
        assert_eq!((found.id, found.friend, found.name.as_str()), (conversation, friend, name));
        assert_eq!((found.status, found.unread, &found.nickname), (Status::Friends, 0, &None));
    }
}

#[tokio::test]
async fn a_new_link_comes_with_the_list_of_friends() {
    let server = TestServer::start();
    let disk = Disk::default();
    let mut lea = person_on(server.visitor(HOME), &disk, "Léa").await;
    let secret = lea.invite().await.unwrap().secret;
    accept(&mut person(&server, "Zoé").await, &secret).await;

    // L'écran reconnaît la personne invitée à ce qu'elle n'était pas là avant.
    let mut reopened = open(server.visitor(HOME), &disk).await;
    assert!(friends(&reopened).is_empty());
    reopened.invite().await.unwrap();
    assert_eq!(friends(&reopened), [("Zoé", Status::Friends)]);
}

#[tokio::test]
async fn a_link_works_once() {
    let server = TestServer::start();
    let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let mut max = person(&server, "Max").await;
    let secret = lea.invite().await.unwrap().secret;
    max.open_invitation(&secret).await.unwrap();
    accept(&mut zoe, &secret).await;

    assert_eq!(max.accept_invitation().await, Err(Error::ExpiredInvitation));
    assert!(max.pending_invitation().is_none());
    assert_eq!(max.open_invitation(&secret).await.err(), Some(Error::ExpiredInvitation));
    lea.refresh().await.unwrap();
    assert_eq!(friends(&lea), [("Zoé", Status::Friends)]);
    assert!(friends(&max).is_empty());
}

#[tokio::test]
async fn a_link_lasts_10_minutes() {
    let server = TestServer::start();
    let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let mut max = person(&server, "Max").await;
    let [first, second] = [lea.invite().await, lea.invite().await].map(|link| link.unwrap());
    server.clock.advance(599);
    accept(&mut zoe, &first.secret).await;
    max.open_invitation(&second.secret).await.unwrap();

    server.clock.advance(2);
    assert_eq!(max.accept_invitation().await, Err(Error::ExpiredInvitation));
    assert_eq!(max.open_invitation(&second.secret).await.err(), Some(Error::ExpiredInvitation));
    assert_eq!(max.open_invitation("un lien coupé").await.err(), Some(Error::ExpiredInvitation));
}

#[tokio::test]
async fn someone_without_an_account_can_open_a_link() {
    let server = TestServer::start();
    let home = server.visitor(HOME);
    let mut lea = person(&server, "Léa").await;
    let secret = lea.invite().await.unwrap().secret;

    let disk = Disk::default();
    open(home.clone(), &disk).await.open_invitation(&secret).await.unwrap();
    let mut zoe = open(home.clone(), &disk).await;
    let pending = zoe.pending_invitation().unwrap();
    assert_eq!((pending.secret, pending.name.as_str()), (secret, "Léa"));
    zoe.register("Zoé", PASSWORD, LINUX).await.unwrap();

    // La page est rechargée pendant que la personne note son code.
    let mut zoe = open(home.clone(), &disk).await;
    zoe.accept_invitation().await.unwrap();
    assert_eq!(friends(&zoe), [("Léa", Status::Friends)]);
    assert!(zoe.pending_invitation().is_none());
    assert!(open(home, &disk).await.pending_invitation().is_none());
}

#[tokio::test]
async fn an_invitation_can_be_refused() {
    let server = TestServer::start();
    let mut lea = person(&server, "Léa").await;
    let secret = lea.invite().await.unwrap().secret;
    let disk = Disk::default();
    let mut zoe = person_on(server.visitor(HOME), &disk, "Zoé").await;
    zoe.open_invitation(&secret).await.unwrap();
    zoe.forget_invitation().await;
    assert!(zoe.pending_invitation().is_none() && !disk.records().contains_key("invitation"));

    // Le disque plein n'empêche pas de changer d'avis.
    disk.refuse_writes(true);
    accept(&mut zoe, &secret).await;
    assert_eq!(friends(&zoe), [("Léa", Status::Friends)]);
}

// L'app s'arrête avant, mais une app trafiquée pourrait essayer.
#[tokio::test]
async fn the_server_refuses_to_befriend_someone_with_themselves() {
    let server = TestServer::start();
    let home = Recording::new(server.visitor(HOME));
    let mut lea = person_on(home.clone(), &Disk::default(), "Léa").await;
    let secret = lea.invite().await.unwrap().secret;
    let (invitation, _) = home.exchange("/v1/invitations");
    let id = serde_json::from_slice::<Value>(&invitation.body).unwrap()["id"].clone();
    let path = format!("/v1/invitations/{}/accept", id.as_str().unwrap());
    let body = br#"{ "card": "", "contact": "" }"#.to_vec();
    let refused = home.send(Request { path, body, ..invitation }).await.unwrap();
    assert_eq!((refused.status, support::code(&refused.body)), (400, "invalid_request".into()));
    accept(&mut person(&server, "Zoé").await, &secret).await;
}

// Un appareil oublié six mois est déconnecté tout seul. Y suivre un lien ne doit
// pas obliger à le redemander.
#[tokio::test]
async fn a_link_opened_on_a_disconnected_device_is_kept() {
    let server = TestServer::start();
    let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let disk = Disk::default();
    let mut phone = open(server.visitor(HOME), &disk).await;
    phone.login(&id(&zoe).to_string(), PASSWORD, IPHONE).await.unwrap();
    let forgotten = zoe.devices().await.unwrap()[1].id.to_string();
    zoe.disconnect(&forgotten).await.unwrap();

    let secret = lea.invite().await.unwrap().secret;
    assert_eq!(phone.open_invitation(&secret).await.err(), Some(Error::SessionRevoked));
    let mut phone = open(server.visitor(HOME), &disk).await;
    phone.login(&id(&zoe).to_string(), PASSWORD, IPHONE).await.unwrap();
    phone.accept_invitation().await.unwrap();
    assert_eq!(friends(&phone), [("Léa", Status::Friends)]);

    phone.open_invitation(&max_link(&server).await).await.unwrap();
    phone.logout().await.unwrap();
    assert!(phone.pending_invitation().is_none() && disk.records().is_empty());
}

#[tokio::test]
async fn my_own_link_and_a_friend_s_link_stay_valid() {
    let server = TestServer::start();
    let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let secret = lea.invite().await.unwrap().secret;
    assert_eq!(lea.open_invitation(&secret).await.err(), Some(Error::OwnInvitation));

    // Ouvert avant de se connecter, le lien se révèle être le sien.
    let mut phone = open(server.visitor(HOME), &Disk::default()).await;
    phone.open_invitation(&secret).await.unwrap();
    phone.login(&id(&lea).to_string(), PASSWORD, IPHONE).await.unwrap();
    assert_eq!(phone.accept_invitation().await, Err(Error::OwnInvitation));
    assert!(phone.pending_invitation().is_none());

    let conversation = befriend(&mut lea, &mut zoe).await;
    let opened = zoe.open_invitation(&secret).await.err();
    assert_eq!(opened, Some(Error::AlreadyFriends(conversation)));
    assert!(zoe.pending_invitation().is_none());
    accept(&mut person(&server, "Max").await, &secret).await;
}

#[tokio::test]
async fn a_lost_answer_does_not_lose_the_friend() {
    let server = TestServer::start();
    let home = server.visitor(HOME);
    for delivered in [true, false] {
        let mut lea = person(&server, "Léa").await;
        let secret = lea.invite().await.unwrap().secret;
        let disk = Disk::default();
        person_on(home.clone(), &disk, "Zoé").await;

        let mut train = open(Cut::new(home.clone(), "/accept", delivered), &disk).await;
        train.open_invitation(&secret).await.unwrap();
        assert_eq!(train.accept_invitation().await, Err(Error::Network));
        let mut zoe = open(home.clone(), &disk).await;
        zoe.accept_invitation().await.unwrap();
        lea.refresh().await.unwrap();
        assert_eq!(friends(&zoe), [("Léa", Status::Friends)]);
        assert_eq!(friends(&lea), [("Zoé", Status::Friends)]);
    }
}

#[tokio::test]
async fn every_device_learns_about_a_friend() {
    let server = TestServer::start();
    let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let mut phone = other_device(&server, &lea).await;
    phone.refresh().await.unwrap();
    let secret = lea.invite().await.unwrap().secret;
    accept(&mut zoe, &secret).await;

    // L'ordinateur qui a créé le lien reste éteint.
    phone.refresh().await.unwrap();
    assert_eq!(friends(&phone), [("Zoé", Status::Friends)]);
    lea.refresh().await.unwrap();
    assert_eq!(friends(&lea), [("Zoé", Status::Friends)]);
    for (app, friend) in [(&lea, "Zoé"), (&zoe, "Léa")] {
        let mut tablet = other_device(&server, app).await;
        tablet.refresh().await.unwrap();
        assert_eq!(friends(&tablet), [(friend, Status::Friends)]);
    }
}

#[tokio::test]
async fn the_eleventh_link_replaces_the_oldest() {
    let server = TestServer::start();
    let mut lea = person(&server, "Léa").await;
    let mut secrets = Vec::new();
    for _ in 0..11 {
        secrets.push(lea.invite().await.unwrap().secret);
    }
    let mut zoe = open(server.visitor(HOME), &Disk::default()).await;
    assert_eq!(zoe.open_invitation(&secrets[0]).await.err(), Some(Error::ExpiredInvitation));
    for secret in &secrets[1..] {
        assert!(zoe.open_invitation(secret).await.is_ok());
    }
}

#[tokio::test]
async fn links_are_limited() {
    let server = TestServer::start();
    let mut lea = person(&server, "Léa").await;
    for _ in 0..20 {
        lea.invite().await.unwrap();
    }
    assert_eq!(lea.invite().await.err(), Some(Error::RateLimited));
    server.clock.advance(300);
    assert!(lea.invite().await.is_ok());
    assert_eq!(lea.invite().await.err(), Some(Error::RateLimited));

    let mut stranger = open(server.visitor("198.51.100.1"), &Disk::default()).await;
    let unknown = "AAECAwQFBgcICQoLDA0ODw";
    for _ in 0..60 {
        let refused = stranger.open_invitation(unknown).await.err();
        assert_eq!(refused, Some(Error::ExpiredInvitation));
    }
    assert_eq!(stranger.open_invitation(unknown).await.err(), Some(Error::RateLimited));
}

#[tokio::test]
async fn the_server_never_sees_names_nor_secrets() {
    let server = TestServer::start();
    let recording = Recording::new(server.visitor(HOME));
    let mut lea = person_on(recording.clone(), &Disk::default(), "Clémentine").await;
    let mut zoe = person_on(recording.clone(), &Disk::default(), "Théophile").await;
    let secret = lea.invite().await.unwrap().secret;
    let conversation = accept(&mut zoe, &secret).await;
    lea.refresh().await.unwrap();
    lea.set_nickname(&conversation, Some("Mon petit frère")).await.unwrap();

    let mut seen = Vec::new();
    for (request, _) in recording.exchanges() {
        seen.extend([request.path.into_bytes(), request.body]);
    }
    for file in std::fs::read_dir(server.data_dir.path()).unwrap() {
        seen.push(std::fs::read(file.unwrap().path()).unwrap());
    }
    let seen = seen.concat();
    let contains = |bytes: &[u8]| seen.windows(bytes.len()).any(|window| window == bytes);
    assert!(contains(id(&lea).to_string().as_bytes()), "on cherche au bon endroit");
    let secret_bytes = URL_SAFE_NO_PAD.decode(&secret).unwrap();
    let texts = ["Clémentine", "Théophile", "Mon petit frère", &secret].map(str::as_bytes);
    for secret in texts.into_iter().chain([&secret_bytes[..]]) {
        assert!(!contains(secret), "{}", String::from_utf8_lossy(secret));
    }
}

#[tokio::test]
async fn a_server_cannot_swap_cards() {
    for forgery in ["la carte d'un autre lien", "un autre lien entier", "la carte de l'inviteuse"] {
        let server = TestServer::start();
        let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
        let mut max = person(&server, "Max").await;
        let [for_zoe, for_max] =
            [lea.invite().await, lea.invite().await].map(|link| link.unwrap().secret);
        let db = server.database();
        let own_card: Vec<u8> =
            db.query_row("SELECT card FROM invitations", [], |row| row.get(0)).unwrap();
        accept(&mut zoe, &for_zoe).await;
        accept(&mut max, &for_max).await;

        let mut received = db
            .prepare("SELECT rowid, card, sealed_secret FROM participants WHERE card IS NOT NULL")
            .unwrap();
        let received: Vec<(i64, Vec<u8>, Vec<u8>)> = received
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let [first, second] = &received[..] else { panic!("deux cartes reçues") };
        for ((row, _, secret), (_, other_card, other_secret)) in [(first, second), (second, first)]
        {
            let (card, secret) = match forgery {
                "la carte d'un autre lien" => (other_card, secret),
                "un autre lien entier" => (other_card, other_secret),
                _ => (&own_card, secret),
            };
            let sql = "UPDATE participants SET card = ?2, sealed_secret = ?3 WHERE rowid = ?1";
            db.execute(sql, rusqlite::params![row, card, secret]).unwrap();
        }

        lea.refresh().await.unwrap();
        assert!(friends(&lea).is_empty(), "{forgery}");
        zoe.refresh().await.unwrap();
        assert_eq!(friends(&zoe), [("Léa", Status::Removed)], "{forgery}");
    }
}

#[tokio::test]
async fn removing_a_friend() {
    let server = TestServer::start();
    let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let conversation = befriend(&mut lea, &mut zoe).await;
    let mut phone = other_device(&server, &lea).await;
    phone.refresh().await.unwrap();
    assert_eq!(friends(&phone).len(), 1);

    lea.remove_friend(&conversation).await.unwrap();
    assert!(friends(&lea).is_empty());
    phone.remove_friend(&conversation).await.unwrap();
    let mut tablet = other_device(&server, &lea).await;
    for app in [&mut lea, &mut phone, &mut tablet] {
        app.refresh().await.unwrap();
        assert!(friends(app).is_empty());
    }
    assert_eq!(lea.remove_friend(&conversation).await, Err(Error::NotFriends));

    zoe.refresh().await.unwrap();
    assert_eq!(friends(&zoe), [("Léa", Status::Removed)]);
    zoe.remove_friend(&conversation).await.unwrap();
    assert!(friends(&zoe).is_empty());
}

#[tokio::test]
async fn friends_again() {
    let server = TestServer::start();
    let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let conversation = befriend(&mut lea, &mut zoe).await;
    zoe.set_nickname(&conversation, Some("Lili")).await.unwrap();

    for invited_by_zoe in [true, false] {
        lea.remove_friend(&conversation).await.unwrap();
        zoe.refresh().await.unwrap();
        assert_eq!(friends(&zoe), [("Lili", Status::Removed)]);
        let again = match invited_by_zoe {
            true => befriend(&mut zoe, &mut lea).await,
            false => befriend(&mut lea, &mut zoe).await,
        };
        assert_eq!(again, conversation);
        assert_eq!(friends(&lea), [("Zoé", Status::Friends)]);
        assert_eq!(friends(&zoe), [("Lili", Status::Friends)], "le surnom est resté");
    }
}

// Une app trafiquée ne doit pas pouvoir effacer notre discussion à distance.
#[tokio::test]
async fn an_unreadable_card_does_not_erase_an_old_friend() {
    let server = TestServer::start();
    let home = server.visitor(HOME);
    let disk = Disk::default();
    let mut lea = person_on(home.clone(), &disk, "Léa").await;
    let mut zoe = person(&server, "Zoé").await;
    let conversation = befriend(&mut lea, &mut zoe).await;
    lea.remove_friend(&conversation).await.unwrap();

    let secret = zoe.invite().await.unwrap().secret;
    let edit = |body: &mut Value| body["card"] = "AAAA".into();
    let mut tampered = open(Tampers { inner: home, path: "/accept", edit }, &disk).await;
    accept(&mut tampered, &secret).await;
    zoe.refresh().await.unwrap();
    assert_eq!(friends(&zoe), [("Léa", Status::Friends)]);
    let mut tablet = other_device(&server, &zoe).await;
    tablet.refresh().await.unwrap();
    assert_eq!(friends(&tablet), [("Léa", Status::Friends)]);
}

#[tokio::test]
async fn crossed_links_make_one_friendship() {
    let server = TestServer::start();
    let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let from_lea = lea.invite().await.unwrap().secret;
    let from_zoe = zoe.invite().await.unwrap().secret;
    lea.open_invitation(&from_zoe).await.unwrap();
    zoe.open_invitation(&from_lea).await.unwrap();
    let conversation = lea.accept_invitation().await.unwrap();
    assert_eq!(zoe.accept_invitation().await.unwrap(), conversation);
    lea.refresh().await.unwrap();
    assert_eq!(friends(&lea), [("Zoé", Status::Friends)]);
    assert_eq!(friends(&zoe), [("Léa", Status::Friends)]);
}

#[tokio::test]
async fn a_nickname_reaches_my_other_devices() {
    let server = TestServer::start();
    let home = server.visitor(HOME);
    let disk = Disk::default();
    let mut lea = person_on(home.clone(), &disk, "Léa").await;
    let mut zoe = person(&server, "Zoé").await;
    let secret = lea.invite().await.unwrap().secret;
    let conversation = accept(&mut zoe, &secret).await;

    // L'ordinateur reçoit la carte de Zoé, mais sa réponse reste en route.
    let train = Cut::new(home.clone(), "/contact", false);
    let late = train.lost.clone();
    assert_eq!(open(train, &disk).await.refresh().await, Err(Error::Network));
    let mut phone = other_device(&server, &lea).await;
    phone.refresh().await.unwrap();
    phone.set_nickname(&conversation, Some("  Mamie ")).await.unwrap();
    assert_eq!(friends(&phone), [("Mamie", Status::Friends)]);
    let late = late.lock().unwrap().take().unwrap();
    assert!(home.send(late).await.unwrap().status < 300);

    lea.refresh().await.unwrap();
    assert_eq!(friends(&lea), [("Mamie", Status::Friends)]);
    lea.set_nickname(&conversation, None).await.unwrap();
    phone.refresh().await.unwrap();
    assert_eq!(friends(&phone), [("Zoé", Status::Friends)]);
    assert_eq!(lea.set_nickname(&conversation, Some(" ")).await, Err(Error::InvalidName));
}

#[tokio::test]
async fn verification_codes_match() {
    let server = TestServer::start();
    let (mut lea, mut zoe) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let mut max = person(&server, "Max").await;
    befriend(&mut lea, &mut zoe).await;
    befriend(&mut lea, &mut max).await;
    let code = |app: &App, friend: &App| {
        let friend = id(friend);
        let conversations = app.conversations().into_iter();
        let mut found = conversations.filter(|conversation| conversation.friend == friend);
        found.next().unwrap().verification_code.clone()
    };
    let shared = code(&lea, &zoe);
    let groups: Vec<_> = shared.split(' ').collect();
    assert_eq!(groups.len(), 12);
    assert!(groups.iter().all(|group| group.len() == 5 && group.parse::<u32>().is_ok()));
    assert_eq!(shared, code(&zoe, &lea));
    assert_eq!(code(&lea, &max), code(&max, &lea));
    assert_ne!(shared, code(&lea, &max));
}
