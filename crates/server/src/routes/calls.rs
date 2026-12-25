//! Appels, et « écrit… ».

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
    conversations,
    error::ApiError,
    limits::Action,
    push, relay, signals,
};

pub async fn signal(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(new): Json<NewSignal>,
) -> Result<StatusCode, ApiError> {
    let id: ConversationId = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let now = app.now();
    let action = if new.typing { Action::Type } else { Action::Call };
    app.limits.check_account(action, &session.account_id, now)?;
    let checked = app.db.call(move |db| {
        signals::check(db, &id, &session.account_id, &new)?;
        if new.ring {
            push::wake_others(db, &id, &session.account_id, true)?;
        }
        let heard = !new.typing || conversations::show_presence(db, &id)?;
        Ok((session, new, heard))
    });
    let (session, new, heard) = checked.await?;
    if heard {
        app.signals.deposit(id, &session, new, now);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn signals(
    session: Session,
    State(app): State<AppState>,
    Query(After { after }): Query<After>,
) -> Json<Signals> {
    Json(app.signals.after(&session, after, app.now()))
}

/// Rien pour un compte sans ami : il n'a personne à appeler, et la connexion est celle
/// d'une maison.
pub async fn relay(session: Session, State(app): State<AppState>) -> Result<Json<Relay>, ApiError> {
    let account = session.account_id;
    let sql = "SELECT EXISTS (SELECT 1 FROM participants
        WHERE account_id = ?1 AND status = 'friends')";
    let friends = app
        .db
        .call(move |db| Ok(db.query_row(sql, [account.to_string()], |row| row.get::<_, bool>(0))?));
    let settings = if friends.await? { app.relay.as_ref() } else { None };
    Ok(Json(relay::access(settings, &account, app.now())))
}
