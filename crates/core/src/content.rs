//! Ce que contient un message, une fois déchiffré.

use messagerie_proto::{
    FileId, MessageId,
    api::{About, AboutKind, LONGEST_LIFE},
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{Attachment, Error, Outcome, sealed::encode};

const LONGEST: usize = 4_000;
const LONGEST_EMOJI_BYTES: usize = 40;
/// Un message est complété à un multiple de cette taille : « oui » et « non
/// merci » ne se distinguent pas.
const STEP: usize = 128;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Content {
    Text {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reply_to: Option<MessageId>,
    },
    File {
        file: Attachment,
        /// Une légende, souvent vide.
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reply_to: Option<MessageId>,
    },
    /// Remplace la réaction précédente de la même personne. Sans emoji, la retire.
    Reaction { to: MessageId, emoji: Option<String> },
    /// Le nouveau texte de `to`, dont il prend la place dans l'historique.
    Edit {
        to: MessageId,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reply_to: Option<MessageId>,
    },
    /// Prend la place de `to` dans l'historique, pour tous.
    Deletion { to: MessageId },
    /// Un appel terminé, écrit par celui qui a appelé.
    Call { video: bool, outcome: Outcome },
    /// Les messages suivants disparaissent après ce temps, en secondes. Sans lui, ils
    /// restent.
    Timer { lasts: Option<u32> },
    /// Écrit par une app plus récente.
    #[serde(other)]
    Unknown,
}

impl Content {
    pub(crate) fn text(text: &str, reply_to: Option<MessageId>) -> Result<Self, Error> {
        Ok(Self::Text { text: checked(text)?, reply_to })
    }

    pub(crate) fn file(
        file: Attachment,
        text: &str,
        reply_to: Option<MessageId>,
    ) -> Result<Self, Error> {
        let text = if text.trim().is_empty() { String::new() } else { checked(text)? };
        Ok(Self::File { file: file.cleaned(), text, reply_to })
    }

    pub(crate) fn edit(
        to: MessageId,
        text: &str,
        reply_to: Option<MessageId>,
    ) -> Result<Self, Error> {
        Ok(Self::Edit { to, text: checked(text)?, reply_to })
    }

    pub(crate) fn timer(lasts: Option<u32>) -> Result<Self, Error> {
        let content = Self::Timer { lasts };
        if content.is_sensible() { Ok(content) } else { Err(Error::InvalidMessage) }
    }

    fn is_sensible(&self) -> bool {
        !matches!(self, Self::Timer { lasts: Some(lasts) } if *lasts == 0 || *lasts > LONGEST_LIFE)
    }

    pub(crate) fn reaction(to: MessageId, emoji: Option<&str>) -> Result<Self, Error> {
        if emoji.is_some_and(|emoji| !is_emoji(emoji)) {
            return Err(Error::InvalidMessage);
        }
        Ok(Self::Reaction { to, emoji: emoji.map(str::to_owned) })
    }

    /// Le message que ce contenu change. `None` si c'en est un nouveau.
    pub(crate) fn about(&self) -> Option<About> {
        let (message, kind) = match self {
            Self::Text { .. }
            | Self::File { .. }
            | Self::Call { .. }
            | Self::Timer { .. }
            | Self::Unknown => return None,
            Self::Reaction { to, .. } => (*to, AboutKind::Reaction),
            Self::Edit { to, .. } => (*to, AboutKind::Edit),
            Self::Deletion { to } => (*to, AboutKind::Deletion),
        };
        Some(About { message, kind })
    }

    /// Le fichier qui part avec ce message.
    pub(crate) fn file_id(&self) -> Option<FileId> {
        match self {
            Self::File { file, .. } => Some(file.id),
            _ => None,
        }
    }

    pub(crate) fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut bytes = encode(self);
        let length = bytes.len().next_multiple_of(STEP);
        bytes.resize(length, 0);
        bytes
    }

    /// `None` si ces octets ne viennent pas de `to_bytes`.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        match ciborium::from_reader(bytes).ok()? {
            Self::Reaction { emoji: Some(emoji), .. } if !is_emoji(&emoji) => Some(Self::Unknown),
            Self::File { file, text, reply_to } => {
                Some(Self::File { file: file.cleaned(), text, reply_to })
            }
            Self::Call { video, outcome } => {
                Some(Self::Call { video, outcome: outcome.sensible() })
            }
            content if !content.is_sensible() => Some(Self::Unknown),
            content => Some(content),
        }
    }
}

fn checked(text: &str) -> Result<String, Error> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > LONGEST {
        return Err(Error::InvalidMessage);
    }
    Ok(text.to_owned())
}

/// Pas une preuve, mais assez pour qu'une réaction ne porte ni mot ni phrase.
fn is_emoji(text: &str) -> bool {
    let is_word = |letter: char| {
        let drawn_as_letter = matches!(letter, 'ℹ' | 'Ⓜ' | '🅰'..='🆉');
        letter.is_alphabetic() && !drawn_as_letter
    };
    let turns_text = |letter| matches!(letter, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let refused = |letter: char| {
        is_word(letter) || letter.is_whitespace() || letter.is_control() || turns_text(letter)
    };
    !text.is_ascii() && text.len() <= LONGEST_EMOJI_BYTES && !text.chars().any(refused)
}

#[cfg(test)]
mod tests {
    use messagerie_proto::Fixed;

    use super::*;
    use crate::AttachmentKind;

    fn said(text: &str) -> Result<Content, Error> {
        Content::text(text, None)
    }

    fn read(value: ciborium::Value) -> Option<Content> {
        let mut bytes = Vec::new();
        ciborium::into_writer(&value, &mut bytes).unwrap();
        Content::from_bytes(&bytes)
    }

    #[test]
    fn a_text_survives() {
        let longest = "é".repeat(4_000);
        for text in ["oui", "Ça va ?\n\n👨‍👩‍👧 <b>à demain</b>", &longest] {
            let bytes = said(text).unwrap().to_bytes();
            let expected = Content::Text { text: text.to_owned(), reply_to: None };
            assert!(Content::from_bytes(&bytes) == Some(expected));
        }
        assert!(said("  \n oui \n") == said("oui"));
    }

    #[test]
    fn every_change_survives() {
        let to = MessageId::random();
        for content in [
            Content::text("oui", Some(to)).unwrap(),
            Content::reaction(to, Some("👍")).unwrap(),
            Content::reaction(to, None).unwrap(),
            Content::edit(to, " oui ", Some(MessageId::random())).unwrap(),
            Content::Deletion { to },
        ] {
            assert!(Content::from_bytes(&content.to_bytes()) == Some(content));
        }
        assert!(Content::edit(to, " ", None) == Err(Error::InvalidMessage));
    }

    #[test]
    fn a_reaction_is_an_emoji() {
        let to = MessageId::random();
        for emoji in ["👍", "❤️", "👨‍👩‍👧", "1️⃣", "🇫🇷", "ℹ️", "🅰️", "👩🏻‍❤️‍💋‍👩🏼", "🏴󠁧󠁢󠁥󠁮󠁧󠁿"]
        {
            assert!(Content::reaction(to, Some(emoji)).is_ok(), "{emoji}");
        }
        let too_long = "👍".repeat(11);
        let refused =
            ["", "ok", "123", "é", "👍👍 ", " ", "👍\n", "\u{202e}👍", "👍 oui", &too_long];
        for text in refused {
            assert!(Content::reaction(to, Some(text)) == Err(Error::InvalidMessage), "{text:?}");
        }
        // Une app trafiquée envoie ce qu'elle veut.
        let forged = Content::Reaction { to, emoji: Some("insulte".to_owned()) };
        assert!(Content::from_bytes(&forged.to_bytes()) == Some(Content::Unknown));
    }

    #[test]
    fn a_file_is_cleaned_both_ways() {
        let kind = AttachmentKind::Voice { seconds: 3, bars: vec![0; 1_000] };
        let (id, key) = (FileId::random(), Fixed::random());
        let forged = Attachment { id, key, size: 10, name: "../a.mp3".to_owned(), kind };
        let clean =
            Attachment { name: "a.mp3".to_owned(), kind: AttachmentKind::File, ..forged.clone() };
        let expected = |text: &str| Content::File {
            file: clean.clone(),
            text: text.to_owned(),
            reply_to: None,
        };
        assert!(Content::file(forged.clone(), " \n", None) == Ok(expected("")));
        assert!(Content::file(forged.clone(), " oui ", None) == Ok(expected("oui")));
        let sent = Content::File { file: forged, text: "oui".to_owned(), reply_to: None };
        assert!(Content::from_bytes(&sent.to_bytes()) == Some(expected("oui")));
    }

    #[test]
    fn empty_or_too_long_texts_are_refused() {
        for text in ["", " \n ", &"a".repeat(4_001)] {
            assert!(said(text) == Err(Error::InvalidMessage), "{} octets", text.len());
        }
    }

    #[test]
    fn a_newer_kind_of_message_is_recognized() {
        let text = |text: &str| ciborium::Value::from(text);
        let sticker = vec![(text("kind"), text("sticker")), (text("x"), 1.into())];
        assert!(read(ciborium::Value::Map(sticker)) == Some(Content::Unknown));

        let newer =
            vec![(text("kind"), text("text")), (text("text"), text("oui")), (text("x"), 1.into())];
        assert!(read(ciborium::Value::Map(newer)) == Some(said("oui").unwrap()));
    }

    #[test]
    fn anything_else_is_unreadable() {
        for bytes in [&[][..], &[0; 128], b"oui", &[0xff; 64]] {
            assert!(Content::from_bytes(bytes).is_none(), "{bytes:?}");
        }
    }
}
