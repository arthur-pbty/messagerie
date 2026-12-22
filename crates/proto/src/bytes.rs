//! Octets transportés en base64url sans remplissage.

use std::fmt;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

/// Octets de longueur libre.
#[derive(Clone, PartialEq, Eq)]
pub struct Bytes(pub Vec<u8>);

/// Exactement `N` octets : toute autre longueur est refusée à la lecture.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fixed<const N: usize>(pub [u8; N]);

impl<const N: usize> Fixed<N> {
    pub fn random() -> Self {
        let mut bytes = [0; N];
        OsRng.fill_bytes(&mut bytes);
        Self(bytes)
    }
}

impl Serialize for Bytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&URL_SAFE_NO_PAD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        URL_SAFE_NO_PAD.decode(text).map(Self).map_err(|_| D::Error::custom("base64url attendu"))
    }
}

impl<const N: usize> Serialize for Fixed<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&URL_SAFE_NO_PAD.encode(self.0))
    }
}

impl<'de, const N: usize> Deserialize<'de> for Fixed<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bytes = Bytes::deserialize(deserializer)?.0;
        bytes.try_into().map(Self).map_err(|_| D::Error::custom(format!("{N} octets attendus")))
    }
}

// Ces octets sont souvent des clés ou des blocs chiffrés : on n'affiche que leur taille.
impl fmt::Debug for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bytes({} octets)", self.0.len())
    }
}

impl<const N: usize> fmt::Debug for Fixed<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fixed({N} octets)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_travel_as_base64url() {
        let bytes = Bytes(vec![0xfb, 0xff, 0x00]);
        assert_eq!(serde_json::to_string(&bytes).unwrap(), "\"-_8A\"");
        assert_eq!(serde_json::from_str::<Bytes>("\"-_8A\"").unwrap().0, [0xfb, 0xff, 0x00]);
        assert!(serde_json::from_str::<Bytes>("\"pas du base64 !\"").is_err());
    }

    #[test]
    fn fixed_refuses_another_length() {
        assert_eq!(serde_json::from_str::<Fixed<3>>("\"-_8A\"").unwrap().0, [0xfb, 0xff, 0x00]);
        assert!(serde_json::from_str::<Fixed<2>>("\"-_8A\"").is_err());
        assert!(serde_json::from_str::<Fixed<4>>("\"-_8A\"").is_err());
    }

    #[test]
    fn content_is_not_printable() {
        assert_eq!(format!("{:?}", Bytes(vec![7, 7, 7])), "Bytes(3 octets)");
        assert_eq!(format!("{:?}", Fixed([7; 2])), "Fixed(2 octets)");
    }
}
