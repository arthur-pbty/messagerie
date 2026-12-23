//! Une discussion avec un ami, telle que les interfaces la montrent.

use messagerie_proto::{
    AccountId, ConversationId,
    api::{ListedConversation, Status},
};
use sha2::{Digest, Sha256};

use crate::{
    DeviceState,
    contact::{Card, Contact},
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
    /// Le même chez l'ami si personne ne s'est glissé entre nous.
    pub verification_code: String,
    identity_key: [u8; 32],
    history_key: [u8; 32],
}

impl Conversation {
    pub(crate) fn new(state: &DeviceState, listed: &ListedConversation, contact: Contact) -> Self {
        let me = (&state.account_id, &Card::of(state));
        let verification_code = verification_code(me, (&listed.friend, &contact.card));
        let Contact { card: Card { name, identity_key, history_key }, nickname } = contact;
        Self {
            id: listed.id,
            friend: listed.friend,
            status: listed.status,
            name,
            nickname,
            unread: listed.unread,
            verification_code,
            identity_key,
            history_key,
        }
    }

    pub(crate) fn card(&self) -> Card {
        let Self { name, identity_key, history_key, .. } = self;
        Card { name: name.clone(), identity_key: *identity_key, history_key: *history_key }
    }

    pub(crate) fn shown_name(&self) -> &str {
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
