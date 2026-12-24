//! Messages programmés.

use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use messagerie_proto::{
    ConversationId, MessageId,
    api::{ErrorCode, NewScheduled, Scheduled},
};

use crate::{
    app::{AppState, Json},
    auth::Session,
    error::ApiError,
    limits::Action,
    scheduled,
};

pub async fn list(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Vec<Scheduled>>, ApiError> {
    let id: ConversationId = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let listed = app.db.call(move |db| scheduled::list(db, &id, &session.account_id));
    Ok(Json(listed.await?))
}

pub async fn deposit(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(new): Json<NewScheduled>,
) -> Result<StatusCode, ApiError> {
    let id: ConversationId = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let now = app.now();
    app.limits.check_account(Action::Write, &session.account_id, now)?;
    let deposited = app.db.call(move |db| {
        let transaction = db.transaction()?;
        scheduled::deposit(&transaction, &id, &session, &new, now)?;
        Ok(transaction.commit()?)
    });
    deposited.await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn cancel(
    session: Session,
    State(app): State<AppState>,
    Path((id, message)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let id: ConversationId = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let message: MessageId = message.parse().map_err(|_| ErrorCode::NotFound)?;
    let now = app.now();
    app.limits.check_account(Action::Write, &session.account_id, now)?;
    let cancelled = app.db.call(move |db| {
        let transaction = db.transaction()?;
        scheduled::cancel(&transaction, &id, &session, &message, now)?;
        Ok(transaction.commit()?)
    });
    cancelled.await?;
    Ok(StatusCode::NO_CONTENT)
}
