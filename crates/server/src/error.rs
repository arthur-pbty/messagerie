//! Erreurs, telles que les apps les reçoivent.

use axum::{
    Json,
    extract::rejection::{BytesRejection, JsonRejection, QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use messagerie_proto::api::{ErrorCode, Failure};
use opaque_ke::errors::ProtocolError;

/// Le serveur ne peut pas démarrer.
pub type StartError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug)]
pub struct ApiError(ErrorCode);

impl From<ErrorCode> for ApiError {
    fn from(code: ErrorCode) -> Self {
        Self(code)
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        tracing::error!(%error, "erreur de la base");
        Self(ErrorCode::Internal)
    }
}

impl From<JsonRejection> for ApiError {
    fn from(_: JsonRejection) -> Self {
        Self(ErrorCode::InvalidRequest)
    }
}

impl From<QueryRejection> for ApiError {
    fn from(_: QueryRejection) -> Self {
        Self(ErrorCode::InvalidRequest)
    }
}

impl From<BytesRejection> for ApiError {
    fn from(_: BytesRejection) -> Self {
        Self(ErrorCode::InvalidRequest)
    }
}

/// Une app honnête n'envoie jamais de message OPAQUE mal formé.
impl From<ProtocolError> for ApiError {
    fn from(_: ProtocolError) -> Self {
        Self(ErrorCode::InvalidRequest)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self.0 {
            ErrorCode::InvalidRequest => StatusCode::BAD_REQUEST,
            ErrorCode::InvalidCredentials | ErrorCode::SessionRevoked => StatusCode::UNAUTHORIZED,
            ErrorCode::NotFriends => StatusCode::FORBIDDEN,
            ErrorCode::NotFound => StatusCode::NOT_FOUND,
            ErrorCode::Outdated => StatusCode::CONFLICT,
            ErrorCode::Expired | ErrorCode::MessageGone | ErrorCode::FileGone => StatusCode::GONE,
            ErrorCode::StorageFull => StatusCode::INSUFFICIENT_STORAGE,
            ErrorCode::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            ErrorCode::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(Failure { code: self.0 })).into_response()
    }
}
