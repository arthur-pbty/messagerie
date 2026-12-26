//! Ce que les écrans voient du noyau. Les heures sont en secondes depuis 1970.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_core as core;
use messagerie_core::{AttachmentKind, Body, Changed, SendState, Status};
use messagerie_proto::{Bytes, ConversationId, Fixed};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Account {
    pub id: String,
    pub name: String,
    /// Présent tant que la personne n'a pas confirmé l'avoir noté.
    pub unconfirmed_code: Option<String>,
    /// Un changement de code a été coupé : aucun code ne marche à coup sûr.
    pub recovery_in_doubt: bool,
    /// L'appareil refuse d'enregistrer : l'app oubliera ce compte en se fermant.
    pub unsaved: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Device {
    pub id: String,
    /// Absent si le nom est illisible.
    pub name: Option<String>,
    pub last_seen_at: i64,
    pub current: bool,
    /// `false` si rien ne prouve que le compte a lui-même ajouté cet appareil.
    pub verified: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Invitation {
    pub secret: String,
    /// En secondes.
    pub expires_in: i64,
}

/// Un lien reçu, à accepter ou à refuser.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Invited {
    pub secret: String,
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum Opened {
    Invited { from: Invited },
    AlreadyFriends { conversation: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Friendship {
    Friends,
    /// L'un des deux a retiré l'autre.
    Removed,
    /// Le compte de l'ami n'existe plus.
    Deleted,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Conversation {
    pub id: String,
    /// L'ID du compte de l'ami.
    pub friend: String,
    pub friendship: Friendship,
    /// Le nom que l'ami s'est donné.
    pub name: String,
    pub nickname: Option<String>,
    pub unread: u32,
    /// Nos messages programmés, avec ceux qui ne partiront pas.
    pub scheduled: u32,
    /// Le temps que dureront les prochains messages, en secondes. Absent : ils restent.
    pub lasts: Option<u32>,
    /// L'ami a lu jusqu'à ce `seq`. Absent si l'un des deux ne le montre pas.
    pub friend_read: Option<i64>,
    /// Jamais un message programmé.
    pub last: Option<Message>,
    pub verification_code: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Message {
    pub id: String,
    /// Sa place dans la discussion. Absente tant que le serveur ne l'a pas reçu.
    pub seq: Option<i64>,
    pub from_me: bool,
    pub at: Option<i64>,
    /// Pour un fichier, une légende, souvent vide.
    pub text: String,
    pub content: Content,
    /// Le temps qu'il dure, en secondes.
    pub lasts: Option<u32>,
    pub edited: bool,
    /// Le message auquel il répond. Il n'existe peut-être plus.
    pub reply_to: Option<String>,
    /// Une par personne au plus, l'ami d'abord.
    pub reactions: Vec<Reaction>,
    pub state: State,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum Content {
    Text,
    File {
        file: File,
    },
    /// L'auteur du message est celui qui a appelé.
    Call {
        video: bool,
        outcome: Outcome,
    },
    /// Le temps que durent les suivants.
    Timer {
        lasts: Option<u32>,
    },
    /// Pour tous.
    Deleted,
    /// Écrit par une app plus récente.
    Unknown,
    Unreadable,
}

/// Un fichier déjà sur le serveur, avec la clé pour l'ouvrir. Encore en train de partir,
/// il n'a pas de clé.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct File {
    pub id: String,
    /// En base64url, comme `preview`.
    pub key: String,
    /// En octets.
    pub size: i64,
    pub name: String,
    pub kind: FileKind,
}

/// Comment le montrer.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FileKind {
    Image {
        format: ImageFormat,
        width: u32,
        height: u32,
        /// Une image minuscule, à montrer floue en attendant.
        preview: String,
    },
    Video {
        width: u32,
        height: u32,
        preview: String,
    },
    Voice {
        seconds: u32,
        /// La hauteur de chaque barre du dessin, de 0 à 255.
        bars: Vec<i32>,
    },
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Gif,
    Webp,
}

/// Un message à envoyer.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Draft {
    /// Peut être vide avec un fichier.
    pub text: String,
    /// Déjà sur le serveur.
    pub file: Option<File>,
    pub reply_to: Option<String>,
    /// L'heure à laquelle il partira. Absente : tout de suite.
    pub at: Option<i64>,
}

/// Un message dont le fichier n'est pas encore parti.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Post {
    pub text: String,
    pub file: Option<Prepared>,
    pub reply_to: Option<String>,
    pub at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Prepared {
    pub stored: Stored,
    pub name: String,
    pub kind: FileKind,
}

/// Un fichier que l'appareil garde, chiffré.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Stored {
    pub id: String,
    pub size: i64,
}

/// Ce qui attend l'envoi d'un fichier, le sien ou celui d'avant. Il part même si l'app
/// se ferme entre-temps.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Outgoing {
    pub id: String,
    pub conversation: String,
    pub text: String,
    pub file: Option<File>,
    pub reply_to: Option<String>,
    pub at: Option<i64>,
    /// Le code de l'erreur. Il ne repartira que si la personne le demande.
    pub failure: Option<String>,
}

/// Il est devenu un vrai message.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Posted {
    pub outgoing: String,
    pub conversation: String,
    pub message: Message,
}

/// Les mêmes sur tous les appareils du compte.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Settings {
    /// Montrer à ses amis quand on lit et quand on écrit, et voir de même.
    pub presence: bool,
    /// Le temps que le serveur garde nos messages, en secondes. Absent : toujours.
    pub keep: Option<u32>,
}

/// En octets.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct StorageUse {
    pub used: i64,
    pub limit: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Outcome {
    Missed,
    Declined,
    Answered { seconds: u32 },
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Reaction {
    pub from_me: bool,
    pub emoji: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum State {
    Sent,
    Pending,
    /// Plus amis, ou trop de messages programmés.
    Refused,
    /// Son fichier n'est plus sur le serveur.
    Lost,
    /// Partira à `at`.
    Scheduled,
    /// N'est pas parti, faute d'être encore amis à l'heure dite.
    Missed,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Page {
    pub messages: Vec<Message>,
    /// Il y en a de plus anciens.
    pub more: bool,
}

/// Tout ce qui a changé, que l'écran l'ait demandé ou non.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct News {
    /// Absent aussi quand cet appareil a été déconnecté depuis un autre.
    pub account: Option<Account>,
    /// `false` : personne ne sait encore si ce compte a des amis.
    pub known: bool,
    /// Toutes, dans l'ordre où les montrer.
    pub conversations: Vec<Conversation>,
    /// Reçus, envoyés ou refusés. Un message déjà montré est à remplacer.
    pub messages: Vec<Told>,
    /// À appliquer ensuite aux messages déjà montrés.
    pub changes: Vec<ToldChange>,
    /// Les discussions à relire avec `messages`.
    pub reload: Vec<String>,
    /// Ce que l'ami avait écrit dans une discussion qu'il a fallu relire : `messages` ne l'a
    /// pas dit. Pour l'annoncer. Il y a aussi des messages déjà lus.
    pub missed: Vec<Told>,
    /// Les discussions où l'ami vient d'écrire quelque chose, sans l'envoyer encore.
    pub typing: Vec<String>,
    /// `false` : le serveur ne répond plus. Le moteur réessaie tout seul.
    pub online: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Told {
    pub conversation: String,
    pub message: Message,
}

/// Ce que quelqu'un vient de faire à un message.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ToldChange {
    pub conversation: String,
    pub message: String,
    pub from_me: bool,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum What {
    /// À la place de la précédente. Sans emoji, la retire.
    Reaction {
        emoji: Option<String>,
    },
    Edited {
        text: String,
    },
    Deleted,
}

impl Invited {
    pub(crate) fn new(from: &core::Invited) -> Self {
        let core::Invited { secret, account_id, name } = from;
        Self { secret: secret.clone(), id: account_id.to_string(), name: name.clone() }
    }
}

impl From<core::Device> for Device {
    fn from(device: core::Device) -> Self {
        let core::Device { id, name, last_seen_at, current, verified } = device;
        Self { id: id.to_string(), name, last_seen_at, current, verified }
    }
}

impl From<&core::Conversation> for Conversation {
    fn from(one: &core::Conversation) -> Self {
        Self {
            id: one.id.to_string(),
            friend: one.friend.to_string(),
            friendship: match one.status {
                Status::Friends => Friendship::Friends,
                Status::Deleted => Friendship::Deleted,
                // Une discussion quittée n'est jamais montrée.
                Status::Removed | Status::Left => Friendship::Removed,
            },
            name: one.name.clone(),
            nickname: one.nickname.clone(),
            unread: one.unread,
            scheduled: one.scheduled,
            lasts: one.lasts,
            friend_read: one.friend_read.map(place),
            last: one.last.as_ref().map(Message::from),
            verification_code: one.verification_code.clone(),
        }
    }
}

impl From<&core::Message> for Message {
    fn from(one: &core::Message) -> Self {
        let text = match &one.body {
            Body::Text { text, .. } | Body::File { text, .. } => text.clone(),
            _ => String::new(),
        };
        let content = match &one.body {
            Body::Text { .. } => Content::Text,
            Body::File { file, .. } => Content::File { file: File::from(file) },
            Body::Call { video, outcome } => Content::Call {
                video: *video,
                outcome: match *outcome {
                    core::Outcome::Missed => Outcome::Missed,
                    core::Outcome::Declined => Outcome::Declined,
                    core::Outcome::Answered { seconds } => Outcome::Answered { seconds },
                },
            },
            Body::Timer { lasts } => Content::Timer { lasts: *lasts },
            Body::Deleted => Content::Deleted,
            Body::Unknown => Content::Unknown,
            Body::Unreadable => Content::Unreadable,
        };
        let reactions = one.reactions.iter();
        let reactions =
            reactions.map(|one| Reaction { from_me: one.from_me, emoji: one.emoji.clone() });
        Self {
            id: one.id.to_string(),
            seq: one.seq.map(place),
            from_me: one.from_me,
            at: one.at,
            text,
            content,
            lasts: one.lasts,
            edited: matches!(one.body, Body::Text { edited: true, .. }),
            reply_to: one.reply_to.map(|id| id.to_string()),
            reactions: reactions.collect(),
            state: match one.state {
                SendState::Sent => State::Sent,
                SendState::Pending => State::Pending,
                SendState::Refused => State::Refused,
                SendState::Lost => State::Lost,
                SendState::Scheduled => State::Scheduled,
                SendState::Missed => State::Missed,
            },
        }
    }
}

impl ToldChange {
    pub(crate) fn new(conversation: &ConversationId, change: &core::Change) -> Self {
        Self {
            conversation: conversation.to_string(),
            message: change.message.to_string(),
            from_me: change.from_me,
            what: match &change.what {
                Changed::Reaction(emoji) => What::Reaction { emoji: emoji.clone() },
                Changed::Edited(text) => What::Edited { text: text.clone() },
                Changed::Deleted => What::Deleted,
            },
        }
    }
}

impl From<&core::Attachment> for File {
    fn from(file: &core::Attachment) -> Self {
        Self {
            id: file.id.to_string(),
            key: URL_SAFE_NO_PAD.encode(file.key.0),
            size: place(file.size),
            name: file.name.clone(),
            kind: FileKind::from(&file.kind),
        }
    }
}

impl TryFrom<File> for core::Attachment {
    type Error = core::Error;

    fn try_from(file: File) -> Result<Self, core::Error> {
        let invalid = core::Error::InvalidFile;
        let Ok(key) = URL_SAFE_NO_PAD.decode(&file.key) else { return Err(invalid) };
        let (Ok(id), Ok(key), Ok(size)) =
            (file.id.parse(), key.try_into(), u64::try_from(file.size))
        else {
            return Err(invalid);
        };
        Ok(Self { id, key: Fixed(key), size, name: file.name, kind: file.kind.into() })
    }
}

impl From<&AttachmentKind> for FileKind {
    fn from(kind: &AttachmentKind) -> Self {
        let encoded = |preview: &Bytes| URL_SAFE_NO_PAD.encode(&preview.0);
        match kind {
            AttachmentKind::Image { format, width, height, preview } => Self::Image {
                format: match format {
                    core::ImageFormat::Jpeg => ImageFormat::Jpeg,
                    core::ImageFormat::Png => ImageFormat::Png,
                    core::ImageFormat::Gif => ImageFormat::Gif,
                    core::ImageFormat::Webp => ImageFormat::Webp,
                },
                width: *width,
                height: *height,
                preview: encoded(preview),
            },
            AttachmentKind::Video { width, height, preview } => {
                Self::Video { width: *width, height: *height, preview: encoded(preview) }
            }
            AttachmentKind::Voice { seconds, bars } => Self::Voice {
                seconds: *seconds,
                bars: bars.iter().copied().map(i32::from).collect(),
            },
            AttachmentKind::File => Self::Other,
        }
    }
}

impl From<FileKind> for AttachmentKind {
    fn from(kind: FileKind) -> Self {
        // Un aperçu illisible manque, c'est tout.
        let decoded = |preview: String| Bytes(URL_SAFE_NO_PAD.decode(preview).unwrap_or_default());
        match kind {
            FileKind::Image { format, width, height, preview } => Self::Image {
                format: match format {
                    ImageFormat::Jpeg => core::ImageFormat::Jpeg,
                    ImageFormat::Png => core::ImageFormat::Png,
                    ImageFormat::Gif => core::ImageFormat::Gif,
                    ImageFormat::Webp => core::ImageFormat::Webp,
                },
                width,
                height,
                preview: decoded(preview),
            },
            FileKind::Video { width, height, preview } => {
                Self::Video { width, height, preview: decoded(preview) }
            }
            FileKind::Voice { seconds, bars } => {
                let bars = bars.into_iter().map(|bar| u8::try_from(bar).unwrap_or(u8::MAX));
                Self::Voice { seconds, bars: bars.collect() }
            }
            FileKind::Other => Self::File,
        }
    }
}

impl TryFrom<Draft> for core::Draft {
    type Error = core::Error;

    fn try_from(draft: Draft) -> Result<Self, core::Error> {
        let reply_to = draft.reply_to.map(|id| id.parse()).transpose();
        Ok(Self {
            text: draft.text,
            file: draft.file.map(core::Attachment::try_from).transpose()?,
            reply_to: reply_to.map_err(|_| core::Error::InvalidMessage)?,
            at: draft.at,
        })
    }
}

/// Kotlin et Swift comptent avec des entiers signés.
pub(crate) fn place(seq: u64) -> i64 {
    i64::try_from(seq).unwrap_or(i64::MAX)
}
