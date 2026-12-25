//! Logique commune à toutes les apps : comptes et chiffrement.
#![forbid(unsafe_code)]

mod account;
mod arrival;
mod attachment;
mod call;
mod client;
mod contact;
mod content;
mod conversation;
mod device;
mod error;
mod group;
mod history;
mod invitation;
mod kept;
mod key;
mod message;
mod name;
mod password;
mod recovery;
mod sealed;
mod state;
mod storage;
mod thread;
mod transfer;
mod transport;
mod vault;
mod waiter;

pub use account::{login, recover, register};
pub use arrival::{Arrival, Arriving};
pub use attachment::{Attachment, AttachmentKind, ImageFormat};
pub use call::{CallSignal, Heard, Outcome};
pub use client::{Client, Draft, Page, Update};
pub use conversation::Conversation;
pub use device::{Device, DeviceKeys, devices, disconnect};
pub use error::Error;
pub use invitation::{Invitation, Invited, qr};
pub use message::{Body, Change, Changed, Message, Reaction, SendState};
pub use messagerie_proto::api::{
    ARRIVAL_SECONDS, ChangeSettings, Relay, Settings, Status, StorageUse,
};
pub use password::{WeakPassword, check as check_password};
pub use recovery::RecoveryCode;
pub use state::DeviceState;
pub use storage::{Record, Storage, StorageError};
pub use transfer::{CLEAR_CHUNK, Transfers, Upload};
pub use transport::{Method, NetworkError, Request, Response, Transport};
pub use vault::Vault;
pub use waiter::Waiter;
