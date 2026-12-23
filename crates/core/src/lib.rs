//! Logique commune à toutes les apps : comptes et chiffrement.
#![forbid(unsafe_code)]

mod account;
mod client;
#[cfg_attr(not(test), expect(dead_code, reason = "utilisé par la suite du morceau"))]
mod content;
mod device;
mod error;
#[cfg_attr(not(test), expect(dead_code, reason = "utilisé par la suite du morceau"))]
mod group;
#[cfg_attr(not(test), expect(dead_code, reason = "utilisé par la suite du morceau"))]
mod history;
mod key;
mod name;
mod password;
mod recovery;
mod sealed;
mod state;
mod storage;
mod transport;
mod vault;

pub use account::{login, recover, register};
pub use client::Client;
pub use device::{Device, DeviceKeys, devices, disconnect};
pub use error::Error;
pub use password::{WeakPassword, check as check_password};
pub use recovery::RecoveryCode;
pub use state::DeviceState;
pub use storage::{Record, Storage, StorageError};
pub use transport::{Method, NetworkError, Request, Response, Transport};
pub use vault::Vault;
