//! L'app vue par une interface : connectée ou non, et ce qu'elle garde.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use messagerie_core::{Client, Error};
use support::{Cut, InProcess, TestServer};

const PASSWORD: &str = "trois chats dorment";
const NEW_PASSWORD: &str = "quatre chiens courent";
const LINUX: &str = "Chrome sur Linux";
const IPHONE: &str = "Safari sur iPhone";

/// Une app où Léa vient de créer son compte, avec son ID et son code.
async fn registered(connection: &InProcess) -> (Client<InProcess>, String, String) {
    let mut client = Client::open(connection.clone(), None);
    client.register("Léa", PASSWORD, LINUX).await.unwrap();
    let account = client.account().unwrap();
    let id = account.account_id.to_string();
    let code = account.unconfirmed_code.as_ref().unwrap().reveal();
    (client, id, code)
}

#[tokio::test]
async fn account_is_kept_between_launches() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let new = Client::open(home.clone(), None);
    assert!(new.account().is_none() && new.saved().is_none());

    let (client, id, code) = registered(&home).await;
    assert_ne!(client.revision(), new.revision(), "il y a quelque chose à enregistrer");
    let mut reopened = Client::open(home.clone(), Some(&client.saved().unwrap()));
    let account = reopened.account().unwrap();
    assert_eq!(account.account_id.to_string(), id);
    assert_eq!(account.unconfirmed_code.as_ref().unwrap().reveal(), code);
    assert_eq!(reopened.devices().await.unwrap().len(), 1);

    assert!(Client::open(home, Some(b"abime")).account().is_none());
}

#[tokio::test]
async fn code_is_forgotten_once_confirmed() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (mut client, _, code) = registered(&home).await;
    let before = client.revision();
    client.confirm_code();
    assert_ne!(client.revision(), before);
    assert_eq!(client.account().unwrap().unconfirmed_code, None);
    let saved = String::from_utf8_lossy(&client.saved().unwrap()).into_owned();
    assert!(!saved.contains(&code));
}

#[tokio::test]
async fn disconnected_device_forgets_everything() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (mut computer, id, _) = registered(&home).await;
    let mut phone = Client::open(home.clone(), None);
    phone.login(&id, PASSWORD, IPHONE).await.unwrap();

    let lost = phone.devices().await.unwrap()[1].id.to_string();
    phone.disconnect(&lost).await.unwrap();
    let before = computer.revision();
    assert_eq!(computer.devices().await.unwrap_err(), Error::SessionRevoked);
    assert_ne!(computer.revision(), before);
    assert!(computer.account().is_none() && computer.saved().is_none());
    assert_eq!(computer.devices().await.unwrap_err(), Error::SessionRevoked);
}

#[tokio::test]
async fn logout_forgets_everything_even_if_already_disconnected() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (mut client, _, _) = registered(&home).await;
    let saved = client.saved().unwrap();
    let mut copy = Client::open(home.clone(), Some(&saved));
    for client in [&mut client, &mut copy] {
        client.logout().await.unwrap();
        assert!(client.account().is_none() && client.saved().is_none());
    }
    let mut stolen_copy = Client::open(home, Some(&saved));
    assert_eq!(stolen_copy.devices().await.unwrap_err(), Error::SessionRevoked);
}

#[tokio::test]
async fn a_network_failure_changes_nothing() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (client, id, _) = registered(&home).await;

    let tunnel = Cut::new(home, "/v1/devices", false);
    let mut client = Client::open(tunnel, Some(&client.saved().unwrap()));
    let before = client.revision();
    assert_eq!(client.devices().await.unwrap_err(), Error::Network);
    assert_eq!(client.revision(), before);
    assert_eq!(client.account().unwrap().account_id.to_string(), id);
}

#[tokio::test]
async fn changing_the_password_does_not_list_this_device_twice() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (mut computer, id, code) = registered(&home).await;
    let mut phone = Client::open(home, None);
    phone.login(&id, PASSWORD, IPHONE).await.unwrap();

    computer.recover(&id, &code, NEW_PASSWORD, LINUX).await.unwrap();
    computer.close_replaced().await;
    let listed = computer.devices().await.unwrap();
    let names: Vec<_> = listed.iter().map(|device| device.name.as_deref().unwrap()).collect();
    assert_eq!(names, [LINUX, IPHONE]);
    assert!(phone.devices().await.is_ok(), "les autres appareils restent connectés");
}

// L'app peut être fermée à tout moment : ce qui est sur le disque doit marcher.
#[tokio::test]
async fn the_old_session_works_until_the_new_one_is_saved() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (mut client, id, code) = registered(&home).await;
    let saved = client.saved().unwrap();
    let reopened = || Client::open(home.clone(), Some(&saved));

    client.recover(&id, &code, NEW_PASSWORD, LINUX).await.unwrap();
    assert!(reopened().devices().await.is_ok());
    client.close_replaced().await;
    assert_eq!(reopened().devices().await.unwrap_err(), Error::SessionRevoked);
    assert_eq!(client.devices().await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_mistake_keeps_the_current_account() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (mut client, id, _) = registered(&home).await;
    let wrong_code = "2345-6789-ABCD-EFGH-JKMN-PQRS";
    let refused = client.recover(&id, wrong_code, NEW_PASSWORD, LINUX).await.unwrap_err();
    assert_eq!(refused, Error::InvalidCredentials);
    assert!(client.devices().await.is_ok());
    assert_eq!(client.disconnect("pas un appareil").await.unwrap_err(), Error::Server);
}
