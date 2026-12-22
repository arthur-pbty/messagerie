//! Liste et déconnexion des appareils.

use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use messagerie_proto::{
    Bytes, DeviceId,
    api::{ConnectedDevice, ErrorCode},
};
use rusqlite::params;

use crate::{
    app::{AppState, Json},
    auth::Session,
    error::ApiError,
};

pub async fn list(
    session: Session,
    State(app): State<AppState>,
) -> Result<Json<Vec<ConnectedDevice>>, ApiError> {
    let rows = app.db.call(move |db| {
        let sql = "SELECT certificate, name, last_seen_at FROM devices WHERE account_id = ?1";
        let mut statement = db.prepare(sql)?;
        let rows = statement.query_map([session.account_id.to_string()], |row| {
            Ok((row.get::<_, Vec<u8>>(0)?, row.get(1)?, row.get(2)?))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    });
    let devices = rows.await?.into_iter().map(|(certificate, name, last_seen_at)| {
        let certificate = serde_json::from_slice(&certificate).map_err(|_| ErrorCode::Internal)?;
        Ok(ConnectedDevice { certificate, name: Bytes(name), last_seen_at })
    });
    Ok(Json(devices.collect::<Result<_, ApiError>>()?))
}

pub async fn disconnect(
    session: Session,
    State(app): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let id: DeviceId = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let deleted = app.db.call(move |db| {
        let sql = "DELETE FROM devices WHERE id = ?1 AND account_id = ?2";
        Ok(db.execute(sql, params![id.as_bytes(), session.account_id.to_string()])?)
    });
    match deleted.await? {
        0 => Err(ErrorCode::NotFound.into()),
        _ => Ok(StatusCode::NO_CONTENT),
    }
}
