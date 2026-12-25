//! Les signaux d'appel et « écrit… », gardés le temps que les appareils les entendent. Rien n'est
//! écrit : après un redémarrage, un appel qui sonnait est à refaire, et ceux en cours
//! continuent sans nous.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Mutex, MutexGuard, PoisonError},
};

use messagerie_proto::{
    AccountId, ConversationId, DeviceId,
    api::{ErrorCode, LARGEST_SIGNAL, NewSignal, Signal, Signals},
};
use rusqlite::Connection;
use tokio::sync::watch;

use crate::{
    auth::Session,
    error::ApiError,
    journal::{Head, participants},
};

/// Plus que la sonnerie, qui dure 45 secondes.
const KEPT_SECONDS: i64 = 60;
/// Un peu plus que le temps entre deux signes d'une app où l'on écrit.
const TYPING_SECONDS: i64 = 6;
const PER_ACCOUNT: usize = 100;

/// Seulement entre amis, et une copie pour chacun des deux.
pub fn check(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    NewSignal { call: _, copies, typing: _ }: &NewSignal,
) -> Result<(), ApiError> {
    Head::writable(db, id, account)?;
    let too_large = copies.values().any(|copy| copy.0.len() > LARGEST_SIGNAL);
    if too_large || !participants(db, id)?.iter().eq(copies.keys()) {
        return Err(ErrorCode::InvalidRequest.into());
    }
    Ok(())
}

pub struct Mailboxes {
    kept: Mutex<Kept>,
    arrived: watch::Sender<()>,
}

struct Kept {
    last: u64,
    accounts: HashMap<AccountId, VecDeque<Waiting>>,
}

struct Waiting {
    until: i64,
    typing: bool,
    signal: Signal,
}

impl Waiting {
    fn is_typing(&self, id: ConversationId, session: &Session) -> bool {
        self.typing && self.signal.device_id == session.device_id && self.signal.conversation == id
    }
}

impl Mailboxes {
    /// Les numéros commencent à l'heure du démarrage, en millisecondes : ceux d'avant
    /// ne reviennent pas.
    pub fn new(now: i64) -> Self {
        let last = u64::try_from(now).unwrap_or_default() * 1_000;
        Self {
            kept: Mutex::new(Kept { last, accounts: HashMap::new() }),
            arrived: watch::Sender::new(()),
        }
    }

    pub fn deposit(&self, id: ConversationId, session: &Session, new: NewSignal, now: i64) {
        let mut kept = self.lock(now);
        kept.last += 1;
        let NewSignal { call, copies, typing } = new;
        let until = now + if typing { TYPING_SECONDS } else { KEPT_SECONDS };
        for (account, copy) in copies {
            let signal = Signal {
                seq: kept.last,
                conversation: id,
                call,
                from: session.account_id,
                device_id: session.device_id,
                copy,
            };
            let mailbox = kept.accounts.entry(account).or_default();
            // Un seul « écrit… » par appareil : il ne pousse jamais un appel dehors.
            if typing {
                mailbox.retain(|kept| !kept.is_typing(id, session));
            }
            if mailbox.len() == PER_ACCOUNT {
                if typing {
                    continue;
                }
                mailbox.pop_front();
            }
            mailbox.push_back(Waiting { until, typing, signal });
        }
        drop(kept);
        self.arrived.send_replace(());
    }

    /// Ce que cet appareil écrivait est arrivé.
    pub fn stop_typing(&self, id: ConversationId, session: &Session, now: i64) {
        for mailbox in self.lock(now).accounts.values_mut() {
            mailbox.retain(|kept| !kept.is_typing(id, session));
        }
    }

    /// Ceux d'après `after`, sauf les siens.
    pub fn after(&self, session: &Session, after: u64, now: i64) -> Signals {
        let kept = self.lock(now);
        let signals: Vec<_> = kept.heard_by(session, after).cloned().collect();
        Signals { last: signals.last().map_or(after, |signal| signal.seq), signals }
    }

    /// Le numéro du dernier que cet appareil peut entendre, ou `heard`.
    pub fn latest(&self, session: &Session, heard: u64, now: i64) -> u64 {
        self.lock(now).heard_by(session, heard).last().map_or(heard, |signal| signal.seq)
    }

    /// Comme `Db::writes`.
    pub fn arrivals(&self) -> watch::Receiver<()> {
        self.arrived.subscribe()
    }

    fn lock(&self, now: i64) -> MutexGuard<'_, Kept> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.accounts.retain(|_, mailbox| {
            mailbox.retain(|kept| kept.until > now);
            !mailbox.is_empty()
        });
        kept
    }
}

impl Kept {
    fn heard_by(&self, session: &Session, after: u64) -> impl Iterator<Item = &Signal> {
        let device: DeviceId = session.device_id;
        let mailbox = self.accounts.get(&session.account_id).into_iter().flatten();
        mailbox
            .map(|kept| &kept.signal)
            .filter(move |signal| signal.seq > after && signal.device_id != device)
    }
}
