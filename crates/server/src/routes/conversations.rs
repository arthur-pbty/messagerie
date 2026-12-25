//! Discussions.

use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use messagerie_proto::{
    ConversationId, MessageId,
    api::{
        ChangeAccepted, Entries, ErrorCode, GroupState, History, MessageAccepted, NewChange,
        NewMessage, ReadUpTo, SaveContact,
    },
};
use serde::Deserialize;

use crate::{
    amend,
    app::{AppState, Json, Query},
    auth::Session,
    conversations,
    error::ApiError,
    journal,
    limits::Action,
    push,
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

pub async fn group(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<GroupState>, ApiError> {
    let id = conversation_id(&id)?;
    let group = app.db.call(move |db| journal::group(db, &id, &session.account_id));
    Ok(Json(group.await?))
}

pub async fn change(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(change): Json<NewChange>,
) -> Result<Json<ChangeAccepted>, ApiError> {
    let (id, now) = (conversation_id(&id)?, app.now());
    app.limits.check_account(Action::Write, &session.account_id, now)?;
    let accepted = app.db.call(move |db| {
        let transaction = db.transaction()?;
        let seq = journal::change(&transaction, &id, &session, &change, now)?;
        transaction.commit()?;
        Ok(ChangeAccepted { seq })
    });
    Ok(Json(accepted.await?))
}

pub async fn send(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(message): Json<NewMessage>,
) -> Result<Json<MessageAccepted>, ApiError> {
    let (id, now) = (conversation_id(&id)?, app.now());
    app.limits.check_account(Action::Write, &session.account_id, now)?;
    let signals = app.clone();
    let accepted = app.db.call(move |db| {
        let transaction = db.transaction()?;
        let accepted = journal::send(&transaction, &id, &session, &message, now)?;
        transaction.commit()?;
        // Avant que l'ami ne soit réveillé par cette écriture.
        signals.signals.stop_typing(id, &session, now);
        Ok(accepted)
    });
    Ok(Json(accepted.await?))
}

#[derive(Deserialize)]
pub struct After {
    pub after: u64,
}

pub async fn entries(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Query(After { after }): Query<After>,
) -> Result<Json<Entries>, ApiError> {
    let id = conversation_id(&id)?;
    let entries = app.db.call(move |db| journal::entries(db, &id, &session.account_id, after));
    Ok(Json(entries.await?))
}

/// Une page, ou des messages précis.
#[derive(Deserialize)]
pub struct Wanted {
    before: Option<u64>,
    /// Séparés par des virgules.
    ids: Option<String>,
}

pub async fn history(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Query(Wanted { before, ids }): Query<Wanted>,
) -> Result<Json<History>, ApiError> {
    let id = conversation_id(&id)?;
    let ids = ids.map(|ids| ids.split(',').map(str::parse).collect::<Result<Vec<MessageId>, _>>());
    let ids = ids.transpose().map_err(|_| ErrorCode::InvalidRequest)?;
    let history = app.db.call(move |db| match ids {
        Some(ids) => journal::find(db, &id, &session.account_id, &ids),
        None => journal::history(db, &id, &session.account_id, before),
    });
    Ok(Json(history.await?))
}

/// Efface un message pour soi seulement.
pub async fn erase(
    session: Session,
    State(app): State<AppState>,
    Path((id, message)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let id = conversation_id(&id)?;
    let message: MessageId = message.parse().map_err(|_| ErrorCode::NotFound)?;
    let erased = app.db.call(move |db| {
        let transaction = db.transaction()?;
        let erased = amend::erase(&transaction, &id, &session.account_id, &message)?;
        if erased {
            push::correct_own(&transaction, &session.account_id, &session.device_id)?;
        }
        transaction.commit()?;
        Ok(erased)
    });
    done(erased.await?)
}

pub async fn read(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(ReadUpTo { seq }): Json<ReadUpTo>,
) -> Result<StatusCode, ApiError> {
    let (id, now) = (conversation_id(&id)?, app.now());
    let read = app.db.call(move |db| {
        let transaction = db.transaction()?;
        journal::read(&transaction, &id, &session, seq, now)?;
        Ok(transaction.commit()?)
    });
    read.await?;
    Ok(StatusCode::NO_CONTENT)
}

fn conversation_id(text: &str) -> Result<ConversationId, ErrorCode> {
    text.parse().map_err(|_| ErrorCode::NotFound)
}

fn done(done: bool) -> Result<StatusCode, ApiError> {
    if done { Ok(StatusCode::NO_CONTENT) } else { Err(ErrorCode::NotFound.into()) }
}
