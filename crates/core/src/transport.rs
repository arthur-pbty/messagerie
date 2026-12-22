//! Ce que chaque app fournit pour joindre le serveur.

use async_trait::async_trait;
use messagerie_proto::api::{ErrorCode, Failure};
use serde::{Serialize, de::DeserializeOwned};

use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
}

/// Le corps est en JSON. Le jeton va dans l'en-tête `Authorization: Bearer`.
#[derive(Clone)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub token: Option<String>,
    pub body: Vec<u8>,
}

#[derive(Clone)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Le serveur est injoignable, ou sa réponse s'est perdue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkError;

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait Transport {
    async fn send(&self, request: Request) -> Result<Response, NetworkError>;
}

pub(crate) async fn post<T: DeserializeOwned>(
    transport: &dyn Transport,
    path: &str,
    body: &impl Serialize,
) -> Result<T, Error> {
    let body = serde_json::to_vec(body).expect("nos messages s'écrivent toujours en JSON");
    let request = Request { method: Method::Post, path: path.to_owned(), token: None, body };
    read(&send(transport, request).await?)
}

/// Envoie une demande et rend le corps de la réponse, si le serveur l'accepte.
pub(crate) async fn send(transport: &dyn Transport, request: Request) -> Result<Vec<u8>, Error> {
    let response = transport.send(request).await?;
    if (200..300).contains(&response.status) {
        Ok(response.body)
    } else {
        Err(refusal(&response.body))
    }
}

pub(crate) fn read<T: DeserializeOwned>(body: &[u8]) -> Result<T, Error> {
    serde_json::from_slice(body).map_err(|_| Error::Server)
}

/// Un proxy en panne répond n'importe quoi : c'est alors `Error::Server`.
fn refusal(body: &[u8]) -> Error {
    match serde_json::from_slice(body) {
        Ok(Failure { code: ErrorCode::InvalidCredentials }) => Error::InvalidCredentials,
        Ok(Failure { code: ErrorCode::SessionRevoked }) => Error::SessionRevoked,
        Ok(Failure { code: ErrorCode::Expired }) => Error::Expired,
        Ok(Failure { code: ErrorCode::RateLimited }) => Error::RateLimited,
        Ok(Failure {
            code: ErrorCode::InvalidRequest | ErrorCode::NotFound | ErrorCode::Internal,
        })
        | Err(_) => Error::Server,
    }
}

impl From<NetworkError> for Error {
    fn from(NetworkError: NetworkError) -> Self {
        Self::Network
    }
}
