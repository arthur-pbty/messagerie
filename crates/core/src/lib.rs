//! Logique commune à toutes les apps : comptes et chiffrement.
#![forbid(unsafe_code)]

mod device;
mod error;
#[cfg_attr(not(test), expect(dead_code, reason = "utilisé par l'inscription"))]
mod password;
mod recovery;
mod sealed;
mod vault;

pub use device::DeviceKeys;
pub use error::Error;
pub use password::{WeakPassword, check as check_password};
pub use recovery::RecoveryCode;
pub use vault::Vault;
