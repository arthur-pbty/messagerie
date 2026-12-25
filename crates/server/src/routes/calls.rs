//! Appels.

use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use messagerie_proto::{
    ConversationId,
    api::{ErrorCode, NewSignal, Relay, Signals},
};

use super::conversations::After;
use crate::{
    app::{AppState, Json, Query},
    auth::Session,
    error::ApiError,
    limits::Action,
    relay, signals,
};

pub async fn signal(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(new): Json<NewSignal>,
) -> Result<StatusCode, ApiError> {
    let id: ConversationId = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let now = app.now();
    app.limits.check_account(Action::Call, &session.account_id, now)?;
    let checked = app.db.call(move |db| {
        signals::check(db, &id, &session.account_id, &new)?;
        Ok((session, new))
    });
    let (session, new) = checked.await?;
    app.signals.deposit(id, &session, new, now);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn signals(
    session: Session,
    State(app): State<AppState>,
    Query(After { after }): Query<After>,
) -> Json<Signals> {
    Json(app.signals.after(&session, after, app.now()))
}

pub async fn relay(_: Session, State(app): State<AppState>) -> Json<Relay> {
    Json(relay::access(app.relay.as_ref(), app.now()))
}
