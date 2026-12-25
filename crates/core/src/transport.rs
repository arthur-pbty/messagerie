//! Ce que chaque app fournit pour joindre le serveur.

use async_trait::async_trait;
use messagerie_proto::api::{ErrorCode, Failure};
use serde::{Serialize, de::DeserializeOwned};

use crate::{DeviceState, Error};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
}

/// Le jeton va dans l'en-tête `Authorization: Bearer`.
#[derive(Clone)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub token: Option<String>,
    pub body: Vec<u8>,
    /// Le corps est un morceau de fichier (`application/octet-stream`), et non du
    /// JSON.
    pub binary: bool,
}

#[derive(Clone)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Le serveur est injoignable, ou sa réponse s'est perdue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkError;

/// Une app installée passe d'un fil d'exécution à l'autre. Un navigateur n'en a qu'un.
#[cfg(not(target_arch = "wasm32"))]
pub trait Shared: Send + Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + Sync + ?Sized> Shared for T {}
#[cfg(target_arch = "wasm32")]
pub trait Shared {}
#[cfg(target_arch = "wasm32")]
impl<T: ?Sized> Shared for T {}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait Transport: Shared {
    async fn send(&self, request: Request) -> Result<Response, NetworkError>;
}

/// Pourquoi une demande n'a pas abouti. Les interfaces reçoivent un `Error`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failed {
    Network,
    Refused(ErrorCode),
    /// Un proxy en panne répond n'importe quoi.
    Unreadable,
}

/// Les demandes d'un visiteur, ou d'un appareil connecté.
#[derive(Clone, Copy)]
pub(crate) struct Connection<'a> {
    transport: &'a dyn Transport,
    token: Option<&'a str>,
}

pub(crate) fn visitor(transport: &dyn Transport) -> Connection<'_> {
    Connection { transport, token: None }
}

pub(crate) fn session<'a>(transport: &'a dyn Transport, state: &'a DeviceState) -> Connection<'a> {
    with_token(transport, &state.token)
}

pub(crate) fn with_token<'a>(transport: &'a dyn Transport, token: &'a str) -> Connection<'a> {
    Connection { transport, token: Some(token) }
}

impl Connection<'_> {
    pub(crate) async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Failed> {
        read(self.send(Method::Get, path, Vec::new(), false).await?)
    }

    /// Des octets tels quels, comme `post_bytes`.
    pub(crate) async fn get_bytes(&self, path: &str) -> Result<Vec<u8>, Failed> {
        self.send(Method::Get, path, Vec::new(), true).await
    }

    pub(crate) async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T, Failed> {
        let body = serde_json::to_vec(body).expect("nos messages s'écrivent toujours en JSON");
        read(self.send(Method::Post, path, body, false).await?)
    }

    pub(crate) async fn post_bytes(&self, path: &str, bytes: Vec<u8>) -> Result<(), Failed> {
        self.send(Method::Post, path, bytes, true).await.map(drop)
    }

    /// Déjà effacé, depuis un autre appareil par exemple : c'est bien ce qui
    /// était demandé.
    pub(crate) async fn delete(&self, path: &str) -> Result<(), Failed> {
        match self.send(Method::Delete, path, Vec::new(), false).await {
            Err(Failed::Refused(ErrorCode::NotFound)) => Ok(()),
            deleted => deleted.map(drop),
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Vec<u8>,
        binary: bool,
    ) -> Result<Vec<u8>, Failed> {
        let token = self.token.map(str::to_owned);
        let request = Request { method, path: path.to_owned(), token, body, binary };
        let Response { status, body } = self.transport.send(request).await?;
        if !(200..300).contains(&status) {
            let failure = serde_json::from_slice(&body);
            return Err(
                failure.map_or(Failed::Unreadable, |Failure { code }| Failed::Refused(code))
            );
        }
        Ok(body)
    }
}

fn read<T: DeserializeOwned>(body: Vec<u8>) -> Result<T, Failed> {
    let body = if body.is_empty() { b"null" } else { body.as_slice() };
    serde_json::from_slice(body).map_err(|_| Failed::Unreadable)
}

/// Sur une discussion : elle a été quittée depuis un autre appareil.
pub(crate) fn left(failed: Failed) -> Error {
    match failed {
        Failed::Refused(ErrorCode::NotFound) => Error::NotFriends,
        failed => failed.into(),
    }
}

impl From<NetworkError> for Failed {
    fn from(NetworkError: NetworkError) -> Self {
        Self::Network
    }
}

impl From<Failed> for Error {
    fn from(failed: Failed) -> Self {
        match failed {
            Failed::Network => Self::Network,
            Failed::Refused(ErrorCode::InvalidCredentials) => Self::InvalidCredentials,
            Failed::Refused(ErrorCode::SessionRevoked) => Self::SessionRevoked,
            Failed::Refused(ErrorCode::NotFriends) => Self::NotFriends,
            Failed::Refused(ErrorCode::Expired) => Self::Expired,
            Failed::Refused(ErrorCode::MessageGone) => Self::MessageGone,
            Failed::Refused(ErrorCode::FileGone) => Self::FileGone,
            Failed::Refused(ErrorCode::StorageFull) => Self::StorageFull,
            Failed::Refused(ErrorCode::RateLimited) => Self::RateLimited,
            Failed::Refused(
                ErrorCode::InvalidRequest
                | ErrorCode::NotFound
                | ErrorCode::Outdated
                | ErrorCode::Internal,
            )
            | Failed::Unreadable => Self::Server,
        }
    }
}
