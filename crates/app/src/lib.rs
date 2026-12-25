//! Moteur des apps installées : le noyau, le réseau, le disque et la boucle qui
//! reçoit et envoie. Ce que `web/src/core/worker.ts` fait pour le site.
#![deny(unsafe_code)]

mod cutter;
mod disk;
mod engine;
mod http;
mod shown;

pub use disk::Disk;
pub use engine::{Engine, Listener};
pub use shown::{
    Account, Content, Conversation, Device, File, Friendship, Invitation, Invited, Message, News,
    Opened, Outcome, Page, Reaction, State, Told, ToldChange, What,
};

uniffi::setup_scaffolding!("messagerie");

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum Failure {
    /// `code` vient du noyau (voir `Error::code`).
    #[error("{code}")]
    Refused { code: String },
}

impl From<messagerie_core::Error> for Failure {
    fn from(error: messagerie_core::Error) -> Self {
        Self::Refused { code: error.code().to_owned() }
    }
}

/// Le QR code d'un lien, ligne par ligne : `true` pour un carré noir. À entourer de
/// quatre carrés blancs.
#[uniffi::export]
pub fn qr(link: &str) -> Vec<Vec<bool>> {
    messagerie_core::qr(link)
}
