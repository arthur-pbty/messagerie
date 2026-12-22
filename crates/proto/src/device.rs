//! Certificat d'appareil : la preuve qu'un appareil appartient à un compte.

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::{AccountId, DeviceId, Fixed};

const CONTEXT: &[u8] = b"messagerie/v1/device-certificate";

/// Signé par la clé d'identité du compte. Le serveur ne possède pas cette clé :
/// il ne peut pas glisser un appareil à lui dans un compte.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceCertificate {
    pub account_id: AccountId,
    pub device_id: DeviceId,
    pub device_key: Fixed<32>,
    pub signature: Fixed<64>,
}

impl DeviceCertificate {
    /// Les octets à signer. Chaque partie a une longueur fixe : deux certificats
    /// différents ne peuvent pas donner le même message.
    pub fn message(account: &AccountId, device: &DeviceId, device_key: &[u8; 32]) -> Vec<u8> {
        [CONTEXT, &[0], account.as_bytes(), device.as_bytes(), device_key].concat()
    }

    pub fn verify(&self, identity_key: &[u8; 32]) -> bool {
        let message = Self::message(&self.account_id, &self.device_id, &self.device_key.0);
        VerifyingKey::from_bytes(identity_key).is_ok_and(|key| {
            key.verify_strict(&message, &Signature::from_bytes(&self.signature.0)).is_ok()
        })
    }
}
