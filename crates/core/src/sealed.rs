//! Blocs chiffrés, liés à un usage et à un compte.
//!
//! Format : nonce aléatoire de 24 octets, puis XChaCha20-Poly1305. Un bloc
//! déplacé vers un autre compte, ou utilisé à la place d'un autre, ne s'ouvre pas.

use chacha20poly1305::{
    AeadCore, KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, OsRng, Payload},
};
use hkdf::Hkdf;
use messagerie_proto::AccountId;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::Error;

const NONCE_LENGTH: usize = 24;

/// Dérive une clé réservée à un usage.
pub(crate) fn derive(secret: &[u8], context: &str) -> Zeroizing<[u8; 32]> {
    let mut key = Zeroizing::new([0; 32]);
    Hkdf::<Sha256>::new(None, secret)
        .expand(context.as_bytes(), key.as_mut())
        .expect("HKDF-SHA256 accepte 32 octets");
    key
}

pub(crate) fn seal(key: &[u8], context: &str, account: &AccountId, plain: &[u8]) -> Vec<u8> {
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let payload = Payload { msg: plain, aad: &associated_data(context, account) };
    let ciphertext =
        cipher(key, context).encrypt(&nonce, payload).expect("un bloc tient toujours en mémoire");
    [nonce.as_slice(), &ciphertext].concat()
}

pub(crate) fn open(
    key: &[u8],
    context: &str,
    account: &AccountId,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, Error> {
    let (nonce, ciphertext) = sealed.split_at_checked(NONCE_LENGTH).ok_or(Error::Server)?;
    let payload = Payload { msg: ciphertext, aad: &associated_data(context, account) };
    cipher(key, context)
        .decrypt(XNonce::from_slice(nonce), payload)
        .map(Zeroizing::new)
        .map_err(|_| Error::Server)
}

fn cipher(key: &[u8], context: &str) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(derive(key, context).as_ref().into())
}

fn associated_data(context: &str, account: &AccountId) -> Vec<u8> {
    [context.as_bytes(), &[0], account.as_bytes()].concat()
}
