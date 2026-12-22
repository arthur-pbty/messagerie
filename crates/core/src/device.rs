//! Clés propres à un appareil.

use std::fmt;

use ed25519_dalek::SigningKey;
use messagerie_proto::DeviceId;
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// L'identité d'un appareil. La partie privée n'en sort jamais.
#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct DeviceKeys {
    #[zeroize(skip)]
    pub id: DeviceId,
    seed: [u8; 32],
}

impl DeviceKeys {
    pub fn generate() -> Self {
        let mut seed = [0; 32];
        OsRng.fill_bytes(&mut seed);
        Self { id: DeviceId::random(), seed }
    }

    pub fn public_key(&self) -> [u8; 32] {
        SigningKey::from_bytes(&self.seed).verifying_key().to_bytes()
    }
}

impl fmt::Debug for DeviceKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceKeys(…)")
    }
}

#[cfg(test)]
mod tests {
    use messagerie_proto::{DeviceId, Fixed};

    use super::*;
    use crate::Vault;

    #[test]
    fn certificate_only_vouches_for_its_own_device() {
        let (vault, account, device) =
            (Vault::generate(), "K7Q4-9MTX".parse().unwrap(), DeviceKeys::generate());
        let identity = vault.identity_key();
        let certificate = vault.certify(&account, &device);
        assert_eq!(certificate.device_id, device.id);
        assert_eq!(certificate.device_key.0, device.public_key());
        assert!(certificate.verify(&identity));

        let mut other_account = certificate.clone();
        other_account.account_id = "2345-6789".parse().unwrap();
        let mut other_device = certificate.clone();
        other_device.device_id = DeviceId::random();
        let mut other_key = certificate.clone();
        other_key.device_key = Fixed(DeviceKeys::generate().public_key());
        for forged in [other_account, other_device, other_key] {
            assert!(!forged.verify(&identity), "{forged:?}");
        }
        assert!(!certificate.verify(&Vault::generate().identity_key()));
    }
}
