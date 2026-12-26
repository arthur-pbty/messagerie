//! Moteur des apps installées : le noyau, le réseau, le disque et la boucle qui
//! reçoit et envoie. Ce que `web/src/core/worker.ts` fait pour le site.
#![deny(unsafe_code)]

#[macro_use]
mod turns;
mod wake;

mod actions;
mod arrivals;
mod calls;
mod cutter;
mod disk;
mod engine;
mod files;
mod http;
mod line;
mod outbox;
mod shelf;
mod shown;
mod updates;

pub use arrivals::{Arrival, new_device_name, scan};
pub use calls::{CallAct, CallNow, CallProblem, LinkState, LinkTold, Reason, Stage};
pub use disk::Disk;
pub use engine::{Engine, Listener};
pub use files::{Contents, Storing};
pub use line::Relay;
pub use shown::{
    Account, Content, Conversation, Device, Draft, File, FileKind, Friendship, ImageFormat,
    Invitation, Invited, Message, News, Opened, Outcome, Outgoing, Page, Post, Posted, Prepared,
    Reaction, Settings, State, StorageUse, Stored, Told, ToldChange, What,
};
pub use updates::Update;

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
