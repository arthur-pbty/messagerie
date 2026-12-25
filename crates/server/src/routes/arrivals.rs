//! Connexion d'un appareil par un téléphone déjà connecté.

use axum::extract::State;
use messagerie_proto::api::{
    AcceptArrival, CollectArrival, DeviceAdded, ErrorCode, OpenArrival, Welcomed, arrival_slot,
};

use crate::{
    app::{AppState, ClientIp, Json},
    error::ApiError,
    limits::Action,
    routes::login::let_in,
};

pub async fn open(
    State(app): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(OpenArrival { slot }): Json<OpenArrival>,
) -> Result<(), ApiError> {
    let now = app.now();
    app.limits.check(Action::Arrive, ip, None, now)?;
    app.arrivals.open(slot, now);
    Ok(())
}

/// L'appareil n'est ajouté que si quelqu'un attend encore devant la case.
pub async fn accept(
    State(app): State<AppState>,
    Json(AcceptArrival { slot, ticket, device, parcel }): Json<AcceptArrival>,
) -> Result<(), ApiError> {
    let now = app.now();
    let ticket = app.tickets.take(&ticket, now).ok_or(ErrorCode::Expired)?;
    let shared = app.clone();
    let accepted = app.db.call(move |db| {
        shared.arrivals.fill(&slot, now, || {
            let DeviceAdded { token } = let_in(db, &ticket, &device, now)?;
            Ok(Welcomed { token, parcel })
        })
    });
    accepted.await
}

pub async fn collect(
    State(app): State<AppState>,
    Json(CollectArrival { secret }): Json<CollectArrival>,
) -> Result<Json<Option<Welcomed>>, ApiError> {
    Ok(Json(app.arrivals.collect(&arrival_slot(&secret), app.now())?))
}
