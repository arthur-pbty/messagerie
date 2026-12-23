//! Blocs chiffrés, liés à un usage et à un compte.
//!
//! Format : nonce aléatoire de 24 octets, puis XChaCha20-Poly1305. Un bloc
//! déplacé vers un autre compte, ou utilisé à la place d'un autre, ne s'ouvre pas.

use chacha20poly1305::{
    AeadCore, KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, OsRng, Payload},
};
use messagerie_proto::AccountId;
use serde::{Serialize, de::DeserializeOwned};
use zeroize::Zeroizing;

use crate::{Error, key::Key};

const NONCE_LENGTH: usize = 24;
/// 40 caractères de 4 octets : un nom, même le plus long, occupe cette taille.
const TEXT_LENGTH: usize = 160;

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

/// Chiffre un texte court, complété pour que sa longueur ne se devine pas.
pub(crate) fn seal_text(key: &[u8], context: &str, account: &AccountId, text: &str) -> Vec<u8> {
    let mut padded = Zeroizing::new(text.as_bytes().to_vec());
    padded.resize(text.len().max(TEXT_LENGTH), 0);
    seal(key, context, account, &padded)
}

pub(crate) fn open_text(
    key: &[u8],
    context: &str,
    account: &AccountId,
    sealed: &[u8],
) -> Result<String, Error> {
    let padded = open(key, context, account, sealed)?;
    let text = std::str::from_utf8(&padded).map_err(|_| Error::Server)?;
    Ok(text.trim_end_matches('\0').to_owned())
}

/// Chiffre une valeur, complétée à `length` octets pour que sa taille ne dise rien.
pub(crate) fn seal_value(
    key: &[u8],
    context: &str,
    account: &AccountId,
    value: &impl Serialize,
    length: usize,
) -> Vec<u8> {
    let mut padded = encode(value);
    let length = length.max(padded.len());
    padded.resize(length, 0);
    seal(key, context, account, &padded)
}

pub(crate) fn open_value<T: DeserializeOwned>(
    key: &[u8],
    context: &str,
    account: &AccountId,
    sealed: &[u8],
) -> Result<T, Error> {
    let padded = open(key, context, account, sealed)?;
    ciborium::from_reader(padded.as_slice()).map_err(|_| Error::Server)
}

/// Écrit des secrets en CBOR, dans une mémoire effacée après usage.
pub(crate) fn encode(secrets: &impl Serialize) -> Zeroizing<Vec<u8>> {
    let mut bytes = Zeroizing::new(Vec::with_capacity(1024));
    ciborium::into_writer(secrets, &mut *bytes).expect("écrire en mémoire ne peut pas échouer");
    bytes
}

fn cipher(key: &[u8], context: &str) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(Key::derive(key, context).as_bytes().into())
}

fn associated_data(context: &str, account: &AccountId) -> Vec<u8> {
    [context.as_bytes(), &[0], account.as_bytes()].concat()
}
