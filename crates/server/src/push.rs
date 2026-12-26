//! Réveiller les appareils dont l'app est fermée, par le service de notification de leur
//! navigateur. Il n'apprend que l'heure, et si cela presse : tous les envois sont vides.

use std::{sync::Arc, time::Duration};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_proto::{
    AccountId, ConversationId, DeviceId,
    api::{ErrorCode, Subscription},
};
use p256::ecdsa::{Signature, SigningKey, signature::Signer};
use rand::rngs::OsRng;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;
use tokio::{sync::Semaphore, time::sleep};
use ureq::Agent;

use crate::{
    db::Db,
    error::{ApiError, StartError},
};

/// Les seuls à qui le serveur parle : l'adresse vient d'une app, et ne doit pas pouvoir
/// viser le réseau où il est.
const SERVICES: [&str; 2] = ["fcm.googleapis.com", "updates.push.services.mozilla.com"];
const SERVICE_FAMILIES: [&str; 2] = [".push.apple.com", ".notify.windows.com"];
const LONGEST_ENDPOINT: usize = 2_048;
const LONGEST_AUTH: usize = 64;

/// Comme la sonnerie des apps.
const RING_SECONDS: i64 = 45;
/// Un appareil éteint plus longtemps apprendra tout en s'ouvrant.
const KEPT_SECONDS: &str = "86400";
/// Le service de notification refuse plus d'un jour.
const PROOF_SECONDS: i64 = 12 * 3_600;
const LONGEST_SEND: Duration = Duration::from_secs(10);
const AT_ONCE: usize = 16;
/// Google dit parfois morte une adresse qu'il vient de donner : elle vit quelques secondes
/// plus tard. L'oublier au premier refus rendrait l'appareil muet.
const SECOND_CHANCES: [Duration; 4] = [
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(10),
    Duration::from_secs(30),
];

/// Un envoi. Son contenu est toujours vide.
#[derive(Clone, Debug)]
pub struct Push {
    pub endpoint: String,
    /// La preuve que c'est bien ce serveur.
    pub authorization: String,
    /// `false` : rien à annoncer, l'appareil peut dormir encore un peu.
    pub urgent: bool,
}

/// Porte un envoi à son service.
pub trait Courier: Send + Sync {
    /// Le code HTTP de la réponse, ou pourquoi il n'y en a pas.
    fn send(&self, push: &Push) -> Result<u16, String>;
}

pub struct Https(Agent);

impl Default for Https {
    fn default() -> Self {
        let config = Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(LONGEST_SEND))
            .user_agent("messagerie")
            .build();
        Self(config.into())
    }
}

impl Courier for Https {
    fn send(&self, push: &Push) -> Result<u16, String> {
        let request = self
            .0
            .post(&push.endpoint)
            .header("Authorization", &push.authorization)
            .header("TTL", KEPT_SECONDS)
            // Sans `Topic` : Google n'en laisse passer que vingt d'affilée par appareil, puis
            // un toutes les trois minutes. Un appel arriverait trop tard.
            .header("Urgency", if push.urgent { "high" } else { "normal" });
        // Certaines erreurs contiennent l'adresse, qui n'a rien à faire dans le journal.
        let sent = request.send_empty().map_err(|error| match error {
            ureq::Error::Timeout(_) => "délai dépassé".to_owned(),
            ureq::Error::Io(error) => error.kind().to_string(),
            _ => "envoi impossible".to_owned(),
        })?;
        Ok(sent.status().as_u16())
    }
}

pub struct Pushes {
    key: SigningKey,
    /// L'adresse publique du site. Sans elle, personne n'est prévenu.
    site: Option<String>,
    courier: Arc<dyn Courier>,
    room: Semaphore,
}

impl Pushes {
    pub fn new(
        db: &Connection,
        site: Option<String>,
        courier: Arc<dyn Courier>,
    ) -> Result<Self, StartError> {
        Ok(Self { key: signing_key(db)?, site, courier, room: Semaphore::new(AT_ONCE) })
    }

    pub fn public_key(&self) -> Option<String> {
        self.site.as_ref()?;
        let point = self.key.verifying_key().to_encoded_point(false);
        Some(URL_SAFE_NO_PAD.encode(point.as_bytes()))
    }

    /// Réveille tous ceux qui doivent l'être.
    pub async fn run(&self, db: &Db, now: i64) -> Result<(), ApiError> {
        let sends = db.call(move |db| Ok(due(db, now)?)).await?.into_iter().map(
            |Due { endpoint, urgent }| async move {
                if self.send(&endpoint, urgent, now).await {
                    return;
                }
                for pause in SECOND_CHANCES {
                    sleep(pause).await;
                    if self.send(&endpoint, urgent, now).await {
                        return;
                    }
                }
                // Le navigateur s'est désabonné, ou a été effacé.
                let forget = move |db: &mut Connection| {
                    Ok(db.execute("DELETE FROM subscriptions WHERE endpoint = ?1", [endpoint])?)
                };
                // L'erreur est déjà dans le journal, et le prochain envoi réessaiera.
                let _ = db.call(forget).await;
            },
        );
        join(sends).await;
        Ok(())
    }

    /// `false` si cette adresse ne sert plus.
    async fn send(&self, endpoint: &str, urgent: bool, now: i64) -> bool {
        let Some(authorization) = self.proof(endpoint, now) else { return false };
        let push = Push { endpoint: endpoint.to_owned(), authorization, urgent };
        let _place = self.room.acquire().await;
        let courier = self.courier.clone();
        let sent = tokio::task::spawn_blocking(move || courier.send(&push)).await;
        let service = host(endpoint).unwrap_or_default();
        match sent {
            Ok(Ok(200..=299)) => true,
            Ok(Ok(404 | 410)) => false,
            Ok(Ok(status)) => {
                tracing::warn!(service, status, "notification refusée");
                true
            }
            Ok(Err(reason)) => {
                tracing::warn!(service, reason, "notification pas partie");
                true
            }
            Err(_) => true,
        }
    }

    /// Voir la RFC 8292.
    fn proof(&self, endpoint: &str, now: i64) -> Option<String> {
        let service = format!("https://{}", host(endpoint)?);
        let head = json!({ "typ": "JWT", "alg": "ES256" });
        let claims =
            json!({ "aud": service, "exp": now + PROOF_SECONDS, "sub": self.site.as_ref()? });
        let [head, claims] = [head, claims].map(|part| URL_SAFE_NO_PAD.encode(part.to_string()));
        let signed = format!("{head}.{claims}");
        let signature: Signature = self.key.sign(signed.as_bytes());
        let signature = URL_SAFE_NO_PAD.encode(signature.to_bytes());
        Some(format!("vapid t={signed}.{signature}, k={}", self.public_key()?))
    }
}

/// Tous en même temps : un service lent ne retarde pas les autres.
async fn join(sends: impl Iterator<Item = impl Future<Output = ()>>) {
    let mut sends: Vec<_> = sends.map(Box::pin).collect();
    std::future::poll_fn(|context| {
        sends.retain_mut(|send| send.as_mut().poll(context).is_pending());
        if sends.is_empty() { std::task::Poll::Ready(()) } else { std::task::Poll::Pending }
    })
    .await;
}

/// Toujours la même : les abonnements ne valent que pour elle.
fn signing_key(db: &Connection) -> Result<SigningKey, StartError> {
    let saved: Option<Vec<u8>> = db
        .query_row("SELECT value FROM secrets WHERE name = 'push'", [], |row| row.get(0))
        .optional()?;
    if let Some(saved) = saved {
        return Ok(SigningKey::from_slice(&saved)?);
    }
    let key = SigningKey::random(&mut OsRng);
    db.execute("INSERT INTO secrets VALUES ('push', ?1)", [key.to_bytes().as_slice()])?;
    Ok(key)
}

/// Le service à qui appartient cette adresse, si c'est l'un des nôtres.
fn host(endpoint: &str) -> Option<&str> {
    let (host, path) = endpoint.strip_prefix("https://")?.split_once('/')?;
    let plain = path.bytes().all(|byte| byte.is_ascii_graphic());
    let named =
        host.bytes().all(|byte| byte.is_ascii_lowercase() || b"0123456789-.".contains(&byte));
    let ours = SERVICES.contains(&host)
        || SERVICE_FAMILIES
            .iter()
            .any(|family| host.len() > family.len() && host.ends_with(family));
    (plain && named && ours && endpoint.len() <= LONGEST_ENDPOINT).then_some(host)
}

/// À la place du précédent de cet appareil, ou du compte qui se servait avant de ce
/// navigateur.
pub fn subscribe(
    db: &Connection,
    device: &DeviceId,
    Subscription { endpoint, auth, silent }: &Subscription,
) -> Result<(), ApiError> {
    if host(endpoint).is_none() || auth.is_empty() || auth.len() > LONGEST_AUTH {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let sql = "SELECT EXISTS (SELECT 1 FROM subscriptions WHERE device_id = ?1 AND endpoint = ?2 AND auth = ?3
        AND silent = ?4)";
    if db.query_row(sql, params![device.as_bytes(), endpoint, auth, silent], |row| row.get(0))? {
        return Ok(());
    }
    let sql = "INSERT OR REPLACE INTO subscriptions (device_id, endpoint, auth, silent)
        VALUES (?1, ?2, ?3, ?4)";
    db.execute(sql, params![device.as_bytes(), endpoint, auth, silent])?;
    Ok(())
}

pub fn unsubscribe(db: &Connection, device: &DeviceId) -> rusqlite::Result<()> {
    db.execute("DELETE FROM subscriptions WHERE device_id = ?1", [device.as_bytes()])?;
    Ok(())
}

/// `true` si l'appareil a été réveillé pour un appel qui sonne encore.
pub fn is_call(
    db: &Connection,
    Subscription { endpoint, auth, .. }: &Subscription,
    now: i64,
) -> Result<bool, ApiError> {
    let sql = "SELECT call_until > ?3 FROM subscriptions WHERE endpoint = ?1 AND auth = ?2";
    let call = db.query_row(sql, params![endpoint, auth, now], |row| row.get(0));
    Ok(call.optional()?.ok_or(ErrorCode::NotFound)?)
}

/// Les autres comptes de cette discussion ont du nouveau : `run` les réveillera.
pub fn wake_others(
    db: &Connection,
    id: &ConversationId,
    author: &AccountId,
    call: bool,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO wakes (account_id, call) SELECT account_id, ?3 FROM participants
            WHERE conversation_id = ?1 AND account_id != ?2 AND EXISTS (SELECT 1
                FROM subscriptions JOIN devices ON devices.id = device_id
                WHERE devices.account_id = participants.account_id)
        ON CONFLICT DO UPDATE SET call = max(call, excluded.call), spared = NULL";
    db.execute(sql, params![id.as_bytes(), author.to_string(), call])?;
    Ok(())
}

/// Un message a été modifié ou effacé pour tous : ce que les autres ont d'annoncé n'est
/// plus vrai.
pub fn correct_others(
    db: &Connection,
    id: &ConversationId,
    author: &AccountId,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO wakes (account_id, call) SELECT account_id, -1 FROM participants
            WHERE conversation_id = ?1 AND account_id != ?2 AND EXISTS (SELECT 1
                FROM subscriptions JOIN devices ON devices.id = device_id
                WHERE devices.account_id = participants.account_id AND silent)
        ON CONFLICT DO UPDATE SET spared = NULL";
    db.execute(sql, params![id.as_bytes(), author.to_string()])?;
    Ok(())
}

/// Lu ou effacé sur `device` : les autres appareils du compte n'ont plus à l'annoncer.
pub fn correct_own(
    db: &Connection,
    account: &AccountId,
    device: &DeviceId,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO wakes SELECT ?1, -1, ?2 WHERE EXISTS (SELECT 1
            FROM subscriptions JOIN devices ON devices.id = device_id
            WHERE devices.account_id = ?1 AND devices.id != ?2 AND silent)
        ON CONFLICT DO UPDATE SET spared = iif(spared = excluded.spared, spared, NULL)";
    db.execute(sql, params![account.to_string(), device.as_bytes()])?;
    Ok(())
}

struct Due {
    endpoint: String,
    urgent: bool,
}

/// Où envoyer. Un envoi perdu ne se refait pas : le suivant dira la même chose.
fn due(db: &mut Connection, now: i64) -> rusqlite::Result<Vec<Due>> {
    let none: bool =
        db.query_row("SELECT NOT EXISTS (SELECT 1 FROM wakes)", [], |row| row.get(0))?;
    if none {
        return Ok(Vec::new());
    }
    let transaction = db.transaction()?;
    let sql = "SELECT endpoint, call >= 0 FROM subscriptions
        JOIN devices ON devices.id = device_id JOIN wakes USING (account_id)
        WHERE (call >= 0 OR silent) AND devices.id IS NOT spared";
    let found = transaction
        .prepare(sql)?
        .query_map([], |row| Ok(Due { endpoint: row.get(0)?, urgent: row.get(1)? }))?
        .collect::<Result<_, _>>()?;
    // Une correction ne change rien à l'appel qui sonne peut-être encore.
    let sql = "UPDATE subscriptions SET call_until = iif(call, ?1, 0) FROM devices JOIN wakes
            USING (account_id) WHERE devices.id = device_id AND call >= 0";
    transaction.execute(sql, [now + RING_SECONDS])?;
    transaction.execute("DELETE FROM wakes", [])?;
    transaction.commit()?;
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_services_are_called() {
        for endpoint in [
            "https://fcm.googleapis.com/fcm/send/abc:def",
            "https://updates.push.services.mozilla.com/wpush/v2/abc",
            "https://web.push.apple.com/abc",
            "https://db5p.notify.windows.com/w/?token=abc%2b",
        ] {
            assert!(host(endpoint).is_some(), "{endpoint}");
        }
        for endpoint in [
            "http://fcm.googleapis.com/abc",
            "https://fcm.googleapis.com",
            "https://fcm.googleapis.com:8080/abc",
            "https://fcm.googleapis.com@10.0.0.1/abc",
            "https://10.0.0.1/fcm.googleapis.com/",
            "https://10.0.0.1#.push.apple.com/abc",
            "https://10.0.0.1?.push.apple.com/abc",
            "https://10.0.0.1\\.push.apple.com/abc",
            "https://.push.apple.com/abc",
            "https://evilpush.apple.com.example.org/abc",
            "https://fcm.googleapis.com/a b",
            "https://fcm.googleapis.com/a\r\nHost: b",
        ] {
            assert_eq!(host(endpoint), None, "{endpoint}");
        }
    }

    /// Va sur Internet, avec des adresses qui n'existent pas : à lancer à la main.
    #[test]
    #[ignore = "a besoin d'Internet"]
    fn real_services_answer() {
        for endpoint in [
            "https://fcm.googleapis.com/fcm/send/personne",
            "https://updates.push.services.mozilla.com/wpush/v2/personne",
        ] {
            let push = Push {
                endpoint: endpoint.to_owned(),
                authorization: "vapid".to_owned(),
                urgent: true,
            };
            let status = Https::default().send(&push).unwrap();
            assert!((400..500).contains(&status), "{endpoint} : {status}");
        }
    }
}
