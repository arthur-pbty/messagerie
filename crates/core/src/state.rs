//! Ce qu'un appareil connecté garde chez lui.

use std::fmt;

use messagerie_proto::{AccountId, DeviceCertificate, DeviceId};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::{
    DeviceKeys, RecoveryCode,
    key::{Key, newest},
    sealed::encode,
};

/// Contient des clés : l'app doit l'enregistrer chiffré.
#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct DeviceState {
    #[zeroize(skip)]
    pub account_id: AccountId,
    pub name: String,
    pub identity_key: [u8; 32],
    /// Présent tant que la personne n'a pas confirmé l'avoir noté.
    pub unconfirmed_code: Option<RecoveryCode>,
    /// Un changement de code a été coupé : l'ancien ne marche peut-être plus, et
    /// le nouveau n'a pas été montré. En refaire un règle la question.
    #[serde(default)]
    pub recovery_in_doubt: bool,
    pub(crate) device: DeviceKeys,
    /// Prouve à nos amis que cet appareil est bien à nous.
    #[zeroize(skip)]
    pub(crate) certificate: DeviceCertificate,
    pub(crate) account_keys: Vec<Key>,
    pub(crate) token: String,
}

impl DeviceState {
    /// Le numéro de cet appareil, que les signaux d'appel portent.
    pub fn device_id(&self) -> DeviceId {
        self.device.id
    }

    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        encode(self)
    }

    /// La clé de compte à utiliser pour chiffrer.
    pub(crate) fn account_key(&self) -> &[u8] {
        newest(&self.account_keys)
    }

    /// `None` si ces octets ne viennent pas de `to_bytes`.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        ciborium::from_reader(bytes).ok()
    }
}

impl fmt::Debug for DeviceState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceState(…)")
    }
}
