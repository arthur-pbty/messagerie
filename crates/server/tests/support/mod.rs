//! Un vrai serveur, sans réseau, et des connexions qui se comportent mal.
#![allow(dead_code, reason = "chaque fichier de tests n'en utilise qu'une partie")]

pub mod device;
pub mod phone;

use std::{
    collections::BTreeMap,
    fs, io,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI64, Ordering},
    },
};

use async_trait::async_trait;
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::connect_info::MockConnectInfo,
    http::{self, header},
};
use messagerie_core::{
    Client, Method, NetworkError, Record, Request, Response, Storage, StorageError, Transport,
};
use messagerie_server::{App, Clock, Config, Courier, Proxy, Push, RelaySettings, app};
use serde_json::Value;
use tempfile::TempDir;
use tower::ServiceExt;
use zeroize::Zeroizing;

/// L'adresse du proxy de `behind_a_proxy`.
pub const PROXY: &str = "127.0.0.1";

pub struct TestServer {
    pub clock: Arc<ManualClock>,
    pub courier: Arc<FakeCourier>,
    pub data_dir: TempDir,
    settings: Settings,
    app: App,
}

/// Ce qu'un test change dans les réglages du serveur.
#[derive(Clone, Default)]
struct Settings {
    proxy: Proxy,
    web_dir: Option<PathBuf>,
    account_bytes: Option<u64>,
    reserve_bytes: u64,
    relay: Option<RelaySettings>,
    site: Option<String>,
}

impl TestServer {
    pub fn start() -> Self {
        Self::with(Settings::default())
    }

    /// Chaque compte ne peut garder que ce nombre d'octets de fichiers.
    pub fn with_room(account_bytes: u64) -> Self {
        Self::with(Settings { account_bytes: Some(account_bytes), ..Settings::default() })
    }

    /// Le disque n'a plus la place de garder autant d'octets libres.
    pub fn with_a_full_disk() -> Self {
        Self::with(Settings { reserve_bytes: u64::MAX, ..Settings::default() })
    }

    pub fn with_relay(urls: &[&str], secret: &str) -> Self {
        let urls = urls.iter().map(|url| (*url).to_owned()).collect();
        let relay = Some(RelaySettings { urls, secret: secret.to_owned() });
        Self::with(Settings { relay, ..Settings::default() })
    }

    /// Prévient les appareils dont l'app est fermée.
    pub fn with_push() -> Self {
        let site = Some("https://messagerie.example".to_owned());
        Self::with(Settings { site, ..Settings::default() })
    }

    pub fn behind_a_proxy() -> Self {
        Self::with(Settings { proxy: Proxy::At(PROXY.parse().unwrap()), ..Settings::default() })
    }

    fn with(settings: Settings) -> Self {
        let clock = Arc::new(ManualClock(AtomicI64::new(1_800_000_000)));
        let data_dir = tempfile::tempdir().unwrap();
        let courier = Arc::new(FakeCourier::default());
        let app = start(data_dir.path(), &settings, clock.clone(), courier.clone());
        Self { clock, courier, data_dir, settings, app }
    }

    /// Le site est dans le dossier des données, à un `..` de la base.
    pub fn with_site(files: &[(&str, &str)]) -> Self {
        let mut server = Self::start();
        let site = server.data_dir.path().join("site");
        for (name, content) in files {
            let file = site.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        server.settings.web_dir = Some(site);
        server.restart();
        server
    }

    /// Comme après une mise à jour : la mémoire est perdue, la base reste.
    pub fn restart(&mut self) {
        let (clock, courier) = (self.clock.clone(), self.courier.clone());
        self.app = start(self.data_dir.path(), &self.settings, clock, courier);
    }

    /// Le ménage que le serveur fait toutes les heures.
    pub async fn cleanup(&self) {
        self.app.cleanup().await;
    }

    /// Ce que le serveur fait chaque seconde pour les messages programmés.
    pub async fn release(&self) {
        self.app.release().await;
    }

    /// Ce que le serveur fait juste après.
    pub async fn push(&self) {
        self.app.push().await;
    }

    pub fn visitor(&self, ip: &str) -> InProcess {
        InProcess { router: self.seen_from(ip), forwarded_for: None }
    }

    pub fn seen_from(&self, ip: &str) -> Router {
        let peer = SocketAddr::new(ip.parse().unwrap(), 50_000);
        self.app.router.clone().layer(MockConnectInfo(peer))
    }

    pub fn database(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.data_dir.path().join("messagerie.db")).unwrap()
    }
}

fn start(
    data_dir: &Path,
    settings: &Settings,
    clock: Arc<ManualClock>,
    courier: Arc<FakeCourier>,
) -> App {
    let Settings { proxy, web_dir, account_bytes, reserve_bytes, relay, site } = settings.clone();
    let config = Config {
        data_dir: data_dir.to_owned(),
        listen: "127.0.0.1:0".parse().unwrap(),
        web_dir,
        proxy,
        reserve_bytes,
        account_bytes: account_bytes.unwrap_or(5 << 30),
        relay,
        site,
    };
    app(&config, clock, courier).unwrap()
}

/// Les services de notification, sans réseau.
#[derive(Default)]
pub struct FakeCourier {
    sent: Mutex<Vec<Push>>,
    status: Mutex<Option<u16>>,
    late: Mutex<u32>,
}

impl FakeCourier {
    /// Ce qui est arrivé depuis la dernière fois.
    pub fn take(&self) -> Vec<Push> {
        std::mem::take(&mut self.sent.lock().unwrap())
    }

    /// Les prochains envois tombent sur une adresse trop neuve : 410.
    pub fn late(&self, sends: u32) {
        *self.late.lock().unwrap() = sends;
    }

    /// Ce que les services répondent désormais. 0 : ils sont en panne.
    pub fn answer(&self, status: u16) {
        *self.status.lock().unwrap() = Some(status);
    }
}

impl Courier for FakeCourier {
    fn send(&self, push: &Push) -> Result<u16, String> {
        self.sent.lock().unwrap().push(push.clone());
        let mut late = self.late.lock().unwrap();
        if *late > 0 {
            *late -= 1;
            return Ok(410);
        }
        match self.status.lock().unwrap().unwrap_or(201) {
            0 => Err("panne".to_owned()),
            status => Ok(status),
        }
    }
}

pub struct ManualClock(AtomicI64);

impl ManualClock {
    pub fn advance(&self, seconds: i64) {
        self.0.fetch_add(seconds, Ordering::Relaxed);
    }
}

impl Clock for ManualClock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Clone)]
pub struct InProcess {
    router: Router,
    forwarded_for: Option<String>,
}

impl InProcess {
    /// La même connexion, qui annonce cet en-tête `X-Forwarded-For`.
    pub fn forwarded_for(&self, value: &str) -> Self {
        Self { forwarded_for: Some(value.to_owned()), ..self.clone() }
    }
}

#[async_trait]
impl Transport for InProcess {
    async fn send(&self, request: Request) -> Result<Response, NetworkError> {
        let method = match request.method {
            Method::Get => http::Method::GET,
            Method::Post => http::Method::POST,
            Method::Delete => http::Method::DELETE,
        };
        let kind = if request.binary { "application/octet-stream" } else { "application/json" };
        let mut builder = http::Request::builder()
            .method(method)
            .uri(request.path)
            .header(header::CONTENT_TYPE, kind);
        if let Some(token) = request.token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        if let Some(value) = &self.forwarded_for {
            builder = builder.header("x-forwarded-for", value);
        }
        let request = builder.body(Body::from(request.body)).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status().as_u16();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap().to_vec();
        Ok(Response { status, body })
    }
}

/// L'app d'un appareil, telle qu'elle s'ouvre avec ce qu'il y a sur son disque.
pub async fn open<T: Transport>(connection: T, disk: &Disk) -> Client<T, Disk> {
    Client::open(connection, disk.clone()).await.unwrap()
}

/// Le disque d'un appareil : il survit à la fermeture de l'app.
#[derive(Clone, Default)]
pub struct Disk {
    records: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    full: Arc<AtomicBool>,
}

impl Disk {
    pub fn with(records: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        let records = Arc::new(Mutex::new(records.into_iter().collect()));
        Self { records, full: Arc::default() }
    }

    pub fn records(&self) -> BTreeMap<String, Vec<u8>> {
        self.records.lock().unwrap().clone()
    }

    pub fn set(&self, key: &str, value: Option<&[u8]>) {
        let mut records = self.records.lock().unwrap();
        match value {
            Some(value) => records.insert(key.to_owned(), value.to_vec()),
            None => records.remove(key),
        };
    }

    pub fn refuse_writes(&self, refuse: bool) {
        self.full.store(refuse, Ordering::Relaxed);
    }

    fn change(&self, records: Vec<Record>, keep_others: bool) -> Result<(), StorageError> {
        if self.full.load(Ordering::Relaxed) {
            return Err(StorageError);
        }
        if !keep_others {
            self.records.lock().unwrap().clear();
        }
        for Record { key, value } in records {
            self.set(&key, value.as_ref().map(|value| value.as_slice()));
        }
        Ok(())
    }
}

#[async_trait]
impl Storage for Disk {
    async fn read(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>, StorageError> {
        Ok(self.records().remove(key).map(Zeroizing::new))
    }

    async fn write(&self, records: Vec<Record>) -> Result<(), StorageError> {
        self.change(records, true)
    }

    async fn replace(&self, records: Vec<Record>) -> Result<(), StorageError> {
        self.change(records, false)
    }
}

/// Tout le journal du serveur, jusqu'aux détails qu'il n'écrit pas d'habitude.
#[derive(Clone, Default)]
pub struct Journal(Arc<Mutex<Vec<u8>>>);

impl Journal {
    pub fn start() -> Self {
        let journal = Self::default();
        let writer = journal.clone();
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || writer.clone())
            .init();
        journal
    }

    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl io::Write for Journal {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Garde tout ce qui passe.
#[derive(Clone)]
pub struct Recording {
    inner: InProcess,
    exchanges: Arc<Mutex<Vec<(Request, Response)>>>,
}

impl Recording {
    pub fn new(inner: InProcess) -> Self {
        Self { inner, exchanges: Arc::default() }
    }

    pub fn exchanges(&self) -> Vec<(Request, Response)> {
        self.exchanges.lock().unwrap().clone()
    }

    pub fn exchange(&self, path: &str) -> (Request, Response) {
        self.exchanges().into_iter().find(|(request, _)| request.path == path).expect(path)
    }
}

#[async_trait]
impl Transport for Recording {
    async fn send(&self, request: Request) -> Result<Response, NetworkError> {
        let response = self.inner.send(request.clone()).await?;
        self.exchanges.lock().unwrap().push((request, response.clone()));
        Ok(response)
    }
}

/// Laisse passer du temps juste avant d'envoyer une demande.
pub struct Waits {
    pub inner: InProcess,
    pub clock: Arc<ManualClock>,
    pub before: &'static str,
    pub seconds: i64,
}

#[async_trait]
impl Transport for Waits {
    async fn send(&self, request: Request) -> Result<Response, NetworkError> {
        if request.path == self.before {
            self.clock.advance(self.seconds);
        }
        self.inner.send(request).await
    }
}

/// Le réseau coupe sur les demandes dont l'adresse contient `path` : `delivered`
/// dit si le serveur les a quand même reçues.
pub struct Cut {
    pub inner: InProcess,
    pub path: &'static str,
    pub delivered: bool,
    pub lost: Arc<Mutex<Option<Request>>>,
}

impl Cut {
    pub fn new(inner: InProcess, path: &'static str, delivered: bool) -> Self {
        Self { inner, path, delivered, lost: Arc::default() }
    }
}

#[async_trait]
impl Transport for Cut {
    async fn send(&self, request: Request) -> Result<Response, NetworkError> {
        if !request.path.contains(self.path) {
            return self.inner.send(request).await;
        }
        if self.delivered {
            self.inner.send(request.clone()).await?;
        }
        *self.lost.lock().unwrap() = Some(request);
        Err(NetworkError)
    }
}

/// Le réseau d'un appareil : on peut le couper, le rétablir, et relire ce qui y
/// est passé.
#[derive(Clone)]
pub struct Link {
    inner: Arc<Mutex<InProcess>>,
    cut: Arc<Mutex<Option<Fault>>>,
    sent: Arc<Mutex<Vec<Request>>>,
}

#[derive(Clone, Copy)]
struct Fault {
    concerns: fn(&Request) -> bool,
    delivered: bool,
}

impl Link {
    pub fn new(inner: InProcess) -> Self {
        Self { inner: Arc::new(Mutex::new(inner)), cut: Arc::default(), sent: Arc::default() }
    }

    /// Le serveur a redémarré.
    pub fn connect(&self, inner: InProcess) {
        *self.inner.lock().unwrap() = inner;
    }

    /// Coupe ces demandes : `delivered` dit si le serveur les reçoit quand même.
    pub fn cut(&self, concerns: fn(&Request) -> bool, delivered: bool) {
        *self.cut.lock().unwrap() = Some(Fault { concerns, delivered });
    }

    pub fn repair(&self) {
        *self.cut.lock().unwrap() = None;
    }

    /// Ce qui a été envoyé depuis la dernière fois.
    pub fn sent(&self) -> Vec<Request> {
        std::mem::take(&mut self.sent.lock().unwrap())
    }
}

#[async_trait]
impl Transport for Link {
    async fn send(&self, request: Request) -> Result<Response, NetworkError> {
        self.sent.lock().unwrap().push(request.clone());
        let fault = self.cut.lock().unwrap().filter(|fault| (fault.concerns)(&request));
        if fault.is_some_and(|fault| !fault.delivered) {
            return Err(NetworkError);
        }
        let inner = self.inner.lock().unwrap().clone();
        let response = inner.send(request).await?;
        if fault.is_some() { Err(NetworkError) } else { Ok(response) }
    }
}

/// Une app trafiquée : modifie les demandes dont l'adresse contient `path`.
pub struct Tampers<F> {
    pub inner: InProcess,
    pub path: &'static str,
    pub edit: F,
}

#[async_trait]
impl<F: Fn(&mut Value) + Send + Sync> Transport for Tampers<F> {
    async fn send(&self, mut request: Request) -> Result<Response, NetworkError> {
        if request.path.contains(self.path) {
            let mut body = serde_json::from_slice(&request.body).unwrap();
            (self.edit)(&mut body);
            request.body = serde_json::to_vec(&body).unwrap();
        }
        self.inner.send(request).await
    }
}

/// Le code d'une réponse d'erreur.
pub fn code(body: &[u8]) -> String {
    let body: Value = serde_json::from_slice(body).unwrap();
    body["code"].as_str().unwrap().to_owned()
}
