//! Le noyau des apps contre le vrai serveur.

#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter net")]

mod support;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_core::{
    Body, Client, Device, DeviceKeys, DeviceState, Error, Message, Method, RecoveryCode, Request,
    SendState, Status, Transport, Vault, devices, disconnect, login, recover, register,
};
use messagerie_proto::ConversationId;
use serde_json::{Value, json};
use support::{Cut, Disk, InProcess, Journal, Recording, Tampers, TestServer, Waits, open};

const PASSWORD: &str = "trois chats dorment";
const NEW_PASSWORD: &str = "quatre chiens courent";
const LINUX: &str = "Chrome sur Linux";
const IPHONE: &str = "Safari sur iPhone";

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
    assert_eq!((replayed.status, support::code(&replayed.body)), (410, "expired".into()));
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
        binary: false,
    };
    let huge = serde_json::to_vec(&json!({ "opaque": "A".repeat(65 * 1024) })).unwrap();
    for body in [b"{}".to_vec(), b"pas du json".to_vec(), br#"{"opaque":"AAAA"}"#.to_vec(), huge] {
        let refused = home.send(post("/v1/register/start", body)).await.unwrap();
        assert_eq!((refused.status, support::code(&refused.body)), (400, "invalid_request".into()));
    }
    let lost = home.send(post("/v1/nulle-part", b"{}".to_vec())).await.unwrap();
    assert_eq!((lost.status, support::code(&lost.body)), (404, "not_found".into()));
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

// Un appareil de la maison peut joindre le serveur sans passer par le proxy.
#[tokio::test]
async fn only_the_proxy_is_believed() {
    let server = TestServer::behind_a_proxy();
    let neighbour = server.visitor("192.0.2.9");
    use_up_registrations(&neighbour).await;
    let forged = neighbour.forwarded_for("198.51.100.1");
    let refused = register(&forged, "Léa", PASSWORD, LINUX).await.unwrap_err();
    assert_eq!(refused, Error::RateLimited);
}

#[tokio::test]
async fn second_device_gets_the_same_account() {
    let server = TestServer::start();
    let computer = register(&server.visitor("203.0.113.1"), "Léa", PASSWORD, LINUX).await.unwrap();

    let id = computer.account_id.to_string();
    let phone = login(&server.visitor("203.0.113.2"), &id, PASSWORD, IPHONE).await.unwrap();
    assert_eq!(phone.account_id, computer.account_id);
    assert_eq!(phone.name, "Léa");
    assert_eq!(phone.identity_key, computer.identity_key);
    assert_eq!(phone.unconfirmed_code, None);
}

#[tokio::test]
async fn login_survives_a_server_restart() {
    let mut server = TestServer::start();
    let state = register(&server.visitor("203.0.113.1"), "Léa", PASSWORD, LINUX).await.unwrap();
    server.restart();
    let id = state.account_id.to_string();
    assert!(login(&server.visitor("203.0.113.1"), &id, PASSWORD, IPHONE).await.is_ok());
}

#[tokio::test]
async fn wrong_password_and_unknown_id_look_the_same() {
    let server = TestServer::start();
    let state = register(&server.visitor("203.0.113.1"), "Léa", PASSWORD, LINUX).await.unwrap();

    let mut answers = Vec::new();
    for (id, password) in [
        (state.account_id.to_string().as_str(), "trois chats dormaient"),
        (state.account_id.to_string().as_str(), ""),
        ("2345-6789", PASSWORD),
    ] {
        let home = Recording::new(server.visitor("203.0.113.2"));
        let refused = login(&home, id, password, IPHONE).await.unwrap_err();
        assert_eq!(refused, Error::InvalidCredentials);
        let exchanges = home.exchanges();
        assert_eq!(exchanges.len(), 1, "l'app comprend seule que le mot de passe est faux");
        answers.push((exchanges[0].1.status, shape(&exchanges[0].1.body)));
    }
    assert_eq!(answers[0].0, 200);
    assert!(answers.iter().all(|answer| *answer == answers[0]), "{answers:?}");
}

#[tokio::test]
async fn a_name_instead_of_an_id_is_explained() {
    let server = TestServer::start();
    let home = Recording::new(server.visitor("203.0.113.1"));
    let refused = login(&home, "Caroline", PASSWORD, IPHONE).await.unwrap_err();
    assert_eq!(refused, Error::InvalidAccountId);
    assert!(home.exchanges().is_empty());
}

#[tokio::test]
async fn login_answers_work_once() {
    let server = TestServer::start();
    let home = Recording::new(server.visitor("203.0.113.1"));
    let id = register(&home, "Léa", PASSWORD, LINUX).await.unwrap().account_id.to_string();
    login(&home, &id, PASSWORD, IPHONE).await.unwrap();
    for path in ["/v1/login/finish", "/v1/devices"] {
        let replayed = home.send(home.exchange(path).0).await.unwrap();
        assert_eq!(
            (replayed.status, support::code(&replayed.body)),
            (410, "expired".into()),
            "{path}"
        );
    }
}

#[tokio::test]
async fn a_device_the_account_did_not_sign_is_refused() {
    let server = TestServer::start();
    let inner = server.visitor("203.0.113.1");
    let id = register(&inner, "Léa", PASSWORD, LINUX).await.unwrap().account_id.to_string();
    let edit = |body: &mut Value| {
        body["device"]["certificate"]["device_key"] = json!(URL_SAFE_NO_PAD.encode([9; 32]));
    };
    let tampered = Tampers { inner, path: "/v1/devices", edit };
    let refused = login(&tampered, &id, PASSWORD, IPHONE).await.unwrap_err();
    assert_eq!(refused, Error::Server);
}

#[tokio::test]
async fn guessing_is_slowed_down() {
    let server = TestServer::start();
    let attacker = server.visitor("198.51.100.1");
    let id = register(&attacker, "Léa", PASSWORD, LINUX).await.unwrap().account_id.to_string();
    let guess = login_attempt(&attacker, &id).await;
    assert_eq!(accepted(&attacker, &guess, 100).await, 19);
    let refused = login(&attacker, &id, PASSWORD, IPHONE).await.unwrap_err();
    assert_eq!(refused, Error::RateLimited);
}

#[tokio::test]
async fn one_attacker_cannot_lock_someone_out() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let id = register(&home, "Léa", PASSWORD, LINUX).await.unwrap().account_id.to_string();

    let attacker = server.visitor("198.51.100.1");
    let guess = login_attempt(&attacker, &id).await;
    accepted(&attacker, &guess, 500).await;
    assert!(login(&home, &id, PASSWORD, IPHONE).await.is_ok());
}

/// Un abonnement IPv6 donne souvent des dizaines de blocs, donc d'adresses.
fn attackers(server: &TestServer) -> Vec<InProcess> {
    (0..16).map(|block| server.visitor(&format!("2001:db8:1:{block:x}::1"))).collect()
}

#[tokio::test]
async fn many_addresses_cannot_keep_someone_out_of_their_home() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let state = register(&home, "Léa", PASSWORD, LINUX).await.unwrap();
    let id = state.account_id.to_string();
    let attackers = attackers(&server);
    let guess = login_attempt(&attackers[0], &id).await;
    for hour in 0..3 {
        // Un appareil déjà connecté, à la maison, donne de ses nouvelles.
        devices(&home, &state).await.unwrap();
        for attacker in &attackers {
            accepted(attacker, &guess, 25).await;
        }
        let elsewhere = login(&server.visitor("192.0.2.1"), &id, PASSWORD, IPHONE).await;
        assert_eq!(elsewhere.unwrap_err(), Error::RateLimited, "l'attaque est bien freinée");
        assert!(login(&home, &id, PASSWORD, IPHONE).await.is_ok(), "heure {hour}");
        server.clock.advance(3_600);
    }
}

// Même loin de chez soi, il reste toujours une porte ouverte.
#[tokio::test]
async fn nobody_can_block_the_recovery_code() {
    let server = TestServer::start();
    let state = register(&server.visitor("203.0.113.1"), "Léa", PASSWORD, LINUX).await.unwrap();
    let (id, code) = id_and_code(&state);
    let attackers = attackers(&server);
    let guesses = Recording::new(attackers[0].clone());
    let wrong_code = RecoveryCode::generate().reveal();
    recover(&guesses, &id, &wrong_code, NEW_PASSWORD, IPHONE).await.unwrap_err();
    let (guess, _) = guesses.exchange("/v1/recover/start");
    for attacker in &attackers {
        for _ in 0..25 {
            attacker.send(guess.clone()).await.unwrap();
        }
    }
    let elsewhere = server.visitor("192.0.2.1");
    assert!(recover(&elsewhere, &id, &code, NEW_PASSWORD, IPHONE).await.is_ok());
}

#[tokio::test]
async fn recovery_sets_a_new_password() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let before = register(&home, "Léa", PASSWORD, LINUX).await.unwrap();
    let (id, code) = id_and_code(&before);

    let after = recover(&home, &id, &code, NEW_PASSWORD, IPHONE).await.unwrap();
    assert_eq!(after.account_id, before.account_id);
    assert_eq!(after.name, "Léa");
    assert_eq!(after.identity_key, before.identity_key);
    assert_eq!(after.unconfirmed_code, None);

    let refused = login(&home, &id, PASSWORD, IPHONE).await.unwrap_err();
    assert_eq!(refused, Error::InvalidCredentials);
    assert!(login(&home, &id, NEW_PASSWORD, IPHONE).await.is_ok());
    assert!(recover(&home, &id, &code, PASSWORD, IPHONE).await.is_ok(), "le code reste valable");
}

#[tokio::test]
async fn code_can_be_typed_loosely() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let state = register(&home, "Léa", PASSWORD, LINUX).await.unwrap();
    let (id, code) = id_and_code(&state);
    let typed = format!(" {} ", code.to_lowercase().replace('-', " "));
    assert!(recover(&home, &id.to_lowercase(), &typed, NEW_PASSWORD, IPHONE).await.is_ok());

    let incomplete = recover(&home, &id, &code[..20], NEW_PASSWORD, IPHONE).await.unwrap_err();
    assert_eq!(incomplete, Error::InvalidRecoveryCode);
}

#[tokio::test]
async fn wrong_code_and_unknown_id_look_the_same() {
    let server = TestServer::start();
    let state = register(&server.visitor("203.0.113.1"), "Léa", PASSWORD, LINUX).await.unwrap();
    let (id, code) = id_and_code(&state);
    let wrong_code = RecoveryCode::generate().reveal();

    let mut answers = Vec::new();
    for (id, code) in [(id.as_str(), &wrong_code), ("2345-6789", &code)] {
        let home = Recording::new(server.visitor("203.0.113.2"));
        let refused = recover(&home, id, code, NEW_PASSWORD, IPHONE).await.unwrap_err();
        assert_eq!(refused, Error::InvalidCredentials);
        let (_, answer) = home.exchange("/v1/recover/start");
        answers.push((answer.status, String::from_utf8(answer.body).unwrap()));
    }
    assert_eq!(answers[0], answers[1]);
}

#[tokio::test]
async fn same_code_works_after_a_lost_answer() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let state = register(&home, "Léa", PASSWORD, LINUX).await.unwrap();
    let (id, code) = id_and_code(&state);

    let train = Cut::new(home.clone(), "/v1/recover/finish", true);
    let lost = recover(&train, &id, &code, NEW_PASSWORD, IPHONE).await.unwrap_err();
    assert_eq!(lost, Error::Network);
    assert!(recover(&home, &id, &code, NEW_PASSWORD, IPHONE).await.is_ok());
    assert!(login(&home, &id, NEW_PASSWORD, IPHONE).await.is_ok());
}

#[tokio::test]
async fn weak_new_password_changes_nothing() {
    let server = TestServer::start();
    let home = Recording::new(server.visitor("203.0.113.1"));
    let state = register(&home, "Wilhelmine", PASSWORD, LINUX).await.unwrap();
    let (id, code) = id_and_code(&state);

    let sent = home.exchanges().len();
    let refused = recover(&home, &id, &code, "azerty12345", IPHONE).await.unwrap_err();
    assert_eq!(refused.code(), "password_too_common");
    assert_eq!(home.exchanges().len(), sent, "refusé avant toute demande");

    // Le nom n'est connu qu'une fois le coffre ouvert. Celui-ci n'est pas dans la
    // liste des mots de passe courants.
    let refused = recover(&home, &id, &code, "Wilhelmine10!", IPHONE).await.unwrap_err();
    assert_eq!(refused.code(), "password_only_name");
    assert!(login(&home, &id, PASSWORD, IPHONE).await.is_ok(), "l'ancien marche toujours");
}

#[tokio::test]
async fn recovery_works_once_and_cannot_be_guessed() {
    let server = TestServer::start();
    let home = Recording::new(server.visitor("203.0.113.1"));
    let state = register(&home, "Léa", PASSWORD, LINUX).await.unwrap();
    let (id, code) = id_and_code(&state);
    recover(&home, &id, &code, NEW_PASSWORD, IPHONE).await.unwrap();
    let replayed = home.send(home.exchange("/v1/recover/finish").0).await.unwrap();
    assert_eq!((replayed.status, support::code(&replayed.body)), (410, "expired".into()));

    let attacker = server.visitor("198.51.100.1");
    let guesses = Recording::new(attacker.clone());
    let wrong_code = RecoveryCode::generate().reveal();
    recover(&guesses, &id, &wrong_code, NEW_PASSWORD, IPHONE).await.unwrap_err();
    let (guess, _) = guesses.exchange("/v1/recover/start");
    let mut statuses = Vec::new();
    for _ in 0..20 {
        statuses.push(attacker.send(guess.clone()).await.unwrap().status);
    }
    assert_eq!((statuses[18], statuses[19]), (401, 429));
}

// Quelqu'un connaît l'ancien mot de passe, et s'est arrêté juste avant
// d'ajouter son appareil. Il ne doit plus pouvoir finir.
#[tokio::test]
async fn changing_the_password_cancels_older_logins() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let state = register(&home, "Léa", PASSWORD, LINUX).await.unwrap();
    let (id, code) = id_and_code(&state);

    let mut pending = Vec::new();
    for path in ["/v1/login/finish", "/v1/devices"] {
        let intruder = Cut::new(server.visitor("198.51.100.1"), path, false);
        login(&intruder, &id, PASSWORD, LINUX).await.unwrap_err();
        pending.push(intruder.lost.lock().unwrap().take().unwrap());
    }
    recover(&home, &id, &code, NEW_PASSWORD, LINUX).await.unwrap();
    for request in pending {
        let path = request.path.clone();
        let refused = home.send(request).await.unwrap();
        assert_eq!(
            (refused.status, support::code(&refused.body)),
            (410, "expired".into()),
            "{path}"
        );
    }
}

/// Un compte connecté sur un ordinateur, puis sur un téléphone.
async fn computer_and_phone(connection: &InProcess, name: &str) -> (DeviceState, DeviceState) {
    let computer = register(connection, name, PASSWORD, LINUX).await.unwrap();
    let id = computer.account_id.to_string();
    let phone = login(connection, &id, PASSWORD, IPHONE).await.unwrap();
    (computer, phone)
}

fn names(devices: &[Device]) -> Vec<Option<&str>> {
    devices.iter().map(|device| device.name.as_deref()).collect()
}

#[tokio::test]
async fn devices_are_listed_with_their_names() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (computer, phone) = computer_and_phone(&home, "Léa").await;

    let seen_from_phone = devices(&home, &phone).await.unwrap();
    assert_eq!(names(&seen_from_phone), [Some(IPHONE), Some(LINUX)], "celui-ci d'abord");
    assert_eq!(seen_from_phone.iter().map(|d| d.current).collect::<Vec<_>>(), [true, false]);
    assert!(seen_from_phone.iter().all(|device| device.verified));

    let seen_from_computer = devices(&home, &computer).await.unwrap();
    assert_eq!(names(&seen_from_computer), [Some(LINUX), Some(IPHONE)]);
}

#[tokio::test]
async fn last_use_is_known_within_a_minute() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (computer, phone) = computer_and_phone(&home, "Léa").await;
    let start = devices(&home, &phone).await.unwrap()[0].last_seen_at;

    let mut seen = Vec::new();
    for seconds in [59, 1, 3_600] {
        server.clock.advance(seconds);
        let listed = devices(&home, &phone).await.unwrap();
        seen.push((listed[0].last_seen_at - start, listed[1].last_seen_at - start));
    }
    assert_eq!(seen, [(0, 0), (60, 0), (3_660, 0)], "le téléphone sert, pas l'ordinateur");
    assert_eq!(devices(&home, &computer).await.unwrap()[0].last_seen_at - start, 3_660);
}

#[tokio::test]
async fn a_device_added_by_the_server_is_not_verified() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let state = register(&home, "Léa", PASSWORD, LINUX).await.unwrap();

    let certificate = Vault::generate().certify(&state.account_id, &DeviceKeys::generate());
    let row = (
        certificate.device_id.as_bytes(),
        state.account_id.to_string(),
        serde_json::to_vec(&certificate).unwrap(),
        [7; 200],
    );
    let sql = "INSERT INTO devices VALUES (?1, ?2, ?3, ?4, randomblob(32), 0, 0)";
    server.database().execute(sql, row).unwrap();

    let listed = devices(&home, &state).await.unwrap();
    assert_eq!(names(&listed), [Some(LINUX), None]);
    assert_eq!(listed.iter().map(|d| d.verified).collect::<Vec<_>>(), [true, false]);
}

#[tokio::test]
async fn swapped_names_are_noticed() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (_, phone) = computer_and_phone(&home, "Léa").await;
    let swap = "CREATE TEMP TABLE names AS SELECT id, name FROM devices;
         UPDATE devices SET name = (SELECT name FROM names WHERE names.id != devices.id)";
    server.database().execute_batch(swap).unwrap();
    let listed = devices(&home, &phone).await.unwrap();
    assert!(listed.iter().all(|device| !device.verified && device.name.is_none()), "{listed:?}");
}

#[tokio::test]
async fn disconnected_device_is_told_so() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (computer, phone) = computer_and_phone(&home, "Léa").await;

    let lost_phone = devices(&home, &computer).await.unwrap()[1].id;
    for _ in 0..2 {
        disconnect(&home, &computer, &lost_phone).await.unwrap();
    }
    assert_eq!(devices(&home, &phone).await.unwrap_err(), Error::SessionRevoked);
    assert_eq!(names(&devices(&home, &computer).await.unwrap()), [Some(LINUX)]);
}

#[tokio::test]
async fn nobody_can_disconnect_someone_elses_device() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let lea = register(&home, "Léa", PASSWORD, LINUX).await.unwrap();
    let max = register(&home, "Max", PASSWORD, LINUX).await.unwrap();

    let target = devices(&home, &lea).await.unwrap()[0].id;
    let recording = Recording::new(home.clone());
    let _ = disconnect(&recording, &max, &target).await;
    let (request, refused) = recording.exchanges().remove(0);
    assert_eq!((refused.status, support::code(&refused.body)), (404, "not_found".into()));
    assert!(devices(&home, &lea).await.is_ok());

    for path in ["/v1/devices/pas-un-id", &request.path] {
        let anonymous = Request { path: path.to_owned(), token: None, ..request.clone() };
        let refused = home.send(anonymous).await.unwrap();
        assert_eq!((refused.status, support::code(&refused.body)), (401, "session_revoked".into()));
    }
}

#[tokio::test]
async fn logs_contain_nothing_personal() {
    let journal = Journal::start();
    let server = TestServer::start();
    let home = Recording::new(server.visitor("192.0.2.77"));
    let name = "Théophile-Gustave";
    let computer = register(&home, name, PASSWORD, LINUX).await.unwrap();
    let (id, code) = id_and_code(&computer);
    login(&home, &id, "un mauvais mot de passe", IPHONE).await.unwrap_err();
    let phone = login(&home, &id, PASSWORD, IPHONE).await.unwrap();
    devices(&home, &phone).await.unwrap();
    let phone = recover(&home, &id, &code, NEW_PASSWORD, IPHONE).await.unwrap();
    let listed = devices(&home, &phone).await.unwrap();
    disconnect(&home, &phone, &listed[0].id).await.unwrap();
    server.database().execute_batch("ALTER TABLE devices RENAME TO broken").unwrap();
    assert_eq!(devices(&home, &computer).await.unwrap_err(), Error::Server);

    let text = journal.text();
    assert!(text.contains("erreur de la base"), "le journal doit contenir la panne : {text}");
    let (request, _) = home.exchanges().pop().unwrap();
    let token = request.token.unwrap();
    for personal in ["192.0.2.77", &id, &id.replace('-', ""), name, &code, &token] {
        assert!(!text.contains(personal), "{personal} dans : {text}");
    }
}

fn id_and_code(state: &DeviceState) -> (String, String) {
    (state.account_id.to_string(), state.unconfirmed_code.as_ref().unwrap().reveal())
}

/// Commence vingt inscriptions depuis la même adresse, sans les finir.
async fn use_up_registrations(connection: &InProcess) {
    let recording = Recording::new(connection.clone());
    register(&recording, "Léa", PASSWORD, LINUX).await.unwrap();
    let (start, _) = recording.exchange("/v1/register/start");
    assert_eq!(accepted(connection, &start, 19).await, 19);
}

/// Un premier essai raté, à renvoyer ensuite tel quel : c'est bien plus rapide
/// que de refaire le calcul du mot de passe à chaque fois.
async fn login_attempt(connection: &InProcess, id: &str) -> Request {
    let recording = Recording::new(connection.clone());
    login(&recording, id, "un mauvais mot de passe", IPHONE).await.unwrap_err();
    recording.exchange("/v1/login/start").0
}

/// Envoie `count` fois la même demande, et compte celles que le serveur accepte.
async fn accepted(connection: &InProcess, request: &Request, count: usize) -> usize {
    let mut accepted = 0;
    for _ in 0..count {
        let status = connection.send(request.clone()).await.unwrap().status;
        assert!(matches!(status, 200 | 429), "{status}");
        accepted += usize::from(status == 200);
    }
    accepted
}

/// Les champs d'une réponse et leur taille, sans leur contenu.
fn shape(body: &[u8]) -> Vec<(String, usize)> {
    let body: serde_json::Map<String, Value> = serde_json::from_slice(body).unwrap();
    body.into_iter().map(|(field, value)| (field, value.to_string().len())).collect()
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

/// L'app d'une personne qui vient de créer son compte.
async fn person(server: &TestServer, name: &str) -> (Client<InProcess, Disk>, Disk) {
    let disk = Disk::default();
    let mut app = open(server.visitor("203.0.113.1"), &disk).await;
    app.register(name, PASSWORD, LINUX).await.unwrap();
    (app, disk)
}

async fn sync(app: &mut Client<InProcess, Disk>) -> Vec<Message> {
    let mut messages = Vec::new();
    loop {
        let update = app.sync().await.unwrap();
        messages.extend(update.messages.into_iter().map(|(_, message)| message));
        if !update.more {
            return messages;
        }
    }
}

/// Les deux deviennent amis, et l'invité écrit « coucou ».
async fn talk(
    inviter: &mut Client<InProcess, Disk>,
    invited: &mut Client<InProcess, Disk>,
) -> ConversationId {
    let secret = inviter.invite().await.unwrap().secret;
    invited.open_invitation(&secret).await.unwrap();
    let id = invited.accept_invitation().await.unwrap();
    invited.compose(&id, "coucou".into()).await.unwrap();
    for _ in 0..3 {
        sync(invited).await;
        sync(inviter).await;
    }
    id
}

fn count(server: &TestServer, table: &str, account: &str) -> i64 {
    let column = if table == "accounts" { "id" } else { "account_id" };
    let sql = format!("SELECT count(*) FROM {table} WHERE {column} = ?1");
    server.database().query_row(&sql, [account], |row| row.get(0)).unwrap()
}

#[tokio::test]
async fn deleting_needs_the_password() {
    let server = TestServer::start();
    let (mut lea, _) = person(&server, "Léa").await;
    let (id, code) = id_and_code(lea.account().unwrap());
    let refused = lea.delete_account("trois chats dormaient").await;
    assert_eq!(refused, Err(Error::InvalidCredentials));
    assert_eq!(lea.devices().await.unwrap().len(), 1);
    let home = server.visitor("203.0.113.1");
    assert!(login(&home, &id, PASSWORD, IPHONE).await.is_ok());
    assert!(recover(&home, &id, &code, NEW_PASSWORD, IPHONE).await.is_ok());
}

#[tokio::test]
async fn a_deleted_account_is_gone() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let ((mut lea, disk), (mut zoe, _)) =
        (person(&server, "Léa").await, person(&server, "Zoé").await);
    talk(&mut zoe, &mut lea).await;
    let unused_link = lea.invite().await.unwrap().secret;
    let (mut noe, _) = person(&server, "Noé").await;
    lea.open_invitation(&noe.invite().await.unwrap().secret).await.unwrap();
    let (id, code) = id_and_code(lea.account().unwrap());
    let mut tablet = open(home.clone(), &Disk::default()).await;
    tablet.login(&id, PASSWORD, IPHONE).await.unwrap();
    let tables = ["accounts", "devices", "invitations", "participants", "copies"];
    for table in tables {
        assert!(count(&server, table, &id) > 0, "{table}");
    }

    let recovering = Cut::new(home.clone(), "/v1/recover/finish", false);
    recover(&recovering, &id, &code, NEW_PASSWORD, IPHONE).await.unwrap_err();

    lea.delete_account(PASSWORD).await.unwrap();
    assert!(lea.account().is_none());
    assert!(disk.records().is_empty(), "rien ne reste sur l'appareil");
    for table in tables {
        assert_eq!(count(&server, table, &id), 0, "{table}");
    }
    assert_eq!(tablet.sync().await.err(), Some(Error::SessionRevoked));
    let refused = login(&home, &id, PASSWORD, IPHONE).await.unwrap_err();
    assert_eq!(refused, Error::InvalidCredentials);
    let refused = recover(&home, &id, &code, NEW_PASSWORD, IPHONE).await.unwrap_err();
    assert_eq!(refused, Error::InvalidCredentials);
    let pending = recovering.lost.lock().unwrap().take().unwrap();
    let refused = home.send(pending).await.unwrap();
    assert_eq!((refused.status, support::code(&refused.body)), (410, "expired".into()));
    let refused = zoe.open_invitation(&unused_link).await.err();
    assert_eq!(refused, Some(Error::ExpiredInvitation));

    noe.delete_account(PASSWORD).await.unwrap();
    zoe.delete_account(PASSWORD).await.unwrap();
    for table in ["conversations", "entries", "group_members", "copies", "participants"] {
        let sql = format!("SELECT count(*) FROM {table}");
        let left: i64 = server.database().query_row(&sql, [], |row| row.get(0)).unwrap();
        assert_eq!(left, 0, "{table}");
    }
}

#[tokio::test]
async fn friends_keep_the_conversation() {
    let server = TestServer::start();
    let ((mut lea, _), (mut zoe, _)) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let id = talk(&mut zoe, &mut lea).await;
    let (mut noe, _) = person(&server, "Noé").await;
    let removed = talk(&mut noe, &mut lea).await;
    lea.remove_friend(&removed).await.unwrap();
    zoe.compose(&id, "tu es là ?".into()).await.unwrap();
    lea.delete_account(PASSWORD).await.unwrap();

    let refused = sync(&mut zoe).await;
    assert_eq!(refused.last().unwrap().state, SendState::Refused);
    // Le refus ne dit pas pourquoi : c'est la liste, juste après, qui le dit.
    sync(&mut zoe).await;
    let shown = &zoe.conversations()[0];
    assert_eq!((shown.name.as_str(), shown.status), ("Léa", Status::Deleted));
    let page = zoe.messages(&id, None).await.unwrap();
    assert!(matches!(&page.messages[0].body, Body::Text { text, .. } if text == "coucou"));
    assert_eq!(zoe.compose(&id, "allô".into()).await.err(), Some(Error::NotFriends));
    sync(&mut noe).await;
    assert_eq!(noe.conversations()[0].status, Status::Deleted);

    zoe.remove_friend(&id).await.unwrap();
    sync(&mut zoe).await;
    assert!(zoe.conversations().is_empty());
}

#[tokio::test]
async fn a_new_code_replaces_the_old_one() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (mut lea, _) = person(&server, "Léa").await;
    let (id, old) = id_and_code(lea.account().unwrap());
    lea.confirm_code().await;
    let refused = lea.renew_recovery_code("trois chats dormaient").await;
    assert_eq!(refused, Err(Error::InvalidCredentials));
    assert!(!lea.account().unwrap().recovery_in_doubt);

    // Quelqu'un a l'ancien code, et s'est arrêté juste avant de finir.
    let intruder = Cut::new(server.visitor("198.51.100.1"), "/v1/recover/finish", false);
    recover(&intruder, &id, &old, NEW_PASSWORD, LINUX).await.unwrap_err();

    lea.renew_recovery_code(PASSWORD).await.unwrap();
    let (_, new) = id_and_code(lea.account().unwrap());
    assert_ne!(new, old);
    let pending = intruder.lost.lock().unwrap().take().unwrap();
    let refused = home.send(pending).await.unwrap();
    assert_eq!((refused.status, support::code(&refused.body)), (410, "expired".into()));
    let refused = recover(&home, &id, &old, NEW_PASSWORD, IPHONE).await.unwrap_err();
    assert_eq!(refused, Error::InvalidCredentials);
    assert!(login(&home, &id, PASSWORD, IPHONE).await.is_ok());
    let recovered = recover(&home, &id, &new, NEW_PASSWORD, IPHONE).await.unwrap();
    assert_eq!(recovered.name, "Léa");
}

#[tokio::test]
async fn a_cut_during_the_change_is_remembered() {
    for delivered in [false, true] {
        let server = TestServer::start();
        let home = server.visitor("203.0.113.1");
        let (lea, disk) = person(&server, "Léa").await;
        let (id, _) = id_and_code(lea.account().unwrap());

        let train = Cut::new(home.clone(), "/v1/account/recovery", delivered);
        let mut lea = open(train, &disk).await;
        assert_eq!(lea.renew_recovery_code(PASSWORD).await, Err(Error::Network));
        let mut lea = open(home.clone(), &disk).await;
        let account = lea.account().unwrap();
        assert!(account.recovery_in_doubt);
        assert_eq!(account.unconfirmed_code, None, "ce code ne marche peut-être plus");

        lea.renew_recovery_code(PASSWORD).await.unwrap();
        let lea = open(home.clone(), &disk).await;
        assert!(!lea.account().unwrap().recovery_in_doubt);
        let (_, code) = id_and_code(lea.account().unwrap());
        assert!(recover(&home, &id, &code, NEW_PASSWORD, IPHONE).await.is_ok());
    }
}

#[tokio::test]
async fn a_refused_change_keeps_the_old_code() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (lea, disk) = person(&server, "Léa").await;
    let (id, code) = id_and_code(lea.account().unwrap());

    let edit = |body: &mut Value| body["ticket"] = json!(URL_SAFE_NO_PAD.encode([9; 32]));
    let tampered = Tampers { inner: home.clone(), path: "/v1/account/recovery", edit };
    let mut lea = open(tampered, &disk).await;
    assert_eq!(lea.renew_recovery_code(PASSWORD).await, Err(Error::Expired));

    // Sans pouvoir noter le doute, mieux vaut ne rien changer.
    disk.refuse_writes(true);
    let recording = Recording::new(home.clone());
    let mut full = open(recording.clone(), &disk).await;
    assert_eq!(full.renew_recovery_code(PASSWORD).await, Err(Error::Storage));
    let sent = recording.exchanges();
    assert!(sent.iter().all(|(request, _)| request.path != "/v1/account/recovery"));

    for account in [lea.account().unwrap(), full.account().unwrap()] {
        assert!(!account.recovery_in_doubt);
        assert_eq!(id_and_code(account).1, code);
    }
    assert!(recover(&home, &id, &code, NEW_PASSWORD, IPHONE).await.is_ok());
}

#[tokio::test]
async fn a_ticket_only_serves_its_own_account() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let ((lea, _), (zoe, disk)) = (person(&server, "Léa").await, person(&server, "Zoé").await);
    let (id, code) = id_and_code(lea.account().unwrap());

    for path in ["/v1/account/delete", "/v1/account/recovery"] {
        // Le mot de passe de Léa est vérifié, mais son ticket n'a pas servi.
        let unused = Cut::new(home.clone(), "/v1/devices", false);
        login(&unused, &id, PASSWORD, IPHONE).await.unwrap_err();
        let unused = unused.lost.lock().unwrap().take().unwrap();
        let ticket = serde_json::from_slice::<Value>(&unused.body).unwrap()["ticket"].clone();
        let edit = move |body: &mut Value| body["ticket"] = ticket.clone();
        let mut thief = open(Tampers { inner: home.clone(), path, edit }, &disk).await;
        let refused = match path {
            "/v1/account/delete" => thief.delete_account(PASSWORD).await,
            _ => thief.renew_recovery_code(PASSWORD).await,
        };
        assert_eq!(refused, Err(Error::Expired), "{path}");
    }
    assert_eq!(count(&server, "accounts", &id), 1);
    assert_eq!(count(&server, "accounts", &zoe.account().unwrap().account_id.to_string()), 1);
    assert!(recover(&home, &id, &code, NEW_PASSWORD, IPHONE).await.is_ok());
}

#[tokio::test]
async fn a_cut_during_the_deletion_is_noticed_later() {
    let server = TestServer::start();
    let home = server.visitor("203.0.113.1");
    let (_, disk) = person(&server, "Léa").await;
    let mut lea = open(Cut::new(home.clone(), "/v1/account/delete", true), &disk).await;
    assert_eq!(lea.delete_account(PASSWORD).await, Err(Error::Network));
    assert!(lea.account().is_some(), "rien ne dit encore que le compte est supprimé");
    let mut lea = open(home, &disk).await;
    assert_eq!(lea.sync().await.err(), Some(Error::SessionRevoked));
    assert!(lea.account().is_none());
    assert!(disk.records().is_empty());
}

/// Un mot de passe volé ne sert plus à rien une fois changé, même à qui l'avait
/// déjà fait vérifier.
#[tokio::test]
async fn a_ticket_dies_with_its_password() {
    for path in ["/v1/account/delete", "/v1/account/recovery"] {
        let server = TestServer::start();
        let home = server.visitor("203.0.113.1");
        let (lea, disk) = person(&server, "Léa").await;
        let (id, code) = id_and_code(lea.account().unwrap());
        let thief = Cut::new(home.clone(), path, false);
        let lost = thief.lost.clone();
        let mut thief = open(thief, &disk).await;
        let failed = match path {
            "/v1/account/delete" => thief.delete_account(PASSWORD).await,
            _ => thief.renew_recovery_code(PASSWORD).await,
        };
        assert_eq!(failed, Err(Error::Network));

        recover(&home, &id, &code, NEW_PASSWORD, IPHONE).await.unwrap();
        let pending = lost.lock().unwrap().take().unwrap();
        let refused = home.send(pending).await.unwrap();
        assert_eq!((refused.status, support::code(&refused.body)), (401, "session_revoked".into()));
        assert!(login(&home, &id, NEW_PASSWORD, IPHONE).await.is_ok());
        assert!(recover(&home, &id, &code, PASSWORD, IPHONE).await.is_ok());
    }
}
