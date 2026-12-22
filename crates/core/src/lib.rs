//! Logique commune à toutes les apps : comptes et chiffrement.
#![forbid(unsafe_code)]

mod account;
mod device;
mod error;
mod key;
mod name;
#[cfg_attr(not(test), expect(dead_code, reason = "la connexion arrive ensuite"))]
mod password;
mod recovery;
mod sealed;
mod state;
mod transport;
mod vault;

pub use account::register;
pub use device::DeviceKeys;
pub use error::Error;
pub use password::{WeakPassword, check as check_password};
pub use recovery::RecoveryCode;
pub use state::DeviceState;
pub use transport::{Method, NetworkError, Request, Response, Transport};
pub use vault::Vault;
