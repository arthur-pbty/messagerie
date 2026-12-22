//! Appareils connectés.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_proto::{
    AccountId,
    api::{DeviceAdded, ErrorCode, NewDevice},
};
use rand::{RngCore, rngs::OsRng};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};

use crate::error::ApiError;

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
    let token = new_token();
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

fn new_token() -> String {
    let mut token = [0; 32];
    OsRng.fill_bytes(&mut token);
    URL_SAFE_NO_PAD.encode(token)
}

/// Seule cette empreinte est gardée : voler la base ne donne aucun jeton.
fn token_hash(token: &str) -> [u8; 32] {
    Sha256::digest(token).into()
}
