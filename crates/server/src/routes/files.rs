//! Envoi et lecture des fichiers, morceau par morceau.

use axum::{
    body::Bytes,
    extract::{Path, State, rejection::BytesRejection},
    http::StatusCode,
};
use messagerie_proto::{
    ConversationId, FileId,
    api::{ErrorCode, FileCreated, LARGEST_FILE, NewFile},
};

use crate::{
    app::{AppState, Json},
    auth::Session,
    error::ApiError,
    files,
    limits::Action,
};

pub async fn create(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(NewFile { size }): Json<NewFile>,
) -> Result<Json<FileCreated>, ApiError> {
    let id: ConversationId = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let (limit, now) = (app.account_bytes, app.now());
    app.limits.check_account(Action::Write, &session.account_id, now)?;
    app.has_room_for(size.min(LARGEST_FILE))?;
    let created = app.db.call(move |db| {
        let transaction = db.transaction()?;
        let id = files::create(&transaction, &id, &session.account_id, size, limit, now)?;
        transaction.commit()?;
        Ok(FileCreated { id })
    });
    Ok(Json(created.await?))
}

pub async fn write(
    session: Session,
    State(app): State<AppState>,
    Path(place): Path<(String, String)>,
    chunk: Result<Bytes, BytesRejection>,
) -> Result<StatusCode, ApiError> {
    let ((file, place), chunk) = (chunk_place(&place)?, chunk?);
    app.has_room_for(chunk.len() as u64)?;
    let written =
        app.db.call(move |db| files::write(db, &file, &session.account_id, place, &chunk));
    written.await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn read(
    session: Session,
    State(app): State<AppState>,
    Path(place): Path<(String, String)>,
) -> Result<Vec<u8>, ApiError> {
    let (file, place) = chunk_place(&place)?;
    app.db.call(move |db| files::read(db, &file, &session.account_id, place)).await
}

fn chunk_place((file, place): &(String, String)) -> Result<(FileId, u32), ErrorCode> {
    let file = file.parse().map_err(|_| ErrorCode::NotFound)?;
    Ok((file, place.parse().map_err(|_| ErrorCode::InvalidRequest)?))
}
