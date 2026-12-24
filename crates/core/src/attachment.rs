//! Ce qu'un message dit de son fichier. Le contenu voyage à part : voir `transfer`.

use messagerie_proto::{Bytes, FileId, Fixed};
use serde::{Deserialize, Deserializer, Serialize, de::IgnoredAny};

use crate::{
    name::{is_invisible, reverses_text},
    transfer::LARGEST,
};

const LONGEST_NAME_BYTES: usize = 255;
/// Au-delà, ce n'est plus une extension, seulement un point dans un nom.
const LONGEST_EXTENSION_BYTES: usize = 16;
const LONGEST_SIDE: u32 = 20_000;
const LARGEST_PREVIEW_BYTES: usize = 4 * 1024;
const MOST_BARS: usize = 64;
const LONGEST_VOICE_SECONDS: u32 = 3_600;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub id: FileId,
    /// Ne sert qu'à ce fichier.
    pub key: Fixed<32>,
    /// En octets, une fois déchiffré.
    pub size: u64,
    /// Sans dossier, ni caractère qui tromperait sur ce qu'il est.
    pub name: String,
    #[serde(flatten, deserialize_with = "known_kind")]
    pub kind: AttachmentKind,
}

/// Comment le montrer. Tout ce qui est inconnu ou absurde est un simple fichier.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AttachmentKind {
    Image {
        #[serde(rename = "type")]
        format: ImageFormat,
        width: u32,
        height: u32,
        /// Une image minuscule, à montrer floue en attendant.
        preview: Bytes,
    },
    Video {
        width: u32,
        height: u32,
        preview: Bytes,
    },
    Voice {
        seconds: u32,
        /// La hauteur de chaque barre du dessin.
        bars: Vec<u8>,
    },
    File,
}

/// Les seules images que les apps affichent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageFormat {
    #[serde(rename = "image/jpeg")]
    Jpeg,
    #[serde(rename = "image/png")]
    Png,
    #[serde(rename = "image/gif")]
    Gif,
    #[serde(rename = "image/webp")]
    Webp,
}

impl Attachment {
    /// Sans rien de trompeur ni d'absurde, qu'il vienne de nous ou d'une app
    /// trafiquée.
    pub(crate) fn cleaned(self) -> Self {
        let kind = if self.size <= LARGEST && self.kind.is_sensible() {
            self.kind
        } else {
            AttachmentKind::File
        };
        Self { name: clean_name(&self.name), kind, ..self }
    }
}

impl AttachmentKind {
    fn is_sensible(&self) -> bool {
        let is_shown = |width: &u32, height: &u32, preview: &Bytes| {
            let sides = 1..=LONGEST_SIDE;
            sides.contains(width)
                && sides.contains(height)
                && preview.0.len() <= LARGEST_PREVIEW_BYTES
        };
        match self {
            Self::Image { width, height, preview, .. } | Self::Video { width, height, preview } => {
                is_shown(width, height, preview)
            }
            Self::Voice { seconds, bars } => {
                *seconds <= LONGEST_VOICE_SECONDS && bars.len() <= MOST_BARS
            }
            Self::File => true,
        }
    }
}

/// Une app plus récente envoie peut-être un genre ou une image que celle-ci ne
/// connaît pas : son fichier reste lisible.
fn known_kind<'de, D: Deserializer<'de>>(deserializer: D) -> Result<AttachmentKind, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Read {
        Known(AttachmentKind),
        Unknown(IgnoredAny),
    }
    Ok(match Read::deserialize(deserializer)? {
        Read::Known(kind) => kind,
        Read::Unknown(_) => AttachmentKind::File,
    })
}

fn clean_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = name.chars().filter(|c| !c.is_control() && !reverses_text(*c)).collect();
    let name = name.trim();
    if name.chars().all(|c| c == '.' || is_invisible(c)) {
        return "fichier".to_owned();
    }
    if name.len() <= LONGEST_NAME_BYTES {
        return name.to_owned();
    }
    // L'extension dit avec quoi l'ouvrir : c'est le début qui raccourcit.
    let dot = name.rfind('.').filter(|dot| name.len() - dot <= LONGEST_EXTENSION_BYTES);
    let extension = &name[dot.unwrap_or(name.len())..];
    let end = name.floor_char_boundary(LONGEST_NAME_BYTES - extension.len());
    format!("{}{extension}", &name[..end])
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn described(kind: Value) -> Attachment {
        let mut attachment = json!({
            "id": FileId::random(), "key": Fixed::<32>::random(), "size": 10, "name": "a.jpg",
        });
        attachment.as_object_mut().unwrap().extend(kind.as_object().unwrap().clone());
        // Comme dans un message : écrit en CBOR, puis relu.
        let mut bytes = Vec::new();
        ciborium::into_writer(&attachment, &mut bytes).unwrap();
        ciborium::from_reader::<Attachment, _>(bytes.as_slice()).unwrap().cleaned()
    }

    fn photo(change: &str, value: Value) -> Value {
        let mut photo = json!({
            "kind": "image", "type": "image/jpeg", "width": 40, "height": 30, "preview": "AAEC",
        });
        photo[change] = value;
        photo
    }

    #[test]
    fn dangerous_names_are_cleaned() {
        let long = "é".repeat(300);
        for (name, cleaned) in [
            ("vacances à la mer (1).jpg", "vacances à la mer (1).jpg"),
            ("../../.bashrc", ".bashrc"),
            (r"C:\Windows\photo.jpg", "photo.jpg"),
            ("photo\u{202e}gpj.exe", "photogpj.exe"),
            ("a\0b\n.txt", "ab.txt"),
            ("  a.txt ", "a.txt"),
            ("", "fichier"),
            (" ", "fichier"),
            ("..", "fichier"),
            ("dossier/", "fichier"),
            ("\u{200b}", "fichier"),
            (&long, &"é".repeat(127)),
            (&format!("{long}.jpeg"), &format!("{}.jpeg", "é".repeat(125))),
            (&format!("a.{long}"), &format!("a.{}", "é".repeat(126))),
        ] {
            assert_eq!(clean_name(name), cleaned, "{name:?}");
        }
    }

    #[test]
    fn every_kind_survives() {
        for kind in [
            photo("type", json!("image/webp")),
            json!({ "kind": "video", "width": 1920, "height": 1080, "preview": "" }),
            json!({ "kind": "voice", "seconds": 12, "bars": [0, 255, 7] }),
            json!({ "kind": "file" }),
        ] {
            let read = serde_json::to_value(described(kind.clone()).kind).unwrap();
            assert_eq!(read, kind);
        }
    }

    #[test]
    fn absurd_attachments_become_plain_files() {
        let too_large = Bytes(vec![0; LARGEST_PREVIEW_BYTES + 1]);
        for kind in [
            photo("width", json!(0)),
            photo("height", json!(LONGEST_SIDE + 1)),
            photo("width", json!(u64::MAX)),
            photo("width", json!(-1)),
            photo("width", json!("large")),
            photo("type", json!("image/svg+xml")),
            photo("preview", json!(too_large)),
            photo("kind", json!("hologram")),
            json!({ "kind": "video", "width": 0, "height": 1080, "preview": "" }),
            json!({ "kind": "voice", "seconds": 12, "bars": vec![1; MOST_BARS + 1] }),
            json!({ "kind": "voice", "seconds": u32::MAX, "bars": [] }),
            json!({}),
        ] {
            assert!(described(kind.clone()).kind == AttachmentKind::File, "{kind}");
        }
        assert!(described(photo("size", json!(LARGEST + 1))).kind == AttachmentKind::File);
        assert!(described(photo("size", json!(LARGEST))).kind != AttachmentKind::File);
    }
}
