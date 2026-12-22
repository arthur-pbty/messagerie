//! Types partagés entre les apps et le serveur.
#![forbid(unsafe_code)]

mod bytes;
pub mod code;
mod ids;

pub use bytes::{Bytes, Fixed};
pub use ids::{AccountId, DeviceId, InvalidId};
