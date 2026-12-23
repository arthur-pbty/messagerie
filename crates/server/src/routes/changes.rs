//! Ce qui a changé pour un compte.

use axum::extract::State;
use messagerie_proto::api::Changes;
use serde::Deserialize;

use crate::{
    app::{AppState, Json, Query},
    auth::Session,
    conversations,
    error::ApiError,
};

#[derive(Deserialize)]
pub struct Since {
    since: u64,
}

pub async fn list(
    session: Session,
    State(app): State<AppState>,
    Query(Since { since }): Query<Since>,
) -> Result<Json<Changes>, ApiError> {
    let changes =
        app.db.call(move |db| Ok(conversations::changes(db, &session.account_id, since)?));
    Ok(Json(changes.await?))
}
