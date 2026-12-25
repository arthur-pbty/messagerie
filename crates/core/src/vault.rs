//! Coffre du compte : les clés qui ne doivent jamais être perdues ni lues.

use std::fmt;

use ed25519_dalek::{Signer, SigningKey};
use messagerie_proto::{AccountId, Bytes, DeviceCertificate, DeviceId, Fixed, SealedVault};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::{
    DeviceKeys, Error, RecoveryCode,
    key::{Key, newest},
    sealed::{encode, open, seal},
};

const VAULT: &str = "messagerie/v1/vault";
const BY_PASSWORD: &str = "messagerie/v1/vault/password";
const BY_RECOVERY: &str = "messagerie/v1/vault/recovery";

/// Contenu du coffre.
///
/// La clé d'identité ne quitte le coffre que le temps d'ajouter un appareil :
/// un appareil volé ne peut donc pas en ajouter d'autres. Les clés de compte,
/// elles, restent sur chaque appareil.
#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Vault {
    identity_seed: Key,
    account_keys: Vec<Key>,
}

impl Vault {
    pub fn generate() -> Self {
        Self { identity_seed: Key::random(), account_keys: vec![Key::random()] }
    }

    /// Partie publique de la clé d'identité.
    pub fn identity_key(&self) -> [u8; 32] {
        self.identity().verifying_key().to_bytes()
    }

    pub(crate) fn account_keys(&self) -> &[Key] {
        &self.account_keys
    }

    /// La clé de compte à utiliser pour chiffrer.
    pub(crate) fn account_key(&self) -> &[u8] {
        newest(&self.account_keys)
    }

    /// Ferme le coffre avec une clé neuve, elle-même chiffrée deux fois : par le
    /// mot de passe et par le code de secours.
    pub fn seal(&self, account: &AccountId, export_key: &[u8], code: &RecoveryCode) -> SealedVault {
        let key = Key::random();
        SealedVault {
            vault: Bytes(seal(key.as_bytes(), VAULT, account, &encode(self))),
            key_by_password: Bytes(seal(export_key, BY_PASSWORD, account, key.as_bytes())),
            key_by_recovery: Bytes(seal(code.as_bytes(), BY_RECOVERY, account, key.as_bytes())),
        }
    }

    pub fn open_with_password(
        account: &AccountId,
        vault: &[u8],
        key_by_password: &[u8],
        export_key: &[u8],
    ) -> Result<Self, Error> {
        let key = open(export_key, BY_PASSWORD, account, key_by_password)?;
        Self::open(account, vault, &key)
    }

    pub fn open_with_recovery(
        account: &AccountId,
        vault: &[u8],
        key_by_recovery: &[u8],
        code: &RecoveryCode,
    ) -> Result<Self, Error> {
        let key = open(code.as_bytes(), BY_RECOVERY, account, key_by_recovery)?;
        Self::open(account, vault, &key)
    }

    /// Atteste qu'un appareil appartient à ce compte.
    pub fn certify(&self, account: &AccountId, device: &DeviceKeys) -> DeviceCertificate {
        self.certify_key(account, device.id, device.public_key())
    }

    /// Comme `certify`, pour un appareil dont on n'a que la clé publique.
    pub(crate) fn certify_key(
        &self,
        account: &AccountId,
        device_id: DeviceId,
        device_key: [u8; 32],
    ) -> DeviceCertificate {
        let message = DeviceCertificate::message(account, &device_id, &device_key);
        DeviceCertificate {
            account_id: *account,
            device_id,
            device_key: Fixed(device_key),
            signature: Fixed(self.identity().sign(&message).to_bytes()),
        }
    }

    fn open(account: &AccountId, vault: &[u8], key: &[u8]) -> Result<Self, Error> {
        let content = open(key, VAULT, account, vault)?;
        ciborium::from_reader(content.as_slice()).map_err(|_| Error::Server)
    }

    fn identity(&self) -> SigningKey {
        SigningKey::from_bytes(self.identity_seed.as_bytes())
    }
}

impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Vault(…)")
    }
}

#[cfg(test)]
mod tests {
    use messagerie_proto::SealedVault;

    use super::*;
    use crate::DeviceKeys;

    const EXPORT_KEY: &[u8] = b"cle tiree du mot de passe";

    fn account() -> AccountId {
        "K7Q4-9MTX".parse().unwrap()
    }

    fn open(sealed: &SealedVault, export_key: &[u8]) -> Result<Vault, Error> {
        let SealedVault { vault, key_by_password, .. } = sealed;
        Vault::open_with_password(&account(), &vault.0, &key_by_password.0, export_key)
    }

    fn recover(sealed: &SealedVault, code: &RecoveryCode) -> Result<Vault, Error> {
        let SealedVault { vault, key_by_recovery, .. } = sealed;
        Vault::open_with_recovery(&account(), &vault.0, &key_by_recovery.0, code)
    }

    #[test]
    fn vault_opens_with_password_or_code() {
        let (vault, code) = (Vault::generate(), RecoveryCode::generate());
        let sealed = vault.seal(&account(), EXPORT_KEY, &code);

        assert_eq!(vault.account_keys().len(), 1);
        for opened in [open(&sealed, EXPORT_KEY).unwrap(), recover(&sealed, &code).unwrap()] {
            assert_eq!(opened.identity_key(), vault.identity_key());
            assert_eq!(opened.account_keys(), vault.account_keys());
        }
    }

    #[test]
    fn vault_refuses_everything_else() {
        let (vault, code) = (Vault::generate(), RecoveryCode::generate());
        let sealed = vault.seal(&account(), EXPORT_KEY, &code);

        assert!(open(&sealed, b"une autre cle").is_err());
        assert!(recover(&sealed, &RecoveryCode::generate()).is_err());

        let stranger = "2345-6789".parse().unwrap();
        let SealedVault { vault, key_by_password, key_by_recovery } = &sealed;
        assert!(
            Vault::open_with_password(&stranger, &vault.0, &key_by_password.0, EXPORT_KEY).is_err()
        );
        assert!(Vault::open_with_recovery(&stranger, &vault.0, &key_by_recovery.0, &code).is_err());
    }

    #[test]
    fn a_single_changed_or_missing_byte_is_noticed() {
        let code = RecoveryCode::generate();
        let sealed = Vault::generate().seal(&account(), EXPORT_KEY, &code);

        for position in 0..sealed.vault.0.len() {
            let mut damaged = sealed.clone();
            damaged.vault.0[position] ^= 1;
            assert!(open(&damaged, EXPORT_KEY).is_err(), "coffre, octet {position}");
        }
        for position in 0..sealed.key_by_password.0.len() {
            let mut damaged = sealed.clone();
            damaged.key_by_password.0[position] ^= 1;
            assert!(open(&damaged, EXPORT_KEY).is_err(), "clé du mot de passe, octet {position}");
        }
        for position in 0..sealed.key_by_recovery.0.len() {
            let mut damaged = sealed.clone();
            damaged.key_by_recovery.0[position] ^= 1;
            assert!(recover(&damaged, &code).is_err(), "clé du code, octet {position}");
        }
        for length in 0..sealed.vault.0.len() {
            let mut damaged = sealed.clone();
            damaged.vault.0.truncate(length);
            assert!(open(&damaged, EXPORT_KEY).is_err(), "coffre coupé à {length}");
        }
    }

    #[test]
    fn each_seal_uses_a_new_vault_key() {
        let (vault, code) = (Vault::generate(), RecoveryCode::generate());
        let before = vault.seal(&account(), EXPORT_KEY, &code);
        let after = vault.seal(&account(), EXPORT_KEY, &code);

        let mixed = SealedVault { vault: after.vault, ..before };
        assert!(open(&mixed, EXPORT_KEY).is_err());
        assert!(recover(&mixed, &code).is_err());
    }

    #[test]
    fn sealed_size_says_nothing_about_the_keys() {
        let code = RecoveryCode::generate();
        let sizes: std::collections::HashSet<_> = (0..50)
            .map(|_| Vault::generate().seal(&account(), EXPORT_KEY, &code).vault.0.len())
            .collect();
        assert_eq!(sizes.len(), 1, "{sizes:?}");
    }

    #[test]
    fn secrets_are_not_printable() {
        assert_eq!(format!("{:?}", RecoveryCode::generate()), "RecoveryCode(…)");
        assert_eq!(format!("{:?}", Vault::generate()), "Vault(…)");
        assert_eq!(format!("{:?}", DeviceKeys::generate()), "DeviceKeys(…)");
    }
}
