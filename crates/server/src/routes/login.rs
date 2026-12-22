//! Connexion d'un appareil avec l'ID et le mot de passe.

use axum::extract::State;
use messagerie_proto::{
    AccountId, Bytes, Fixed,
    api::{
        AddDevice, DeviceAdded, ErrorCode, LoginFinish, LoginFinished, LoginStart, LoginStarted,
    },
    opaque::{Suite, login_parameters},
};
use opaque_ke::{CredentialFinalization, CredentialRequest, ServerLogin, ServerRegistration};
use rand::rngs::OsRng;
use rusqlite::OptionalExtension;

use crate::{
    app::{AppState, ClientIp, Json},
    auth,
    error::ApiError,
    limits::Action,
};

/// Connexion commencée, en attente de la preuve du mot de passe.
pub struct Login {
    account_id: AccountId,
    state: ServerLogin<Suite>,
}

pub async fn start(
    State(app): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(LoginStart { account_id, opaque }): Json<LoginStart>,
) -> Result<Json<LoginStarted>, ApiError> {
    let now = app.now();
    app.limits.check(Action::Login, ip, Some(&account_id), now)?;
    let request = CredentialRequest::deserialize(&opaque.0)?;
    let record = app.db.call(move |db| {
        let sql = "SELECT opaque_record FROM accounts WHERE id = ?1";
        let id = account_id.to_string();
        let record: Option<Vec<u8>> = db.query_row(sql, [id], |row| row.get(0)).optional()?;
        Ok(record)
    });
    let record = record.await?;
    let record = record.map(|record| ServerRegistration::deserialize(&record)).transpose();
    let record = record.map_err(|_| ErrorCode::Internal)?;

    // Sans `record`, OPAQUE invente une réponse que rien ne distingue d'une vraie.
    let started = ServerLogin::<Suite>::start(
        &mut OsRng,
        &app.opaque,
        record,
        request,
        account_id.as_bytes(),
        login_parameters(&account_id),
    )?;
    let login_id = Fixed::random();
    app.logins.insert(login_id, Login { account_id, state: started.state }, now);
    Ok(Json(LoginStarted { login_id, opaque: Bytes(started.message.serialize().to_vec()) }))
}

pub async fn finish(
    State(app): State<AppState>,
    Json(LoginFinish { login_id, opaque }): Json<LoginFinish>,
) -> Result<Json<LoginFinished>, ApiError> {
    let now = app.now();
    let Login { account_id, state } = app.logins.take(&login_id, now).ok_or(ErrorCode::Expired)?;
    let proof = CredentialFinalization::deserialize(&opaque.0)?;
    state
        .finish(proof, login_parameters(&account_id))
        .map_err(|_| ErrorCode::InvalidCredentials)?;

    let ticket = Fixed::random();
    let finished = app.db.call(move |db| {
        let sql = "SELECT vault, key_by_password, profile FROM accounts WHERE id = ?1";
        let account = db.query_row(sql, [account_id.to_string()], |row| {
            Ok(LoginFinished {
                ticket,
                vault: Bytes(row.get(0)?),
                key_by_password: Bytes(row.get(1)?),
                profile: Bytes(row.get(2)?),
            })
        });
        Ok(account?)
    });
    let finished = finished.await?;
    app.tickets.insert(ticket, account_id, now);
    Ok(Json(finished))
}

pub async fn add_device(
    State(app): State<AppState>,
    Json(AddDevice { ticket, device }): Json<AddDevice>,
) -> Result<Json<DeviceAdded>, ApiError> {
    let now = app.now();
    let account_id = app.tickets.take(&ticket, now).ok_or(ErrorCode::Expired)?;
    let added = app.db.call(move |db| {
        let sql = "SELECT identity_key FROM accounts WHERE id = ?1";
        let identity_key = db.query_row(sql, [account_id.to_string()], |row| row.get(0))?;
        auth::add_device(db, &account_id, &identity_key, &device, now)
    });
    Ok(Json(added.await?))
}
