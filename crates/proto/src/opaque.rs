//! Réglages d'OPAQUE (RFC 9807), qui doivent être identiques des deux côtés.

use opaque_ke::{
    CipherSuite, Identifiers, Ristretto255, ServerLoginParameters, TripleDh, argon2::Argon2,
};
use sha2::Sha512;

use crate::AccountId;

const SERVER: &[u8] = b"messagerie";
const CONTEXT: &[u8] = b"messagerie/v1/login";

pub struct Suite;

impl CipherSuite for Suite {
    type OprfCs = Ristretto255;
    type KeyExchange = TripleDh<Ristretto255, Sha512>;
    type Ksf = Argon2<'static>;
}

pub fn identifiers(account: &AccountId) -> Identifiers<'_> {
    Identifiers { client: Some(account.as_bytes()), server: Some(SERVER) }
}

pub fn login_parameters(account: &AccountId) -> ServerLoginParameters<'static, '_> {
    ServerLoginParameters { context: Some(CONTEXT), identifiers: identifiers(account) }
}
