//! Discussions.

use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use messagerie_proto::{
    ConversationId,
    api::{ErrorCode, SaveContact},
};

use crate::{
    app::{AppState, Json},
    auth::Session,
    conversations,
    error::ApiError,
};

pub async fn save_contact(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<SaveContact>,
) -> Result<StatusCode, ApiError> {
    let id = conversation_id(&id)?;
    let saved = app.db.call(move |db| {
        let transaction = db.transaction()?;
        let saved = conversations::save_contact(&transaction, &id, &session.account_id, &body)?;
        transaction.commit()?;
        Ok(saved || body.from_card)
    });
    done(saved.await?)
}

pub async fn leave(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let id = conversation_id(&id)?;
    let left = app.db.call(move |db| {
        let transaction = db.transaction()?;
        let left = conversations::leave(&transaction, &id, &session.account_id)?;
        transaction.commit()?;
        Ok(left)
    });
    done(left.await?)
}

fn conversation_id(text: &str) -> Result<ConversationId, ErrorCode> {
    text.parse().map_err(|_| ErrorCode::NotFound)
}

fn done(done: bool) -> Result<StatusCode, ApiError> {
    if done { Ok(StatusCode::NO_CONTENT) } else { Err(ErrorCode::NotFound.into()) }
}
