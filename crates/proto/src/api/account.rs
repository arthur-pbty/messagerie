//! Comptes et appareils.

use serde::{Deserialize, Serialize};

use crate::{AccountId, Bytes, DeviceCertificate, Fixed, SealedVault};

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

/// `ticket` vient de la même vérification du mot de passe que pour se connecter.
#[derive(Serialize, Deserialize)]
pub struct DeleteAccount {
    pub ticket: Fixed<32>,
}

/// Le coffre est scellé par le même mot de passe et par le nouveau code.
#[derive(Serialize, Deserialize)]
pub struct RenewRecovery {
    pub ticket: Fixed<32>,
    pub vault: SealedVault,
    pub recovery_proof: Fixed<32>,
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

/// Le plus longtemps qu'un message éphémère, ou gardé un temps seulement, peut durer.
pub const LONGEST_LIFE: u32 = 366 * 24 * 3_600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Montrer à ses amis quand on lit et quand on écrit, et voir de même.
    pub presence: bool,
    /// Le temps que le serveur garde nos messages, en secondes. Sans lui, toujours.
    pub keep: Option<u32>,
}

/// Ce qui n'y est pas ne change pas.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct ChangeSettings {
    pub presence: Option<bool>,
    /// 0 : toujours.
    pub keep: Option<u32>,
}

/// Appareil connecté au compte, tel que le serveur le connaît.
#[derive(Serialize, Deserialize)]
pub struct ConnectedDevice {
    pub certificate: DeviceCertificate,
    pub name: Bytes,
    /// Secondes depuis 1970.
    pub last_seen_at: i64,
}
