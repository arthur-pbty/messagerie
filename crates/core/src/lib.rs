//! Logique commune à toutes les apps : comptes et chiffrement.
#![forbid(unsafe_code)]

mod account;
mod client;
mod contact;
#[cfg_attr(not(test), expect(dead_code, reason = "utilisé par la suite du morceau"))]
mod content;
mod conversation;
mod device;
mod error;
#[cfg_attr(not(test), expect(dead_code, reason = "utilisé par la suite du morceau"))]
mod group;
#[cfg_attr(not(test), expect(dead_code, reason = "utilisé par la suite du morceau"))]
mod history;
mod invitation;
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
pub use conversation::Conversation;
pub use device::{Device, DeviceKeys, devices, disconnect};
pub use error::Error;
pub use invitation::{Invitation, Invited, qr};
pub use messagerie_proto::api::Status;
pub use password::{WeakPassword, check as check_password};
pub use recovery::RecoveryCode;
pub use state::DeviceState;
pub use storage::{Record, Storage, StorageError};
pub use transport::{Method, NetworkError, Request, Response, Transport};
pub use vault::Vault;
