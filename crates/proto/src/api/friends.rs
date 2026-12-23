//! Liens d'ami, et ce que chaque compte sait de ses amis.

use serde::{Deserialize, Serialize};

use crate::{AccountId, Bytes, ConversationId, InvitationId};

/// Un nouveau lien. Son secret n'arrive au serveur que scellé par la clé du
/// compte, pour que ses autres appareils puissent lire la carte reçue en réponse.
#[derive(Serialize, Deserialize)]
pub struct NewInvitation {
    pub id: InvitationId,
    /// La carte de l'inviteur, scellée par le secret du lien.
    pub card: Bytes,
    pub sealed_secret: Bytes,
}

#[derive(Serialize, Deserialize)]
pub struct InvitationCreated {
    pub expires_in: i64,
}

#[derive(Serialize, Deserialize)]
pub struct InvitationFound {
    pub from: AccountId,
    pub card: Bytes,
    pub expires_in: i64,
}

#[derive(Serialize, Deserialize)]
pub struct AcceptInvitation {
    /// La carte de l'invité, scellée par le secret du lien.
    pub card: Bytes,
    /// La fiche que l'invité garde de l'inviteur.
    pub contact: Bytes,
}

/// Où en est une amitié, vue d'un des deux comptes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Friends,
    /// L'autre nous a retiré : la discussion reste lisible.
    Removed,
    /// Nous avons retiré l'autre : il ne reste rien chez nous.
    Left,
    /// Le compte de l'autre n'existe plus : la discussion reste lisible.
    Deleted,
}

/// Ce qui a changé depuis la version demandée.
#[derive(Serialize, Deserialize)]
pub struct Changes {
    pub version: u64,
    /// Toute la liste est là : ce qui n'y est pas n'existe plus.
    pub complete: bool,
    pub conversations: Vec<ListedConversation>,
}

#[derive(Serialize, Deserialize)]
pub struct ListedConversation {
    pub id: ConversationId,
    pub friend: AccountId,
    pub status: Status,
    /// Scellée par la clé du compte.
    pub contact: Option<Bytes>,
    /// À transformer en fiche par le premier appareil qui la voit.
    pub received: Option<ReceivedCard>,
    pub last_seq: u64,
    pub unread: u32,
}

#[derive(Serialize, Deserialize)]
pub struct ReceivedCard {
    pub card: Bytes,
    pub sealed_secret: Bytes,
}

#[derive(Serialize, Deserialize)]
pub struct SaveContact {
    pub contact: Bytes,
    /// Tirée d'une carte reçue : sans effet si un autre appareil l'a déjà fait.
    pub from_card: bool,
}
