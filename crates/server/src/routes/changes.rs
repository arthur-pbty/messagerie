//! Ce qui a changé pour un compte.

use std::{pin::pin, time::Duration};

use axum::extract::State;
use messagerie_proto::api::{Changes, ErrorCode, Latest};
use serde::Deserialize;
use tokio::time::sleep;

use crate::{
    app::{AppState, Json, Query},
    auth::Session,
    conversations,
    error::ApiError,
};

/// Moins que les 30 secondes au bout desquelles les apps abandonnent, et que les
/// délais habituels des proxys.
const LONGEST_WAIT: Duration = Duration::from_secs(25);

#[derive(Deserialize)]
pub struct Since {
    since: u64,
}

pub async fn list(
    session: Session,
    State(app): State<AppState>,
    Query(Since { since }): Query<Since>,
) -> Result<Json<Changes>, ApiError> {
    let since = app.known_version(since);
    let changes =
        app.db.call(move |db| Ok(conversations::changes(db, &session.account_id, since)?));
    let changes = changes.await?;
    Ok(Json(Changes { version: app.shown_version(changes.version), ..changes }))
}

/// Répond dès que la version n'est plus `since`, ou au bout de `LONGEST_WAIT`.
pub async fn wait(
    session: Session,
    State(app): State<AppState>,
    Query(Since { since }): Query<Since>,
) -> Result<Json<Latest>, ApiError> {
    let mut writes = app.db.writes();
    let mut too_long = pin!(sleep(LONGEST_WAIT));
    loop {
        let version = app.db.call(move |db| {
            let version = conversations::version(db, &session.device_id)?;
            Ok(version.ok_or(ErrorCode::SessionRevoked)?)
        });
        let version = app.shown_version(version.await?);
        if version != since || too_long.is_elapsed() {
            return Ok(Json(Latest { version }));
        }
        tokio::select! {
            Ok(()) = writes.changed() => {}
            () = &mut too_long => {}
        }
    }
}
