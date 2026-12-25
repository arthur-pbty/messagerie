//! Connexion d'un appareil avec l'ID et le mot de passe.

use axum::extract::State;
use messagerie_proto::{
    AccountId, Bytes, Fixed,
    api::{
        AddDevice, DeviceAdded, ErrorCode, LoginFinish, LoginFinished, LoginStart, LoginStarted,
        NewDevice,
    },
    opaque::{Suite, login_parameters},
};
use opaque_ke::{CredentialFinalization, CredentialRequest, ServerLogin, ServerRegistration};
use rand::rngs::OsRng;
use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    app::{AppState, ClientIp, Json},
    auth,
    error::ApiError,
    limits::Action,
};

/// Connexion commencée, en attente de la preuve du mot de passe.
pub struct Login {
    account_id: AccountId,
    opaque_record: Option<Vec<u8>>,
    state: ServerLogin<Suite>,
}

/// Mot de passe vérifié. Le ticket ne vaut que pour ce mot de passe : si
/// quelqu'un en choisit un nouveau entre-temps, il ne permet plus rien.
pub struct Ticket {
    pub account_id: AccountId,
    pub opaque_record: Vec<u8>,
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
        Ok(db.query_row(sql, [account_id.to_string()], |row| row.get(0)).optional()?)
    });
    let opaque_record: Option<Vec<u8>> = record.await?;
    let record = opaque_record.as_deref().map(ServerRegistration::deserialize).transpose();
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
    app.logins.insert(login_id, Login { account_id, opaque_record, state: started.state }, now);
    Ok(Json(LoginStarted { login_id, opaque: Bytes(started.message.serialize().to_vec()) }))
}

pub async fn finish(
    State(app): State<AppState>,
    Json(LoginFinish { login_id, opaque }): Json<LoginFinish>,
) -> Result<Json<LoginFinished>, ApiError> {
    let now = app.now();
    let Login { account_id, opaque_record, state } =
        app.logins.take(&login_id, now).ok_or(ErrorCode::Expired)?;
    let proof = CredentialFinalization::deserialize(&opaque.0)?;
    let verified = state.finish(proof, login_parameters(&account_id)).is_ok();
    let Some(opaque_record) = opaque_record.filter(|_| verified) else {
        return Err(ErrorCode::InvalidCredentials.into());
    };

    let ticket = Fixed::random();
    app.tickets.insert(ticket, Ticket { account_id, opaque_record: opaque_record.clone() }, now);
    let finished = app.db.call(move |db| {
        let account = db.query_row(
            "SELECT vault, key_by_password, profile FROM accounts
             WHERE id = ?1 AND opaque_record = ?2",
            params![account_id.to_string(), opaque_record],
            |row| {
                Ok(LoginFinished {
                    ticket,
                    vault: Bytes(row.get(0)?),
                    key_by_password: Bytes(row.get(1)?),
                    profile: Bytes(row.get(2)?),
                })
            },
        );
        Ok(account.optional()?.ok_or(ErrorCode::Expired)?)
    });
    Ok(Json(finished.await?))
}

pub async fn add_device(
    State(app): State<AppState>,
    Json(AddDevice { ticket, device }): Json<AddDevice>,
) -> Result<Json<DeviceAdded>, ApiError> {
    let now = app.now();
    let ticket = app.tickets.take(&ticket, now).ok_or(ErrorCode::Expired)?;
    let added = app.db.call(move |db| let_in(db, &ticket, &device, now));
    Ok(Json(added.await?))
}

/// Ajoute l'appareil au compte dont le mot de passe vient d'être vérifié.
pub fn let_in(
    db: &Connection,
    Ticket { account_id, opaque_record }: &Ticket,
    device: &NewDevice,
    now: i64,
) -> Result<DeviceAdded, ApiError> {
    let sql = "SELECT identity_key FROM accounts WHERE id = ?1 AND opaque_record = ?2";
    let account = params![account_id.to_string(), opaque_record];
    let identity_key = db.query_row(sql, account, |row| row.get(0)).optional()?;
    let identity_key = identity_key.ok_or(ErrorCode::Expired)?;
    auth::add_device(db, account_id, &identity_key, device, now)
}
