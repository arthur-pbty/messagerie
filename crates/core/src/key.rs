//! Clé secrète de 32 octets.

use hkdf::Hkdf;
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Écrite comme une suite d'octets, toujours de la même taille. Un tableau de
/// nombres serait plus court quand ils sont petits : la taille du coffre
/// donnerait alors un indice sur les clés qu'il contient.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(transparent)]
pub(crate) struct Key(#[serde(with = "serde_bytes")] [u8; 32]);

impl Key {
    pub(crate) fn random() -> Self {
        let mut key = Self([0; 32]);
        OsRng.fill_bytes(&mut key.0);
        key
    }

    /// Dérive une clé réservée à un usage.
    pub(crate) fn derive(secret: &[u8], context: &str) -> Self {
        let mut key = Self([0; 32]);
        Hkdf::<Sha256>::new(None, secret)
            .expand(context.as_bytes(), &mut key.0)
            .expect("HKDF-SHA256 accepte 32 octets");
        key
    }

    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(…)")
    }
}

/// Les clés de compte se suivent, la dernière étant celle en service.
pub(crate) fn newest(account_keys: &[Key]) -> &[u8] {
    account_keys.last().expect("un compte a toujours une clé").as_bytes()
}
