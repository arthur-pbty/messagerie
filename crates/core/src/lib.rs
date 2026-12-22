//! Logique commune à toutes les apps : comptes et chiffrement.
#![forbid(unsafe_code)]

mod device;
mod error;
mod recovery;
mod sealed;
mod vault;

pub use device::DeviceKeys;
pub use error::Error;
pub use recovery::RecoveryCode;
pub use vault::Vault;
