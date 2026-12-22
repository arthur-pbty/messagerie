//! Le noyau des apps contre le vrai serveur.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_core::{DeviceState, Error, Method, Request, Transport, register};
use serde_json::{Value, json};
use support::{InProcess, Recording, Tampers, TestServer, Waits};

const PASSWORD: &str = "trois chats dorment";
const LINUX: &str = "Chrome sur Linux";

#[tokio::test]
async fn register_gives_an_id_and_a_recovery_code() {
    let server = TestServer::start();
    let state = register(&server.visitor("203.0.113.1"), "Léa", PASSWORD, LINUX).await.unwrap();
    assert_eq!(state.name, "Léa");
    assert!(state.unconfirmed_code.is_some());

    let saved = DeviceState::from_bytes(&state.to_bytes()).unwrap();
    assert_eq!(saved.account_id, state.account_id);
    assert_eq!(saved.name, state.name);
    assert_eq!(saved.identity_key, state.identity_key);
    assert_eq!(saved.unconfirmed_code, state.unconfirmed_code);
    assert!(DeviceState::from_bytes(b"abime").is_none());
}

#[tokio::test]
async fn two_people_can_share_a_name() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let one = register(&home, "Léa", PASSWORD, LINUX).await.unwrap();
    let other = register(&home, "Léa", PASSWORD, LINUX).await.unwrap();
    assert_eq!(one.name, other.name);
    assert_ne!(one.account_id, other.account_id);
}

#[tokio::test]
async fn names_are_checked() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let state = register(&home, "  Zoé 🌻 ", PASSWORD, LINUX).await.unwrap();
    assert_eq!(state.name, "Zoé 🌻");
    assert!(register(&home, &"é".repeat(40), PASSWORD, LINUX).await.is_ok());

    let too_long = "é".repeat(41);
    for name in ["", "   ", "\u{200b}", &too_long, "a\u{202e}b", "a\u{2066}b", "a\nb", "a\0b"] {
        let refused = register(&home, name, PASSWORD, LINUX).await.unwrap_err();
        assert_eq!(refused, Error::InvalidName, "{name:?}");
    }
}

#[tokio::test]
async fn weak_passwords_never_leave_the_device() {
    let server = TestServer::start();
    let home = Recording::new(server.visitor("203.0.113.1"));
    let refused = register(&home, "Margaux", "Margaux2010!", LINUX).await.unwrap_err();
    assert_eq!(refused.code(), "password_only_name");
    assert!(home.exchanges().is_empty());
}

#[tokio::test]
async fn server_never_sees_the_secrets() {
    let server = TestServer::start();
    let home = Recording::new(server.visitor("203.0.113.1"));
    let (name, device) = ("Théophile-Gustave", "Téléphone de Gustave");
    let state = register(&home, name, PASSWORD, device).await.unwrap();
    let code = state.unconfirmed_code.as_ref().unwrap().reveal();

    let mut seen = Vec::new();
    for (request, _) in home.exchanges() {
        seen.extend_from_slice(request.path.as_bytes());
        seen.extend_from_slice(&request.body);
        decode_strings(&serde_json::from_slice(&request.body).unwrap(), &mut seen);
    }
    let mut stored = Vec::new();
    for file in std::fs::read_dir(server.data_dir.path()).unwrap() {
        stored.extend(std::fs::read(file.unwrap().path()).unwrap());
    }

    let id = state.account_id.to_string();
    assert!(contains(&seen, &id) && contains(&stored, &id), "la recherche doit trouver l'ID");
    for secret in [name, device, PASSWORD, &code, &code.replace('-', "")] {
        assert!(!contains(&seen, secret), "envoyé : {secret}");
        assert!(!contains(&stored, secret), "stocké : {secret}");
    }
}

#[tokio::test]
async fn server_cannot_tell_a_short_name_from_a_long_one() {
    let server = TestServer::start();
    let mut sizes = Vec::new();
    for name in ["Zo", "Marie-Antoinette de la Tour"] {
        let home = Recording::new(server.visitor("203.0.113.1"));
        register(&home, name, PASSWORD, LINUX).await.unwrap();
        sizes.push(home.exchange("/v1/register/finish").0.body.len());
    }
    assert_eq!(sizes[0], sizes[1]);
}

#[tokio::test]
async fn registration_expires_after_5_minutes() {
    let server = TestServer::start();
    let slow = |seconds| Waits {
        inner: server.visitor("203.0.113.1"),
        clock: server.clock.clone(),
        before: "/v1/register/finish",
        seconds,
    };
    assert!(register(&slow(299), "Léa", PASSWORD, LINUX).await.is_ok());
    let refused = register(&slow(301), "Léa", PASSWORD, LINUX).await.unwrap_err();
    assert_eq!(refused, Error::Expired);
}

#[tokio::test]
async fn registration_cannot_be_replayed() {
    let server = TestServer::start();
    let home = Recording::new(server.visitor("203.0.113.1"));
    register(&home, "Léa", PASSWORD, LINUX).await.unwrap();
    let (finish, _) = home.exchange("/v1/register/finish");
    let replayed = home.send(finish).await.unwrap();
    assert_eq!((replayed.status, code(&replayed.body)), (410, "expired".into()));
}

#[tokio::test]
async fn mismatched_certificates_are_refused() {
    let server = TestServer::start();
    let edits: [fn(&mut Value); 3] = [
        |body| body["identity_key"] = json!(URL_SAFE_NO_PAD.encode([9; 32])),
        |body| body["device"]["certificate"]["account_id"] = json!("2345-6789"),
        |body| body["device"]["certificate"]["device_id"] = json!(URL_SAFE_NO_PAD.encode([9; 16])),
    ];
    for edit in edits {
        let inner = server.visitor("203.0.113.1");
        let tampered = Tampers { inner, path: "/v1/register/finish", edit };
        let refused = register(&tampered, "Léa", PASSWORD, LINUX).await.unwrap_err();
        assert_eq!(refused, Error::Server);
    }
    let accounts: i64 =
        server.database().query_row("SELECT count(*) FROM accounts", [], |row| row.get(0)).unwrap();
    assert_eq!(accounts, 0);
}

#[tokio::test]
async fn nonsense_gets_a_clear_refusal() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let post = |path: &str, body: Vec<u8>| Request {
        method: Method::Post,
        path: path.into(),
        token: None,
        body,
    };
    let huge = serde_json::to_vec(&json!({ "opaque": "A".repeat(65 * 1024) })).unwrap();
    for body in [b"{}".to_vec(), b"pas du json".to_vec(), br#"{"opaque":"AAAA"}"#.to_vec(), huge] {
        let refused = home.send(post("/v1/register/start", body)).await.unwrap();
        assert_eq!((refused.status, code(&refused.body)), (400, "invalid_request".into()));
    }
    let lost = home.send(post("/v1/nulle-part", b"{}".to_vec())).await.unwrap();
    assert_eq!((lost.status, code(&lost.body)), (404, "not_found".into()));
}

#[tokio::test]
async fn twelve_people_can_register_from_one_wifi() {
    let server = TestServer::start();
    let wifi = server.visitor("203.0.113.1");
    for guest in 1..=12 {
        let registered = register(&wifi, &format!("Invité {guest}"), PASSWORD, LINUX).await;
        assert!(registered.is_ok(), "invité {guest} : {registered:?}");
    }
}

#[tokio::test]
async fn floods_are_refused() {
    let server = TestServer::start();
    let flooder = server.visitor("203.0.113.1");
    use_up_registrations(&flooder).await;
    let refused = register(&flooder, "Léa", PASSWORD, LINUX).await.unwrap_err();
    assert_eq!(refused, Error::RateLimited);
    assert!(register(&server.visitor("203.0.113.2"), "Léa", PASSWORD, LINUX).await.is_ok());

    server.clock.advance(300);
    assert!(register(&flooder, "Léa", PASSWORD, LINUX).await.is_ok());
    let refused = register(&flooder, "Léa", PASSWORD, LINUX).await.unwrap_err();
    assert_eq!(refused, Error::RateLimited);
}

#[tokio::test]
async fn forged_forwarded_header_changes_nothing() {
    let server = TestServer::start();
    let flooder = server.visitor("203.0.113.1");
    use_up_registrations(&flooder).await;
    let forged = flooder.forwarded_for("198.51.100.1");
    let refused = register(&forged, "Léa", PASSWORD, LINUX).await.unwrap_err();
    assert_eq!(refused, Error::RateLimited);
}

// Le proxy ajoute la vraie adresse à la fin de ce que le visiteur a pu écrire.
#[tokio::test]
async fn behind_a_proxy_only_the_last_address_counts() {
    let server = TestServer::behind_a_proxy();
    let proxy = server.visitor("127.0.0.1");
    use_up_registrations(&proxy.forwarded_for("203.0.113.1")).await;

    let forged = proxy.forwarded_for("198.51.100.1, 203.0.113.1");
    let refused = register(&forged, "Léa", PASSWORD, LINUX).await.unwrap_err();
    assert_eq!(refused, Error::RateLimited);
    let neighbour = proxy.forwarded_for("203.0.113.2");
    assert!(register(&neighbour, "Léa", PASSWORD, LINUX).await.is_ok());
}

/// Commence vingt inscriptions depuis la même adresse, sans les finir.
async fn use_up_registrations(connection: &InProcess) {
    let recording = Recording::new(connection.clone());
    register(&recording, "Léa", PASSWORD, LINUX).await.unwrap();
    let (start, _) = recording.exchange("/v1/register/start");
    for _ in 1..20 {
        assert_eq!(connection.send(start.clone()).await.unwrap().status, 200);
    }
}

fn code(body: &[u8]) -> String {
    let body: Value = serde_json::from_slice(body).unwrap();
    body["code"].as_str().unwrap().to_owned()
}

/// Ajoute chaque texte codé en base64url, une fois décodé.
fn decode_strings(value: &Value, decoded: &mut Vec<u8>) {
    match value {
        Value::String(text) => decoded.extend(URL_SAFE_NO_PAD.decode(text).unwrap_or_default()),
        Value::Array(items) => items.iter().for_each(|item| decode_strings(item, decoded)),
        Value::Object(fields) => fields.values().for_each(|field| decode_strings(field, decoded)),
        _ => {}
    }
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle.as_bytes())
}
