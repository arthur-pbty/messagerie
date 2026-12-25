//! Assemblage du serveur.

use std::{
    net::{IpAddr, SocketAddr},
    num::NonZeroU32,
    ops::Deref,
    path::PathBuf,
    sync::{Arc, Once},
};

use axum::{
    Router,
    extract::{ConnectInfo, DefaultBodyLimit, FromRequest, FromRequestParts},
    http::{HeaderMap, request::Parts},
    middleware::map_response,
    response::{IntoResponse, Response},
    routing::{any, delete, get, post},
};
use messagerie_proto::{
    AccountId, Fixed,
    api::{CHUNK_BYTES, ErrorCode},
    opaque::Suite,
};
use opaque_ke::ServerSetup;
use rand::{Rng, rngs::OsRng};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::{
    Clock, Config,
    arrivals::Arrivals,
    cleanup,
    config::{Proxy, RelaySettings},
    db::Db,
    error::{ApiError, StartError},
    expire,
    expiring::Expiring,
    limits::Limits,
    push::{Courier, Pushes},
    routes::{
        account, arrivals as arrival_routes, calls, changes, conversations, devices, files,
        invitations,
        login::{self, Login, Ticket},
        push as push_routes,
        recover::{self, Recovery},
        register, scheduled as scheduled_routes, settings,
    },
    scheduled,
    signals::Mailboxes,
    waits::Waits,
    web,
};

const LARGEST_BODY: usize = 64 * 1024;
/// Le plus long message, chiffré pour le groupe et recopié pour chaque compte.
const LARGEST_ENTRY: usize = 128 * 1024;
const STEP_SECONDS: i64 = 5 * 60;

pub struct App {
    pub router: Router,
    state: AppState,
}

impl App {
    /// Efface ce qui ne sert plus. À faire de temps en temps.
    pub async fn cleanup(&self) {
        let now = self.state.now();
        // L'erreur est déjà dans le journal, et le prochain passage rattrapera.
        let _ = self.state.db.call(move |db| Ok(cleanup::run(db, now)?)).await;
    }

    /// Fait partir les messages programmés dont l'heure est venue, et disparaître les
    /// messages éphémères. À faire souvent : c'est leur précision.
    pub async fn release(&self) {
        let now = self.state.now();
        let release = move |db: &mut Connection| {
            let transaction = db.transaction()?;
            scheduled::release(&transaction, now)?;
            expire::vanish(&transaction, now)?;
            Ok(transaction.commit()?)
        };
        // Comme pour `cleanup`.
        let _ = self.state.db.call(release).await;
    }

    /// Réveille les appareils qui ont du nouveau. À faire souvent, sans attendre la fin
    /// du passage précédent : un service de notification peut être lent.
    pub fn push(&self) -> impl Future<Output = ()> + Send + use<> {
        let state = self.state.clone();
        async move {
            // Comme pour `cleanup`.
            let _ = state.pushes.run(&state.db, state.now()).await;
        }
    }
}

pub fn app(
    config: &Config,
    clock: Arc<dyn Clock>,
    courier: Arc<dyn Courier>,
) -> Result<App, StartError> {
    let state = AppState::new(config, clock, courier)?;
    let entry = DefaultBodyLimit::max(LARGEST_ENTRY);
    let chunk = DefaultBodyLimit::max(CHUNK_BYTES as usize);
    let api = Router::new()
        .route("/v1/register/start", post(register::start))
        .route("/v1/register/finish", post(register::finish))
        .route("/v1/login/start", post(login::start))
        .route("/v1/login/finish", post(login::finish))
        .route("/v1/devices", get(devices::list).post(login::add_device))
        .route("/v1/devices/{id}", delete(devices::disconnect))
        .route("/v1/arrivals", post(arrival_routes::open))
        .route("/v1/arrivals/accept", post(arrival_routes::accept))
        .route("/v1/arrivals/collect", post(arrival_routes::collect))
        .route("/v1/recover/start", post(recover::start))
        .route("/v1/recover/finish", post(recover::finish))
        .route("/v1/account/delete", post(account::delete))
        .route("/v1/account/recovery", post(account::renew_recovery))
        .route("/v1/account/storage", get(account::storage))
        .route("/v1/account/settings", get(settings::read).post(settings::write))
        .route("/v1/invitations", post(invitations::create))
        .route("/v1/invitations/{id}", get(invitations::find))
        .route("/v1/invitations/{id}/accept", post(invitations::accept))
        .route("/v1/changes", get(changes::list))
        .route("/v1/wait", get(changes::wait))
        .route("/v1/conversations/{id}", delete(conversations::leave))
        .route("/v1/conversations/{id}/contact", post(conversations::save_contact))
        .route("/v1/conversations/{id}/group", get(conversations::group))
        .route("/v1/conversations/{id}/changes", post(conversations::change).layer(entry))
        .route(
            "/v1/conversations/{id}/messages",
            get(conversations::history).post(conversations::send).layer(entry),
        )
        .route("/v1/conversations/{id}/messages/{message}", delete(conversations::erase))
        .route(
            "/v1/conversations/{id}/scheduled",
            get(scheduled_routes::list).post(scheduled_routes::deposit).layer(entry),
        )
        .route("/v1/conversations/{id}/scheduled/{message}", delete(scheduled_routes::cancel))
        .route("/v1/conversations/{id}/entries", get(conversations::entries))
        .route("/v1/conversations/{id}/read", post(conversations::read))
        .route("/v1/conversations/{id}/files", post(files::create))
        .route("/v1/conversations/{id}/signals", post(calls::signal).layer(entry))
        .route("/v1/signals", get(calls::signals))
        .route("/v1/relay", get(calls::relay))
        .route("/v1/push", post(push_routes::subscribe).delete(push_routes::unsubscribe))
        .route("/v1/push/key", get(push_routes::key))
        .route("/v1/push/why", post(push_routes::why))
        .route("/v1/files/{id}/{place}", get(files::read).post(files::write).layer(chunk))
        .route("/v1", any(not_found))
        .route("/v1/", any(not_found))
        .route("/v1/{*unknown}", any(not_found))
        .layer(DefaultBodyLimit::max(LARGEST_BODY))
        .layer(map_response(web::never_stored))
        .with_state(state.clone());
    let router = match &config.web_dir {
        Some(dir) if !dir.join("index.html").is_file() => {
            let dir = dir.display();
            return Err(format!("MESSAGERIE_WEB_DIR : le site n'est pas dans {dir}").into());
        }
        Some(dir) => api.merge(web::site(dir)),
        None => api.fallback(not_found),
    };
    Ok(App { router: router.layer(map_response(web::secured)), state })
}

async fn not_found() -> ApiError {
    ErrorCode::NotFound.into()
}

#[derive(Clone)]
pub struct AppState(Arc<Shared>);

pub struct Shared {
    pub(crate) db: Db,
    pub(crate) limits: Limits,
    pub(crate) opaque: ServerSetup<Suite>,
    pub(crate) registrations: Expiring<AccountId, ()>,
    pub(crate) logins: Expiring<Fixed<16>, Login>,
    pub(crate) tickets: Expiring<Fixed<32>, Ticket>,
    pub(crate) recoveries: Expiring<Fixed<32>, Recovery>,
    pub(crate) arrivals: Arrivals,
    pub(crate) signals: Mailboxes,
    pub(crate) relay: Option<RelaySettings>,
    pub(crate) pushes: Pushes,
    pub(crate) waits: Waits,
    clock: Arc<dyn Clock>,
    /// Tiré au hasard à chaque démarrage. Voir `shown_version`.
    run: NonZeroU32,
    proxy: Proxy,
    /// La place que les fichiers d'un compte peuvent prendre.
    pub(crate) account_bytes: u64,
    pub(crate) data_dir: PathBuf,
    reserve_bytes: u64,
    /// Le réglage semble oublié, et le journal l'a déjà dit.
    proxy_reported: Once,
}

impl AppState {
    fn new(
        config: &Config,
        clock: Arc<dyn Clock>,
        courier: Arc<dyn Courier>,
    ) -> Result<Self, StartError> {
        let db = Db::open(&config.data_dir)?;
        let opaque = opaque_keys(&db.lock())?;
        let pushes = Pushes::new(&db.lock(), config.site.clone(), courier)?;
        Ok(Self(Arc::new(Shared {
            db,
            limits: Limits::default(),
            opaque,
            registrations: Expiring::new(STEP_SECONDS),
            logins: Expiring::new(STEP_SECONDS),
            tickets: Expiring::new(STEP_SECONDS),
            recoveries: Expiring::new(STEP_SECONDS),
            arrivals: Arrivals::default(),
            signals: Mailboxes::new(clock.now()),
            relay: config.relay.clone(),
            pushes,
            waits: Waits::default(),
            clock,
            run: OsRng.r#gen(),
            proxy: config.proxy,
            account_bytes: config.account_bytes,
            data_dir: config.data_dir.clone(),
            reserve_bytes: config.reserve_bytes,
            proxy_reported: Once::new(),
        })))
    }
}

impl Deref for AppState {
    type Target = Shared;

    fn deref(&self) -> &Shared {
        &self.0
    }
}

impl Shared {
    pub(crate) fn now(&self) -> i64 {
        self.clock.now()
    }

    /// Refuse un fichier de cette taille si le disque du serveur est presque plein.
    pub(crate) fn has_room_for(&self, size: u64) -> Result<(), ApiError> {
        let disk = rustix::fs::statvfs(&self.data_dir).map_err(|error| {
            tracing::error!(%error, "place libre inconnue");
            ErrorCode::Internal
        })?;
        let free = disk.f_bavail.saturating_mul(disk.f_frsize);
        if free < self.reserve_bytes.saturating_add(size) {
            tracing::error!(free, "le disque est presque plein : fichier refusé");
            return Err(ErrorCode::StorageFull.into());
        }
        Ok(())
    }

    /// Les versions telles que les apps les connaissent ne valent que jusqu'au
    /// prochain démarrage. Une base ramenée en arrière finit sinon par rattraper
    /// celle d'une app restée ouverte, qui croirait n'avoir rien manqué.
    pub(crate) fn shown_version(&self, version: u64) -> u64 {
        u64::from(self.run.get()) << 32 | version
    }

    /// La version d'un compte, à partir de ce qu'une app connaît. 0 si elle ne
    /// connaît rien d'utile.
    pub(crate) fn known_version(&self, shown: u64) -> u64 {
        let ours = shown >> 32 == u64::from(self.run.get());
        if ours { shown & u64::from(u32::MAX) } else { 0 }
    }
}

/// Clés d'OPAQUE, créées au premier démarrage puis toujours les mêmes.
fn opaque_keys(db: &Connection) -> Result<ServerSetup<Suite>, StartError> {
    let saved: Option<Vec<u8>> = db
        .query_row("SELECT value FROM secrets WHERE name = 'opaque'", [], |row| row.get(0))
        .optional()?;
    if let Some(saved) = saved {
        return Ok(ServerSetup::deserialize(&saved)?);
    }
    let keys = ServerSetup::new(&mut OsRng);
    db.execute("INSERT INTO secrets VALUES ('opaque', ?1)", [keys.serialize().as_slice()])?;
    Ok(keys)
}

/// JSON, avec nos erreurs au lieu de celles d'axum.
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(ApiError))]
pub struct Json<T>(pub T);

impl<T: Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}

/// Ce qui suit le `?` dans l'adresse, avec nos erreurs au lieu de celles d'axum.
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(ApiError))]
pub struct Query<T>(pub T);

/// Adresse du visiteur. Elle ne sert qu'à limiter les essais, et reste en mémoire.
pub struct ClientIp(pub IpAddr);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &AppState) -> Result<Self, ApiError> {
        let peer = ConnectInfo::<SocketAddr>::from_request_parts(parts, app)
            .await
            .map_err(|_| ErrorCode::Internal)?;
        let forwarded = last_forwarded(&parts.headers);
        let believed = match app.proxy {
            Proxy::None => false,
            Proxy::Anyone => true,
            Proxy::At(proxy) => peer.ip().to_canonical() == proxy.to_canonical(),
        };
        if believed {
            return Ok(Self(forwarded.unwrap_or(peer.ip())));
        }
        if forwarded.is_some() && app.proxy == Proxy::None {
            app.proxy_reported.call_once(|| {
                tracing::warn!(
                    "un proxy semble placé devant le serveur : sans son adresse \
                     dans MESSAGERIE_TRUST_PROXY, tous les visiteurs partagent la même \
                     limite d'essais"
                );
            });
        }
        Ok(Self(peer.ip()))
    }
}

/// La dernière adresse est celle qu'a vue le proxy. Les précédentes ont pu être
/// inventées par le visiteur.
fn last_forwarded(headers: &HeaderMap) -> Option<IpAddr> {
    let value = headers.get_all("x-forwarded-for").iter().next_back()?.to_str().ok()?;
    value.rsplit(',').next()?.trim().parse().ok()
}
