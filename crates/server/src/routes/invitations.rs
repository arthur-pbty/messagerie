//! Liens d'ami.

use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use messagerie_proto::{
    AccountId, Bytes, InvitationId,
    api::{
        AcceptInvitation, ErrorCode, InvitationCreated, InvitationFound, NewInvitation,
        ReceivedCard,
    },
};
use rusqlite::{OptionalExtension, params};

use crate::{
    app::{AppState, ClientIp, Json},
    auth::Session,
    conversations,
    error::ApiError,
    limits::Action,
};

const LIFETIME_SECONDS: i64 = 10 * 60;
const MOST_PER_ACCOUNT: u32 = 10;

pub async fn create(
    session: Session,
    State(app): State<AppState>,
    Json(NewInvitation { id, card, sealed_secret }): Json<NewInvitation>,
) -> Result<Json<InvitationCreated>, ApiError> {
    let now = app.now();
    app.limits.check_account(Action::Invite, &session.account_id, now)?;
    let created = app.db.call(move |db| {
        let (account, expires_at) = (session.account_id.to_string(), now + LIFETIME_SECONDS);
        let transaction = db.transaction()?;
        // Un lien de trop remplace le plus ancien.
        transaction.execute(
            "DELETE FROM invitations WHERE account_id = ?1 AND id NOT IN (
                SELECT id FROM invitations WHERE account_id = ?1
                ORDER BY expires_at DESC, rowid DESC LIMIT ?2)",
            params![account, MOST_PER_ACCOUNT - 1],
        )?;
        transaction.execute(
            "INSERT INTO invitations (id, account_id, card, sealed_secret, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id.as_bytes(), account, card.0, sealed_secret.0, expires_at],
        )?;
        Ok(transaction.commit()?)
    });
    created.await?;
    Ok(Json(InvitationCreated { expires_in: LIFETIME_SECONDS }))
}

pub async fn find(
    State(app): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(id): Path<String>,
) -> Result<Json<InvitationFound>, ApiError> {
    let now = app.now();
    app.limits.check(Action::OpenInvitation, ip, None, now)?;
    let id = invitation_id(&id)?;
    let found = app.db.call(move |db| {
        let sql = "SELECT account_id, card, expires_at FROM invitations
            WHERE id = ?1 AND expires_at > ?2";
        let found = db.query_row(sql, params![id.as_bytes(), now], |row| {
            Ok((row.get::<_, String>(0)?, row.get(1)?, row.get::<_, i64>(2)?))
        });
        let (from, card, expires_at) = found.optional()?.ok_or(ErrorCode::Expired)?;
        let from = from.parse().map_err(|_| ErrorCode::Internal)?;
        Ok(InvitationFound { from, card: Bytes(card), expires_in: expires_at - now })
    });
    Ok(Json(found.await?))
}

pub async fn accept(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(AcceptInvitation { card, contact }): Json<AcceptInvitation>,
) -> Result<StatusCode, ApiError> {
    let now = app.now();
    let id = invitation_id(&id)?;
    let accepted = app.db.call(move |db| {
        let transaction = db.transaction()?;
        let sql = "DELETE FROM invitations WHERE id = ?1 AND expires_at > ?2
            RETURNING account_id, sealed_secret";
        let used = transaction.query_row(sql, params![id.as_bytes(), now], |row| {
            Ok((row.get::<_, String>(0)?, row.get(1)?))
        });
        let (inviter, sealed_secret) = used.optional()?.ok_or(ErrorCode::Expired)?;
        let inviter: AccountId = inviter.parse().map_err(|_| ErrorCode::Internal)?;
        if inviter == session.account_id {
            // La transaction est abandonnée : le lien reste valable.
            return Err(ErrorCode::InvalidRequest.into());
        }
        let received = ReceivedCard { card, sealed_secret: Bytes(sealed_secret) };
        conversations::befriend(&transaction, &inviter, &received, &session.account_id, &contact)?;
        Ok(transaction.commit()?)
    });
    accepted.await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Un lien mal recopié n'a jamais existé : pour la personne, il ne marche plus.
fn invitation_id(text: &str) -> Result<InvitationId, ErrorCode> {
    text.parse().map_err(|_| ErrorCode::Expired)
}
