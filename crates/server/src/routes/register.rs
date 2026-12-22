//! Création d'un compte.

use axum::extract::State;
use messagerie_proto::{
    AccountId, Bytes,
    api::{DeviceAdded, ErrorCode, RegisterFinish, RegisterStart, RegisterStarted},
    opaque::Suite,
};
use opaque_ke::{RegistrationRequest, RegistrationUpload, ServerRegistration};
use rusqlite::params;
use sha2::{Digest, Sha256};

use crate::{
    app::{AppState, ClientIp, Json},
    auth::add_device,
    error::ApiError,
    limits::Action,
};

pub async fn start(
    State(app): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(body): Json<RegisterStart>,
) -> Result<Json<RegisterStarted>, ApiError> {
    let now = app.now();
    app.limits.check(Action::Register, ip, None, now)?;
    let request = RegistrationRequest::deserialize(&body.opaque.0)?;
    // Déjà pris une fois sur des milliards : l'enregistrement échouerait alors
    // sans toucher au compte existant.
    let account_id = AccountId::random();
    let answer = ServerRegistration::<Suite>::start(&app.opaque, request, account_id.as_bytes())?;
    app.registrations.insert(account_id, (), now);
    Ok(Json(RegisterStarted { account_id, opaque: Bytes(answer.message.serialize().to_vec()) }))
}

pub async fn finish(
    State(app): State<AppState>,
    Json(body): Json<RegisterFinish>,
) -> Result<Json<DeviceAdded>, ApiError> {
    let now = app.now();
    app.registrations.take(&body.account_id, now).ok_or(ErrorCode::Expired)?;
    let record =
        ServerRegistration::<Suite>::finish(RegistrationUpload::deserialize(&body.opaque.0)?);
    let added = app.db.call(move |db| {
        let transaction = db.transaction()?;
        transaction.execute(
            "INSERT INTO accounts
                (id, opaque_record, identity_key, vault, key_by_password, key_by_recovery,
                 recovery_hash, profile, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                body.account_id.to_string(),
                record.serialize().as_slice(),
                body.identity_key.0,
                body.vault.vault.0,
                body.vault.key_by_password.0,
                body.vault.key_by_recovery.0,
                Sha256::digest(body.recovery_proof.0).as_slice(),
                body.profile.0,
                now,
            ],
        )?;
        let added =
            add_device(&transaction, &body.account_id, &body.identity_key.0, &body.device, now)?;
        transaction.commit()?;
        Ok(added)
    });
    Ok(Json(added.await?))
}
