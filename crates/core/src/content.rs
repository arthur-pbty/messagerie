//! Ce que contient un message, une fois déchiffré.

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{Error, sealed::encode};

const LONGEST: usize = 4_000;
/// Un message est complété à un multiple de cette taille : « oui » et « non
/// merci » ne se distinguent pas.
const STEP: usize = 128;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Content {
    Text {
        text: String,
    },
    /// Écrit par une app plus récente.
    #[serde(other)]
    Unknown,
}

impl Content {
    pub(crate) fn text(text: &str) -> Result<Self, Error> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > LONGEST {
            return Err(Error::InvalidMessage);
        }
        Ok(Self::Text { text: text.to_owned() })
    }

    pub(crate) fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut bytes = encode(self);
        let length = bytes.len().next_multiple_of(STEP);
        bytes.resize(length, 0);
        bytes
    }

    /// `None` si ces octets ne viennent pas de `to_bytes`.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        ciborium::from_reader(bytes).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(value: ciborium::Value) -> Option<Content> {
        let mut bytes = Vec::new();
        ciborium::into_writer(&value, &mut bytes).unwrap();
        Content::from_bytes(&bytes)
    }

    #[test]
    fn a_text_survives() {
        let longest = "é".repeat(4_000);
        for text in ["oui", "Ça va ?\n\n👨‍👩‍👧 <b>à demain</b>", &longest] {
            let bytes = Content::text(text).unwrap().to_bytes();
            assert!(Content::from_bytes(&bytes) == Some(Content::Text { text: text.to_owned() }));
        }
        assert!(Content::text("  \n oui \n") == Content::text("oui"));
    }

    #[test]
    fn empty_or_too_long_texts_are_refused() {
        for text in ["", " \n ", &"a".repeat(4_001)] {
            assert!(Content::text(text) == Err(Error::InvalidMessage), "{} octets", text.len());
        }
    }

    #[test]
    fn a_newer_kind_of_message_is_recognized() {
        let text = |text: &str| ciborium::Value::from(text);
        let sticker = vec![(text("kind"), text("sticker")), (text("x"), 1.into())];
        assert!(read(ciborium::Value::Map(sticker)) == Some(Content::Unknown));

        let reply =
            vec![(text("kind"), text("text")), (text("text"), text("oui")), (text("to"), 1.into())];
        assert!(read(ciborium::Value::Map(reply)) == Some(Content::text("oui").unwrap()));
    }

    #[test]
    fn anything_else_is_unreadable() {
        for bytes in [&[][..], &[0; 128], b"oui", &[0xff; 64]] {
            assert!(Content::from_bytes(bytes).is_none(), "{bytes:?}");
        }
    }
}
