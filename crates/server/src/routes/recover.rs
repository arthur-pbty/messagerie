//! Nouveau mot de passe grâce au code de secours.

use axum::extract::State;
use messagerie_proto::{
    AccountId, Bytes, Fixed,
    api::{DeviceAdded, ErrorCode, RecoverFinish, RecoverStart, RecoverStarted},
    opaque::Suite,
};
use opaque_ke::{RegistrationRequest, RegistrationUpload, ServerRegistration};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::{
    app::{AppState, ClientIp, Json},
    auth::add_device,
    error::ApiError,
    limits::Action,
};

/// Code vérifié. Le ticket ne vaut que pour ce code : si la personne en fait un
/// nouveau entre-temps, le coffre scellé par l'ancien ne doit pas le remplacer.
pub struct Recovery {
    account_id: AccountId,
    recovery_hash: [u8; 32],
}

pub async fn start(
    State(app): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(RecoverStart { account_id, recovery_proof, opaque }): Json<RecoverStart>,
) -> Result<Json<RecoverStarted>, ApiError> {
    let now = app.now();
    // Le code ne se devine pas. Limiter les essais par compte ne protégerait donc
    // de rien, et permettrait à n'importe qui de fermer cette dernière porte.
    app.limits.check(Action::Recover, ip, None, now)?;
    let request = RegistrationRequest::deserialize(&opaque.0)?;
    let answer = ServerRegistration::<Suite>::start(&app.opaque, request, account_id.as_bytes())?;

    let ticket = Fixed::random();
    let found = app.db.call(move |db| {
        let account = db.query_row(
            "SELECT recovery_hash, vault, key_by_recovery, profile FROM accounts WHERE id = ?1",
            [account_id.to_string()],
            |row| {
                let started = RecoverStarted {
                    ticket,
                    opaque: Bytes(answer.message.serialize().to_vec()),
                    vault: Bytes(row.get(1)?),
                    key_by_recovery: Bytes(row.get(2)?),
                    profile: Bytes(row.get(3)?),
                };
                Ok((row.get::<_, [u8; 32]>(0)?, started))
            },
        );
        Ok(account.optional()?)
    });
    let proof_hash = Sha256::digest(recovery_proof.0);
    match found.await? {
        Some((expected, started)) if expected.ct_eq(proof_hash.as_slice()).into() => {
            app.recoveries.insert(ticket, Recovery { account_id, recovery_hash: expected }, now);
            Ok(Json(started))
        }
        _ => Err(ErrorCode::InvalidCredentials.into()),
    }
}

pub async fn finish(
    State(app): State<AppState>,
    Json(RecoverFinish { ticket, opaque, vault, device }): Json<RecoverFinish>,
) -> Result<Json<DeviceAdded>, ApiError> {
    let now = app.now();
    let Recovery { account_id, recovery_hash } =
        app.recoveries.take(&ticket, now).ok_or(ErrorCode::Expired)?;
    let record = ServerRegistration::<Suite>::finish(RegistrationUpload::deserialize(&opaque.0)?);
    let added = app.db.call(move |db| {
        // Tout ou rien : un nouveau mot de passe avec l'ancien coffre perdrait le compte.
        let transaction = db.transaction()?;
        let identity_key = transaction.query_row(
            "UPDATE accounts
             SET opaque_record = ?2, vault = ?3, key_by_password = ?4, key_by_recovery = ?5
             WHERE id = ?1 AND recovery_hash = ?6
             RETURNING identity_key",
            params![
                account_id.to_string(),
                record.serialize().as_slice(),
                vault.vault.0,
                vault.key_by_password.0,
                vault.key_by_recovery.0,
                recovery_hash,
            ],
            |row| row.get(0),
        );
        let identity_key = identity_key.optional()?.ok_or(ErrorCode::Expired)?;
        // Changer de mot de passe, c'est d'abord mettre quelqu'un dehors.
        transaction
            .execute("DELETE FROM devices WHERE account_id = ?1", [account_id.to_string()])?;
        let added = add_device(&transaction, &account_id, &identity_key, &device, now)?;
        transaction.commit()?;
        Ok(added)
    });
    Ok(Json(added.await?))
}
