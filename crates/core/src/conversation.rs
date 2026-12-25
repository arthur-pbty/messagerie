//! Une discussion avec un ami, telle que les interfaces la montrent.

use messagerie_proto::{
    AccountId, ConversationId,
    api::{ListedConversation, Status},
};
use sha2::{Digest, Sha256};

use crate::{
    DeviceState, Message,
    contact::{Card, Contact},
    group::Person,
    message::Copies,
    thread::{Thread, Waiting},
};

pub struct Conversation {
    pub id: ConversationId,
    pub friend: AccountId,
    pub status: Status,
    /// Le nom que l'ami s'est donné.
    pub name: String,
    /// Le nom que nous lui donnons.
    pub nickname: Option<String>,
    /// Messages reçus et pas encore lus.
    pub unread: u32,
    /// Nos messages programmés, avec ceux qui ne partiront pas.
    pub scheduled: u32,
    /// Le temps que dureront les prochains messages, en secondes. Sans lui, ils restent.
    pub lasts: Option<u32>,
    /// L'ami a lu nos messages jusqu'à cette place. `None` si l'un des deux ne le
    /// montre pas.
    pub friend_read: Option<u64>,
    /// Le même chez l'ami si personne ne s'est glissé entre nous.
    pub verification_code: String,
    /// Le dernier message, même s'il attend encore de partir.
    pub last: Option<Message>,
    identity_key: [u8; 32],
    pub(crate) history_key: [u8; 32],
    /// Le dernier message que le serveur a reçu.
    pub(crate) last_sent: Option<Message>,
    /// La dernière entrée du serveur, et la dernière que cet appareil a lue.
    last_seq: u64,
    pub(crate) seq: u64,
    /// Une autre valeur : un de nos appareils a effacé quelque chose.
    pub(crate) revision: u64,
    /// Ceux que le serveur a.
    deposited: u32,
    /// Ce que le serveur sait de `lasts`.
    pub(crate) settled_lasts: Option<u32>,
    waiting: bool,
    /// L'heure du dernier message, même effacé.
    active_at: Option<i64>,
}

impl Conversation {
    pub(crate) fn new(
        state: &DeviceState,
        listed: &ListedConversation,
        contact: Contact,
        thread: &Thread,
    ) -> Self {
        let me = (&state.account_id, &Card::of(state));
        let verification_code = verification_code(me, (&listed.friend, &contact.card));
        let Contact { card: Card { name, identity_key, history_key }, nickname } = contact;
        let mut conversation = Self {
            id: listed.id,
            friend: listed.friend,
            status: listed.status,
            name,
            nickname,
            unread: listed.unread,
            scheduled: 0,
            lasts: listed.lasts,
            friend_read: listed.friend_read,
            verification_code,
            active_at: listed.active_at,
            last: None,
            identity_key,
            history_key,
            last_sent: None,
            last_seq: listed.last_seq,
            seq: 0,
            revision: listed.revision,
            deposited: listed.scheduled,
            settled_lasts: listed.lasts,
            waiting: false,
        };
        let copies = Copies::of(state, &conversation);
        conversation.last_sent = listed.last.as_ref().and_then(|last| copies.message(last));
        conversation.follow(thread);
        conversation
    }

    /// Où en est cet appareil, après avoir lu, écrit ou envoyé.
    pub(crate) fn follow(&mut self, thread: &Thread) {
        self.seq = thread.seq;
        self.waiting = thread.outbox.iter().any(Waiting::is_pending);
        let kept_here = u32::try_from(thread.scheduled().count()).unwrap_or(u32::MAX);
        self.scheduled = self.deposited.saturating_add(kept_here);
        self.lasts = thread.timer().unwrap_or(self.settled_lasts);
        let waiting = thread.unsent().rev().find_map(Waiting::shown);
        self.last = waiting.or_else(|| self.last_sent.clone());
        if let Some(last) = &mut self.last {
            thread.apply_changes(last);
        }
    }

    /// Rouverte sans réseau : ce que l'appareil a gardé est plus récent que la liste.
    pub(crate) fn recall(&mut self, last: Option<&Message>, thread: &Thread) {
        if last.is_some() {
            self.last_sent = last.cloned();
            self.follow(thread);
        }
    }

    /// Cet appareil a reçu tout ce que le serveur a annoncé.
    pub(crate) fn is_up_to_date(&self) -> bool {
        self.seq >= self.last_seq
    }

    /// Il y a quelque chose à lire ou à envoyer.
    pub(crate) fn needs_attention(&self) -> bool {
        self.last_seq != self.seq || self.waiting
    }

    /// Ceux dont les appareils ont leur place dans cette discussion.
    pub(crate) fn people(&self, state: &DeviceState) -> [Person; 2] {
        [
            Person { account: state.account_id, identity_key: state.identity_key },
            Person { account: self.friend, identity_key: self.identity_key },
        ]
    }

    /// Une nouvelle amie d'abord, puis la discussion la plus récente. Ce qui
    /// attend de partir n'a pas encore d'heure : il vient d'être écrit.
    pub(crate) fn rank(&self) -> (i64, &str) {
        // Le dernier message a pu disparaître : sa place reste.
        let rank = match (&self.last, self.active_at) {
            (None, None) => i64::MIN,
            (Some(last), _) if last.at.is_none() => i64::MIN + 1,
            (last, active_at) => {
                -last.as_ref().and_then(|last| last.at).max(active_at).unwrap_or(0)
            }
        };
        (rank, self.shown_name())
    }

    pub(crate) fn card(&self) -> Card {
        let Self { name, identity_key, history_key, .. } = self;
        Card { name: name.clone(), identity_key: *identity_key, history_key: *history_key }
    }

    fn shown_name(&self) -> &str {
        self.nickname.as_ref().unwrap_or(&self.name)
    }
}

/// 12 groupes de 5 chiffres, 6 par personne. Des chiffres, pour ne jamais
/// ressembler au code de secours.
fn verification_code(one: (&AccountId, &Card), other: (&AccountId, &Card)) -> String {
    let (first, second) = if one.0 < other.0 { (one, other) } else { (other, one) };
    let groups: Vec<_> = [first, second].into_iter().flat_map(half).collect();
    groups.join(" ")
}

fn half((account, card): (&AccountId, &Card)) -> [String; 6] {
    let hash = Sha256::new()
        .chain_update(b"messagerie/v1/verification-code")
        .chain_update(account.as_bytes())
        .chain_update(card.identity_key)
        .chain_update(card.history_key)
        .finalize();
    std::array::from_fn(|group| {
        let bytes = &hash[5 * group..5 * (group + 1)];
        let number = bytes.iter().fold(0_u64, |number, byte| number << 8 | u64::from(*byte));
        format!("{:05}", number % 100_000)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(identity: u8, history: u8) -> Card {
        Card { name: String::new(), identity_key: [identity; 32], history_key: [history; 32] }
    }

    #[test]
    fn the_verification_code_depends_on_every_key() {
        let [lea, zoe, max] = ["K7Q4-9MTX", "2345-6789", "2345-678A"].map(|id| id.parse().unwrap());
        let code = verification_code((&lea, &card(1, 2)), (&zoe, &card(3, 4)));
        // Calculé à part, en Python.
        let expected = "51126 58206 01618 97290 28600 70002 76481 20239 23154 40016 15091 28310";
        assert_eq!(code, expected);
        assert_eq!(verification_code((&zoe, &card(3, 4)), (&lea, &card(1, 2))), expected);
        for (mine, theirs) in [
            ((&lea, &card(9, 2)), (&zoe, &card(3, 4))),
            ((&lea, &card(1, 9)), (&zoe, &card(3, 4))),
            ((&lea, &card(1, 2)), (&zoe, &card(9, 4))),
            ((&lea, &card(1, 2)), (&zoe, &card(3, 9))),
            ((&lea, &card(1, 2)), (&max, &card(3, 4))),
        ] {
            assert_ne!(verification_code(mine, theirs), expected);
        }
    }
}
