//! Le compte lui-même. L'effacer ou changer son code de secours demande le mot de
//! passe : un appareil volé déjà ouvert ne doit pas suffire.

use axum::{extract::State, http::StatusCode};
use messagerie_proto::{
    Fixed,
    api::{DeleteAccount, ErrorCode, RenewRecovery, StorageUse},
};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::{
    app::{AppState, Json},
    auth::Session,
    conversations,
    error::ApiError,
    files,
    routes::login::Ticket,
};

pub async fn delete(
    session: Session,
    State(app): State<AppState>,
    Json(DeleteAccount { ticket }): Json<DeleteAccount>,
) -> Result<StatusCode, ApiError> {
    let Ticket { account_id, opaque_record } = verified(&app, &session, &ticket)?;
    let deleted = app.db.call(move |db| {
        let transaction = db.transaction()?;
        let sql = "SELECT 1 FROM accounts WHERE id = ?1 AND opaque_record = ?2";
        let account = params![account_id.to_string(), opaque_record];
        let current = transaction.query_row(sql, account, |_| Ok(())).optional()?;
        current.ok_or(ErrorCode::Expired)?;
        conversations::delete_account(&transaction, &account_id)?;
        Ok(transaction.commit()?)
    });
    deleted.await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn storage(
    session: Session,
    State(app): State<AppState>,
) -> Result<Json<StorageUse>, ApiError> {
    let limit = app.account_bytes;
    let storage = app.db.call(move |db| Ok(files::storage(db, &session.account_id, limit)?));
    Ok(Json(storage.await?))
}

/// Remplace le code de secours. L'ancien ne sert plus à rien.
pub async fn renew_recovery(
    session: Session,
    State(app): State<AppState>,
    Json(RenewRecovery { ticket, vault, recovery_proof }): Json<RenewRecovery>,
) -> Result<StatusCode, ApiError> {
    let Ticket { account_id, opaque_record } = verified(&app, &session, &ticket)?;
    let renewed = app.db.call(move |db| {
        let renewed = db.execute(
            "UPDATE accounts
             SET vault = ?3, key_by_password = ?4, key_by_recovery = ?5, recovery_hash = ?6
             WHERE id = ?1 AND opaque_record = ?2",
            params![
                account_id.to_string(),
                opaque_record,
                vault.vault.0,
                vault.key_by_password.0,
                vault.key_by_recovery.0,
                Sha256::digest(recovery_proof.0).as_slice(),
            ],
        )?;
        if renewed == 0 { Err(ErrorCode::Expired.into()) } else { Ok(()) }
    });
    renewed.await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Le mot de passe vérifié doit être celui du compte de cet appareil.
fn verified(app: &AppState, session: &Session, ticket: &Fixed<32>) -> Result<Ticket, ErrorCode> {
    let ticket = app.tickets.take(ticket, app.now());
    ticket.filter(|ticket| ticket.account_id == session.account_id).ok_or(ErrorCode::Expired)
}
