//! Appareils connectés, reconnus à leur jeton.

use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, header::AUTHORIZATION, request::Parts},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_proto::{
    AccountId, DeviceId, Fixed,
    api::{DeviceAdded, ErrorCode, NewDevice},
};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::{
    app::{AppState, ClientIp},
    error::ApiError,
};

/// Écrire la dernière utilisation à chaque demande userait le disque pour rien.
const LAST_SEEN_PRECISION: i64 = 60;

/// Preuve que la demande vient d'un appareil connecté à ce compte.
pub struct Session {
    pub account_id: AccountId,
    pub device_id: DeviceId,
}

impl FromRequestParts<AppState> for Session {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &AppState) -> Result<Self, ApiError> {
        let token = bearer(&parts.headers).ok_or(ErrorCode::SessionRevoked)?;
        let (token_hash, now) = (token_hash(token), app.now());
        let session = app.db.call(move |db| {
            let sql = "SELECT account_id, id, last_seen_at FROM devices WHERE token_hash = ?1";
            let found =
                db.query_row(sql, [token_hash], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)));
            let (account_id, device_id, last_seen_at): (String, _, i64) =
                found.optional()?.ok_or(ErrorCode::SessionRevoked)?;
            if now - last_seen_at >= LAST_SEEN_PRECISION {
                let sql = "UPDATE devices SET last_seen_at = ?2 WHERE token_hash = ?1";
                db.execute(sql, params![token_hash, now])?;
            }
            let account_id = account_id.parse().map_err(|_| ErrorCode::Internal)?;
            Ok(Self { account_id, device_id: DeviceId::from_bytes(device_id) })
        });
        let session: Self = session.await?;
        let ClientIp(ip) = ClientIp::from_request_parts(parts, app).await?;
        app.limits.recognize(ip, session.account_id, now);
        Ok(session)
    }
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers.get(AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")
}

/// Ajoute un appareil, si la clé d'identité du compte s'en porte garante.
pub fn add_device(
    db: &Connection,
    account: &AccountId,
    identity_key: &[u8; 32],
    device: &NewDevice,
    now: i64,
) -> Result<DeviceAdded, ApiError> {
    let certificate = &device.certificate;
    if certificate.account_id != *account || !certificate.verify(identity_key) {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let token = URL_SAFE_NO_PAD.encode(Fixed::<32>::random().0);
    db.execute(
        "INSERT INTO devices
            (id, account_id, certificate, name, token_hash, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![
            certificate.device_id.as_bytes(),
            account.to_string(),
            serde_json::to_vec(certificate).expect("un certificat s'écrit toujours en JSON"),
            device.name.0,
            token_hash(&token),
            now,
        ],
    )?;
    Ok(DeviceAdded { token })
}

/// Seule cette empreinte est gardée : voler la base ne donne aucun jeton.
fn token_hash(token: &str) -> [u8; 32] {
    Sha256::digest(token).into()
}
