//! L'app vue par une interface : connectée ou non, et ce qu'elle garde.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use messagerie_core::{Client, Error, Method, NetworkError, Request, Response, Transport};
use support::{Cut, Disk, InProcess, Recording, TestServer};

const PASSWORD: &str = "trois chats dorment";
const NEW_PASSWORD: &str = "quatre chiens courent";
const LINUX: &str = "Chrome sur Linux";
const IPHONE: &str = "Safari sur iPhone";

async fn open<T: Transport>(connection: T, disk: &Disk) -> Client<T, Disk> {
    Client::open(connection, disk.clone()).await.unwrap()
}

/// Une app où Léa vient de créer son compte, avec son ID et son code.
async fn registered(
    connection: &InProcess,
    disk: &Disk,
) -> (Client<InProcess, Disk>, String, String) {
    let mut client = open(connection.clone(), disk).await;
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
    let disk = Disk::default();
    assert!(open(home.clone(), &disk).await.account().is_none());
    assert!(disk.records().is_empty());

    let (client, id, code) = registered(&home, &disk).await;
    assert!(!client.unsaved());
    let mut reopened = open(home.clone(), &disk).await;
    let account = reopened.account().unwrap();
    assert_eq!(account.account_id.to_string(), id);
    assert_eq!(account.unconfirmed_code.as_ref().unwrap().reveal(), code);
    assert_eq!(reopened.devices().await.unwrap().len(), 1);

    let damaged = Disk::with([("state".to_owned(), b"abime".to_vec())]);
    assert!(open(home, &damaged).await.account().is_none());
}

#[tokio::test]
async fn code_is_forgotten_once_confirmed() {
    let server = TestServer::start();
    let disk = Disk::default();
    let (mut client, _, code) = registered(&server.visitor("203.0.113.1"), &disk).await;
    let saved = || String::from_utf8_lossy(&disk.records()["state"]).into_owned();
    let before = saved();
    client.confirm_code().await;
    assert_eq!(client.account().unwrap().unconfirmed_code, None);
    assert_ne!(saved(), before);
    assert!(!saved().contains(&code));
}

#[tokio::test]
async fn a_revoked_session_erases_every_record() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let disk = Disk::default();
    let (mut computer, id, _) = registered(&home, &disk).await;
    disk.set("ce que Client ne connaît pas", Some(b"un secret"));
    let mut phone = open(home.clone(), &Disk::default()).await;
    phone.login(&id, PASSWORD, IPHONE).await.unwrap();

    let lost = phone.devices().await.unwrap()[1].id.to_string();
    phone.disconnect(&lost).await.unwrap();
    assert_eq!(computer.devices().await.unwrap_err(), Error::SessionRevoked);
    assert!(computer.account().is_none() && disk.records().is_empty());
    assert_eq!(computer.devices().await.unwrap_err(), Error::SessionRevoked);
}

#[tokio::test]
async fn logout_forgets_everything_even_if_already_disconnected() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let disk = Disk::default();
    let (mut client, _, _) = registered(&home, &disk).await;
    let (copy_disk, stolen_disk) = (Disk::with(disk.records()), Disk::with(disk.records()));
    let mut copy = open(home.clone(), &copy_disk).await;
    for (client, disk) in [(&mut client, disk), (&mut copy, copy_disk)] {
        client.logout().await.unwrap();
        assert!(client.account().is_none() && disk.records().is_empty());
    }
    let mut stolen_copy = open(home, &stolen_disk).await;
    assert_eq!(stolen_copy.devices().await.unwrap_err(), Error::SessionRevoked);
}

#[tokio::test]
async fn a_network_failure_changes_nothing() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let disk = Disk::default();
    let (_, id, _) = registered(&home, &disk).await;

    let before = disk.records();
    let mut client = open(Cut::new(home, "/v1/devices", false), &disk).await;
    assert_eq!(client.devices().await.unwrap_err(), Error::Network);
    assert_eq!(disk.records(), before);
    assert_eq!(client.account().unwrap().account_id.to_string(), id);
}

#[tokio::test]
async fn changing_the_password_does_not_list_this_device_twice() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (mut computer, id, code) = registered(&home, &Disk::default()).await;
    let mut phone = open(home, &Disk::default()).await;
    phone.login(&id, PASSWORD, IPHONE).await.unwrap();

    computer.recover(&id, &code, NEW_PASSWORD, LINUX).await.unwrap();
    let listed = computer.devices().await.unwrap();
    let names: Vec<_> = listed.iter().map(|device| device.name.as_deref().unwrap()).collect();
    assert_eq!(names, [LINUX, IPHONE]);
    assert!(phone.devices().await.is_ok(), "les autres appareils restent connectés");
}

/// Note ce qui est sur le disque au moment où une connexion est fermée.
#[derive(Clone)]
struct Watches {
    inner: InProcess,
    disk: Disk,
    seen: Arc<Mutex<Vec<Disk>>>,
}

#[async_trait]
impl Transport for Watches {
    async fn send(&self, request: Request) -> Result<Response, NetworkError> {
        if request.method == Method::Delete {
            self.seen.lock().unwrap().push(Disk::with(self.disk.records()));
        }
        self.inner.send(request).await
    }
}

// L'app peut être fermée à tout moment : ce qui est sur le disque doit marcher.
#[tokio::test]
async fn the_new_session_is_saved_before_the_old_is_closed() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let disk = Disk::default();
    let (_, id, code) = registered(&home, &disk).await;

    let watches = Watches { inner: home.clone(), disk: disk.clone(), seen: Arc::default() };
    let mut client = open(watches.clone(), &disk).await;
    client.recover(&id, &code, NEW_PASSWORD, LINUX).await.unwrap();
    let seen = std::mem::take(&mut *watches.seen.lock().unwrap());
    let [then] = seen.as_slice() else { panic!("une seule connexion fermée") };
    assert_eq!(open(home, then).await.devices().await.unwrap().len(), 1);
}

#[tokio::test]
async fn the_old_session_stays_open_until_the_new_one_is_saved() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let disk = Disk::default();
    let (_, id, code) = registered(&home, &disk).await;

    let recording = Recording::new(home.clone());
    let mut client = open(recording.clone(), &disk).await;
    disk.refuse_writes(true);
    client.recover(&id, &code, NEW_PASSWORD, LINUX).await.unwrap();
    assert!(client.unsaved());
    assert!(recording.exchanges().iter().all(|(request, _)| request.method != Method::Delete));
    assert!(open(home.clone(), &disk).await.devices().await.is_ok());

    disk.refuse_writes(false);
    assert_eq!(client.devices().await.unwrap().len(), 1);
    assert_eq!(open(home, &disk).await.devices().await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_full_disk_never_hides_the_recovery_code() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let disk = Disk::default();
    disk.refuse_writes(true);
    let (mut client, id, code) = registered(&home, &disk).await;
    assert_eq!(code.len(), "2345-6789-ABCD-EFGH-JKMN-PQRS".len());
    assert!(client.unsaved() && disk.records().is_empty());

    disk.refuse_writes(false);
    client.devices().await.unwrap();
    assert!(!client.unsaved());
    let reopened = open(home, &disk).await;
    assert_eq!(reopened.account().unwrap().account_id.to_string(), id);
}

#[tokio::test]
async fn recovering_another_account_erases_the_first() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (_, other_id, other_code) = registered(&home, &Disk::default()).await;
    let disk = Disk::default();
    let (mut client, id, code) = registered(&home, &disk).await;
    disk.set("invitation", Some(b"en attente"));

    client.recover(&id, &code, NEW_PASSWORD, LINUX).await.unwrap();
    assert!(disk.records().contains_key("invitation"), "même compte : rien n'est perdu");
    client.recover(&other_id, &other_code, NEW_PASSWORD, LINUX).await.unwrap();
    assert_eq!(disk.records().keys().collect::<Vec<_>>(), ["state"]);
    assert_eq!(client.account().unwrap().account_id.to_string(), other_id);
}

#[tokio::test]
async fn a_mistake_keeps_the_current_account() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (mut client, id, _) = registered(&home, &Disk::default()).await;
    let wrong_code = "2345-6789-ABCD-EFGH-JKMN-PQRS";
    let refused = client.recover(&id, wrong_code, NEW_PASSWORD, LINUX).await.unwrap_err();
    assert_eq!(refused, Error::InvalidCredentials);
    assert!(client.devices().await.is_ok());
    assert_eq!(client.disconnect("pas un appareil").await.unwrap_err(), Error::Server);
}
