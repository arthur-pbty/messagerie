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

#[derive(Deserialize)]
pub struct Known {
    since: u64,
    /// Le dernier signal d'appel entendu.
    heard: Option<u64>,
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

/// Répond dès que la version n'est plus `since`, qu'un signal d'appel suit `heard`,
/// au bout de `LONGEST_WAIT`, ou quand trop d'autres attendent pour cet appareil.
pub async fn wait(
    session: Session,
    State(app): State<AppState>,
    Query(Known { since, heard }): Query<Known>,
) -> Result<Json<Latest>, ApiError> {
    let (mut writes, mut arrivals) = (app.db.writes(), app.signals.arrivals());
    let device_id = session.device_id;
    let mut replaced = app.waits.enter(device_id);
    let mut leaving = false;
    // Une app d'avant les appels ne les attend pas.
    let heard = heard.unwrap_or(u64::MAX);
    let mut too_long = pin!(sleep(LONGEST_WAIT));
    loop {
        let version = app.db.call(move |db| {
            let version = conversations::version(db, &device_id)?;
            Ok(version.ok_or(ErrorCode::SessionRevoked)?)
        });
        let version = app.shown_version(version.await?);
        let signal = app.signals.latest(&session, heard, app.now());
        if version != since || signal != heard || leaving || too_long.is_elapsed() {
            return Ok(Json(Latest { version, signal }));
        }
        tokio::select! {
            Ok(()) = writes.changed() => {}
            Ok(()) = arrivals.changed() => {}
            () = &mut too_long => {}
            _ = &mut replaced => leaving = true,
        }
    }
}
