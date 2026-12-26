//! Joindre le serveur.

use std::{
    sync::{Arc, PoisonError, RwLock},
    time::Duration,
};

use async_trait::async_trait;
use http::{
    HeaderValue, StatusCode,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use http_body_util::{BodyExt, Full, Limited};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::{TokioExecutor, TokioTimer},
};
use messagerie_core::{Error, Method, NetworkError, Request, Response, Transport};
use tokio::time::timeout;

use crate::cutter::Cutter;

/// Le serveur répond toujours au bout de 25 secondes : ensuite, il est perdu.
pub const LONGEST_REQUEST: Duration = Duration::from_secs(30);
const LONGEST_CONNECTION: Duration = Duration::from_secs(10);
/// Pour remarquer qu'une connexion est morte sans attendre une demande entière.
const BETWEEN_PINGS: Duration = Duration::from_secs(20);
/// Bien plus que la plus longue réponse : un serveur piraté ne remplit pas la mémoire.
const LARGEST_RESPONSE: usize = 16 * 1024 * 1024;

type Connections = Client<HttpsConnector<HttpConnector>, Full<bytes::Bytes>>;

/// Les connexions, communes à toutes les demandes.
pub struct Pool {
    server: String,
    connections: RwLock<Connections>,
}

impl Pool {
    /// `server` est comme `https://messagerie.example`.
    pub fn new(server: String) -> Self {
        Self { server, connections: RwLock::new(connections()) }
    }

    /// Le réseau a changé : les anciennes connexions ne mènent plus nulle part.
    pub fn renew(&self) {
        *self.connections.write().unwrap_or_else(PoisonError::into_inner) = connections();
    }

    fn connections(&self) -> Connections {
        self.connections.read().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

fn connections() -> Connections {
    let mut tcp = HttpConnector::new();
    tcp.enforce_http(false);
    tcp.set_nodelay(true);
    tcp.set_connect_timeout(Some(LONGEST_CONNECTION));
    let https = HttpsConnectorBuilder::new()
        .with_provider_and_webpki_roots(rustls::crypto::aws_lc_rs::default_provider())
        .expect("aws-lc sait parler TLS 1.3")
        .https_or_http()
        .enable_all_versions()
        .wrap_connector(tcp);
    Client::builder(TokioExecutor::new())
        .timer(TokioTimer::new())
        .pool_timer(TokioTimer::new())
        .http2_keep_alive_interval(BETWEEN_PINGS)
        .http2_keep_alive_timeout(LONGEST_CONNECTION)
        .build(https)
}

#[derive(Clone)]
pub struct Http {
    pub pool: Arc<Pool>,
    /// Absent pour ce qui se fait à côté du noyau, et s'arrête tout seul.
    pub cutter: Option<Arc<Cutter>>,
    /// La plus longue demande.
    pub patience: Duration,
}

#[async_trait]
impl Transport for Http {
    async fn send(&self, request: Request) -> Result<Response, NetworkError> {
        let answer = timeout(self.patience, self.exchange(request));
        let answer = match &self.cutter {
            None => answer.await,
            Some(cutter) => {
                let cut = cutter.request();
                tokio::select! {
                    biased;
                    () = cut.cancelled() => return Err(NetworkError),
                    answer = answer => answer,
                }
            }
        };
        answer.ok().flatten().ok_or(NetworkError)
    }
}

impl Http {
    /// Reçoit ce fichier morceau par morceau : il peut être plus gros que la mémoire permise.
    /// `patience` est celle de chaque morceau.
    pub async fn stream(
        &self,
        path: &str,
        mut each: impl FnMut(&[u8]) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let asked = http::Request::get(format!("{}{path}", self.pool.server))
            .body(Full::default())
            .map_err(|_| Error::Server)?;
        let answer = timeout(self.patience, self.pool.connections().request(asked)).await;
        let answer = answer.map_err(|_| Error::Network)?.map_err(|_| Error::Network)?;
        if answer.status() != StatusCode::OK {
            return Err(Error::Server);
        }
        let mut body = answer.into_body();
        while let Some(part) =
            timeout(self.patience, body.frame()).await.map_err(|_| Error::Network)?
        {
            if let Ok(part) = part.map_err(|_| Error::Network)?.into_data() {
                each(&part)?;
            }
        }
        Ok(())
    }

    async fn exchange(&self, request: Request) -> Option<Response> {
        let Request { method, path, token, body, binary } = request;
        let method = match method {
            Method::Get => http::Method::GET,
            Method::Post => http::Method::POST,
            Method::Delete => http::Method::DELETE,
        };
        let mut request =
            http::Request::builder().method(method).uri(format!("{}{path}", self.pool.server));
        if let Some(token) = token {
            let mut value = HeaderValue::try_from(format!("Bearer {token}")).ok()?;
            value.set_sensitive(true);
            request = request.header(AUTHORIZATION, value);
        }
        if !body.is_empty() {
            let kind = if binary { "application/octet-stream" } else { "application/json" };
            request = request.header(CONTENT_TYPE, kind);
        }
        let request = request.body(Full::from(body)).ok()?;
        let answer = self.pool.connections().request(request).await.ok()?;
        let status = answer.status().as_u16();
        let body = Limited::new(answer.into_body(), LARGEST_RESPONSE).collect().await.ok()?;
        Some(Response { status, body: body.to_bytes().to_vec() })
    }
}
