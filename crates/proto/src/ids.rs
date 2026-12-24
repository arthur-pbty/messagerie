//! Identifiants : comptes, appareils, discussions, messages, fichiers et liens
//! d'ami.

use std::{fmt, str::FromStr};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::code;

/// ID public d'un compte, par exemple `K7Q4-9MTX`.
///
/// Il contient toujours au moins deux chiffres : un prénom tapé à sa place ne
/// peut donc pas passer pour un ID.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AccountId([u8; 8]);

impl AccountId {
    pub fn random() -> Self {
        loop {
            if let Some(id) = Self::from_code(code::random()) {
                return id;
            }
        }
    }

    pub fn as_bytes(&self) -> &[u8; 8] {
        &self.0
    }

    fn from_code(code: [u8; 8]) -> Option<Self> {
        let digits = code.iter().filter(|byte| byte.is_ascii_digit()).count();
        (digits >= 2).then_some(Self(code))
    }
}

impl FromStr for AccountId {
    type Err = InvalidId;

    fn from_str(text: &str) -> Result<Self, InvalidId> {
        code::parse(text).and_then(Self::from_code).ok_or(InvalidId)
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&code::grouped(&self.0))
    }
}

macro_rules! sixteen_bytes {
    ($($(#[$doc:meta])* $id:ident),+ $(,)?) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $id([u8; 16]);

        impl $id {
            pub fn from_bytes(bytes: [u8; 16]) -> Self {
                Self(bytes)
            }

            pub fn as_bytes(&self) -> &[u8; 16] {
                &self.0
            }
        }

        impl FromStr for $id {
            type Err = InvalidId;

            fn from_str(text: &str) -> Result<Self, InvalidId> {
                let bytes = URL_SAFE_NO_PAD.decode(text).map_err(|_| InvalidId)?;
                bytes.try_into().map(Self).map_err(|_| InvalidId)
            }
        }

        impl fmt::Display for $id {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&URL_SAFE_NO_PAD.encode(self.0))
            }
        }
    )+};
}

sixteen_bytes!(
    /// Tiré au hasard par l'appareil lui-même.
    DeviceId,
    /// Le même des deux côtés, et le même si deux personnes redeviennent amies.
    ConversationId,
    /// Tiré au hasard par l'appareil qui écrit : renvoyé après une coupure, un
    /// message se reconnaît.
    MessageId,
    FileId,
    /// Dérivé du secret d'un lien d'ami. Il ne permet pas de retrouver ce secret.
    InvitationId,
);

impl DeviceId {
    pub fn random() -> Self {
        Self(random_bytes())
    }
}

impl MessageId {
    pub fn random() -> Self {
        Self(random_bytes())
    }
}

impl FileId {
    pub fn random() -> Self {
        Self(random_bytes())
    }
}

impl ConversationId {
    pub fn between(a: &AccountId, b: &AccountId) -> Self {
        let hash = Sha256::new()
            .chain_update(b"messagerie/v1/conversation\0")
            .chain_update(a.min(b).as_bytes())
            .chain_update(a.max(b).as_bytes())
            .finalize();
        Self(std::array::from_fn(|index| hash[index]))
    }
}

fn random_bytes() -> [u8; 16] {
    let mut bytes = [0; 16];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

/// Le texte n'est pas un identifiant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidId;

impl fmt::Display for InvalidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("identifiant invalide")
    }
}

impl std::error::Error for InvalidId {}

macro_rules! text_conversions {
    ($($id:ident),+) => {$(
        impl TryFrom<String> for $id {
            type Error = InvalidId;

            fn try_from(text: String) -> Result<Self, InvalidId> {
                text.parse()
            }
        }

        impl From<$id> for String {
            fn from(id: $id) -> String {
                id.to_string()
            }
        }

        impl fmt::Debug for $id {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({self})", stringify!($id))
            }
        }
    )+};
}

text_conversions!(AccountId, DeviceId, ConversationId, MessageId, FileId, InvitationId);

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn id_is_forgiving_to_type() {
        for typed in ["K7Q4-9MTX", "k7q49mtx", " k7q4 9mtx ", "K7Q4–9MTX"] {
            assert_eq!(typed.parse::<AccountId>().unwrap().to_string(), "K7Q4-9MTX");
        }
    }

    #[test]
    fn first_names_are_never_ids() {
        for name in ["Léa", "Caroline", "Stephane", "K7Q4-9MT", "K7Q4-9MTXX", ""] {
            assert!(name.parse::<AccountId>().is_err(), "{name}");
        }
    }

    #[test]
    fn random_ids_are_valid_and_different() {
        let ids: HashSet<_> = (0..10_000).map(|_| AccountId::random()).collect();
        assert_eq!(ids.len(), 10_000);
        assert!(ids.iter().all(|id| id.to_string().parse() == Ok(*id)));
    }

    #[test]
    fn ids_travel_as_text() {
        let account: AccountId = serde_json::from_str("\"k7q4 9mtx\"").unwrap();
        assert_eq!(serde_json::to_string(&account).unwrap(), "\"K7Q4-9MTX\"");
        assert!(serde_json::from_str::<AccountId>("\"Caroline\"").is_err());

        let device: DeviceId = "AAECAwQFBgcICQoLDA0ODw".parse().unwrap();
        assert_eq!(device.as_bytes(), &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
        assert_eq!(serde_json::to_string(&device).unwrap(), "\"AAECAwQFBgcICQoLDA0ODw\"");
        assert!("AAECAw".parse::<DeviceId>().is_err());
    }

    #[test]
    fn both_sides_find_the_same_conversation() {
        let [lea, zoe, max] = ["K7Q4-9MTX", "2345-6789", "2345-678A"].map(|id| id.parse().unwrap());
        let conversation = ConversationId::between(&lea, &zoe);
        assert_eq!(conversation, ConversationId::between(&zoe, &lea));
        // Calculé à part, en Python.
        assert_eq!(conversation.to_string(), "_sOXd1MdDeAVZ6Bf7-Luhg");
        assert_ne!(conversation, ConversationId::between(&lea, &max));
    }
}
