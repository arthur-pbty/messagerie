//! Messages échangés entre les apps et le serveur, en JSON.

mod account;
mod arrivals;
mod calls;
mod conversations;
mod files;
mod friends;
mod push;
mod scheduled;

use serde::{Deserialize, Serialize};

pub use account::*;
pub use arrivals::*;
pub use calls::*;
pub use conversations::*;
pub use files::*;
pub use friends::*;
pub use push::*;
pub use scheduled::*;

/// Corps de toute réponse d'erreur.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Failure {
    pub code: ErrorCode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidRequest,
    InvalidCredentials,
    SessionRevoked,
    NotFound,
    /// On peut encore lire cette discussion, mais plus y écrire.
    NotFriends,
    /// L'appareil n'a pas encore tout lu : à refaire après.
    Outdated,
    Expired,
    /// Ce message n'est plus là : rien ne peut plus s'y appliquer.
    MessageGone,
    /// Effacé, jamais complété, ou à quelqu'un d'autre : on ne dit pas lequel.
    FileGone,
    /// Les fichiers de ce compte prennent déjà toute la place permise.
    StorageFull,
    RateLimited,
    Internal,
}
