//! L'accès au relais d'appels. Le relais (coturn) et ce serveur partagent un secret :
//! lui n'a pas à connaître les comptes, et le nom qu'il voit ne dit pas de qui il
//! s'agit.

use base64::{Engine, engine::general_purpose::STANDARD};
use messagerie_proto::{AccountId, api::Relay};
use sha1_smol::Sha1;

use crate::config::RelaySettings;

const DAY: i64 = 24 * 3_600;
const BLOCK: usize = 64;

/// Le même toute la journée : le relais compte par nom la place que chacun prend. Il vaut
/// encore au moins un jour, car le relais coupe un appel dont l'accès expire.
///
/// Sans relais, la liste d'adresses est vide.
pub fn access(settings: Option<&RelaySettings>, account: &AccountId, now: i64) -> Relay {
    let Some(RelaySettings { urls, secret }) = settings else {
        return Relay { urls: vec![], username: String::new(), credential: String::new() };
    };
    let until = (now.div_euclid(DAY) + 2) * DAY;
    let name = hmac_sha1(secret.as_bytes(), format!("{account} {until}").as_bytes());
    let name: String = name[..16].iter().map(|byte| format!("{byte:02x}")).collect();
    let username = format!("{until}:{name}");
    let credential = STANDARD.encode(hmac_sha1(secret.as_bytes(), username.as_bytes()));
    Relay { urls: urls.clone(), username, credential }
}

/// RFC 2104. SHA-1 est imposé par coturn ; dans HMAC, il reste sûr.
fn hmac_sha1(key: &[u8], text: &[u8]) -> [u8; 20] {
    let mut block = [0; BLOCK];
    if key.len() > BLOCK {
        block[..20].copy_from_slice(&digest(&[key]));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let inner = digest(&[&block.map(|byte| byte ^ 0x36), text]);
    digest(&[&block.map(|byte| byte ^ 0x5c), &inner])
}

fn digest(parts: &[&[u8]]) -> [u8; 20] {
    let mut hash = Sha1::new();
    for part in parts {
        hash.update(part);
    }
    hash.digest().bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: [u8; 20]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// RFC 2202, cas 1, 2 et 6.
    #[test]
    fn hmac_matches_the_published_values() {
        let long = [0xaa; 80];
        for (key, text, expected) in [
            (&[0x0b; 20][..], "Hi There", "b617318655057264e28bc0b6fb378c8ef146be00"),
            (b"Jefe", "what do ya want for nothing?", "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"),
            (
                &long,
                "Test Using Larger Than Block-Size Key - Hash Key First",
                "aa4ae5e15272d00e95705637ce8a3b55ed402112",
            ),
        ] {
            assert_eq!(hex(hmac_sha1(key, text.as_bytes())), expected);
        }
    }
}
