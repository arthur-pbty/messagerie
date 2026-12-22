//! Messages échangés entre les apps et le serveur, en JSON.

use serde::{Deserialize, Serialize};

use crate::{AccountId, Bytes, DeviceCertificate, Fixed, SealedVault};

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
    Expired,
    RateLimited,
    Internal,
}

#[derive(Serialize, Deserialize)]
pub struct RegisterStart {
    pub opaque: Bytes,
}

#[derive(Serialize, Deserialize)]
pub struct RegisterStarted {
    pub account_id: AccountId,
    pub opaque: Bytes,
}

#[derive(Serialize, Deserialize)]
pub struct RegisterFinish {
    pub account_id: AccountId,
    pub opaque: Bytes,
    pub identity_key: Fixed<32>,
    pub vault: SealedVault,
    pub recovery_proof: Fixed<32>,
    pub profile: Bytes,
    pub device: NewDevice,
}

#[derive(Serialize, Deserialize)]
pub struct LoginStart {
    pub account_id: AccountId,
    pub opaque: Bytes,
}

/// Même réponse pour un compte inconnu, pour ne pas révéler quels ID existent.
#[derive(Serialize, Deserialize)]
pub struct LoginStarted {
    pub login_id: Fixed<16>,
    pub opaque: Bytes,
}

#[derive(Serialize, Deserialize)]
pub struct LoginFinish {
    pub login_id: Fixed<16>,
    pub opaque: Bytes,
}

/// Le mot de passe est bon : `ticket` permet d'ajouter un appareil.
#[derive(Serialize, Deserialize)]
pub struct LoginFinished {
    pub ticket: Fixed<32>,
    pub vault: Bytes,
    pub key_by_password: Bytes,
    pub profile: Bytes,
}

#[derive(Serialize, Deserialize)]
pub struct AddDevice {
    pub ticket: Fixed<32>,
    pub device: NewDevice,
}

/// Le nouveau mot de passe est préparé dès cette demande, avec `opaque`.
#[derive(Serialize, Deserialize)]
pub struct RecoverStart {
    pub account_id: AccountId,
    pub recovery_proof: Fixed<32>,
    pub opaque: Bytes,
}

#[derive(Serialize, Deserialize)]
pub struct RecoverStarted {
    pub ticket: Fixed<32>,
    pub opaque: Bytes,
    pub vault: Bytes,
    pub key_by_recovery: Bytes,
    pub profile: Bytes,
}

#[derive(Serialize, Deserialize)]
pub struct RecoverFinish {
    pub ticket: Fixed<32>,
    pub opaque: Bytes,
    pub vault: SealedVault,
    pub device: NewDevice,
}

/// Appareil à ajouter au compte. Son nom est chiffré par la clé de compte.
#[derive(Serialize, Deserialize)]
pub struct NewDevice {
    pub certificate: DeviceCertificate,
    pub name: Bytes,
}

/// L'appareil est ajouté : ce jeton l'identifie dans toutes ses demandes.
#[derive(Serialize, Deserialize)]
pub struct DeviceAdded {
    pub token: String,
}

/// Appareil connecté au compte, tel que le serveur le connaît.
#[derive(Serialize, Deserialize)]
pub struct ConnectedDevice {
    pub certificate: DeviceCertificate,
    pub name: Bytes,
    /// Secondes depuis 1970.
    pub last_seen_at: i64,
}
