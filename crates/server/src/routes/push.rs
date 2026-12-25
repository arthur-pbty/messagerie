//! S'abonner aux notifications, et demander pourquoi on a été réveillé.

use axum::{extract::State, http::StatusCode};
use messagerie_proto::api::{PushKey, Subscription, Woken};

use crate::{
    app::{AppState, Json},
    auth::Session,
    error::ApiError,
    push,
};

pub async fn key(_: Session, State(app): State<AppState>) -> Json<PushKey> {
    Json(PushKey { key: app.pushes.public_key() })
}

pub async fn subscribe(
    session: Session,
    State(app): State<AppState>,
    Json(Subscription { endpoint }): Json<Subscription>,
) -> Result<StatusCode, ApiError> {
    app.db.call(move |db| push::subscribe(db, &session.device_id, &endpoint)).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn unsubscribe(
    session: Session,
    State(app): State<AppState>,
) -> Result<StatusCode, ApiError> {
    app.db.call(move |db| Ok(push::unsubscribe(db, &session.device_id)?)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sans jeton : ce qui se réveille n'est pas l'app, et n'a que cette adresse, secrète
/// elle aussi.
pub async fn why(
    State(app): State<AppState>,
    Json(Subscription { endpoint }): Json<Subscription>,
) -> Result<Json<Woken>, ApiError> {
    let now = app.now();
    let call = app.db.call(move |db| push::is_call(db, &endpoint, now)).await?;
    Ok(Json(Woken { call }))
}
