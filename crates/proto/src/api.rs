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
