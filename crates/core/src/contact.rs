//! Ce qu'on sait d'un ami.

use messagerie_proto::AccountId;
use serde::{Deserialize, Serialize};

use crate::{
    DeviceState,
    history::{self, HistoryKeys},
    name,
    sealed::{open_value, seal_value},
};

/// Assez pour les deux noms les plus longs : la taille d'une fiche ne dit rien.
const LENGTH: usize = 512;

/// Ce que chacun donne à l'autre au moment de devenir amis.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Card {
    pub(crate) name: String,
    #[serde(with = "serde_bytes")]
    pub(crate) identity_key: [u8; 32],
    #[serde(with = "serde_bytes")]
    pub(crate) history_key: [u8; 32],
}

impl Card {
    /// La nôtre.
    pub(crate) fn of(state: &DeviceState) -> Self {
        Self {
            name: state.name.clone(),
            identity_key: state.identity_key,
            history_key: HistoryKeys::derive(state.account_key()).public(),
        }
    }

    /// Une app trafiquée peut envoyer un nom trompeur, ou une clé inutilisable.
    pub(crate) fn is_valid(&self) -> bool {
        name::check(&self.name) == Ok(&self.name) && history::is_usable(&self.history_key)
    }
}

/// Ce qu'un compte garde d'un ami, lisible par ses seuls appareils. Les clés de
/// l'ami y sont figées : le serveur ne peut plus en donner d'autres.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Contact {
    pub(crate) card: Card,
    pub(crate) nickname: Option<String>,
}

impl Contact {
    pub(crate) fn seal(&self, state: &DeviceState, friend: &AccountId) -> Vec<u8> {
        seal_value(state.account_key(), &context(friend), &state.account_id, self, LENGTH)
    }

    pub(crate) fn open(state: &DeviceState, friend: &AccountId, sealed: &[u8]) -> Option<Self> {
        open_value(state.account_key(), &context(friend), &state.account_id, sealed).ok()
    }
}

/// La fiche est liée à son ami : le serveur ne peut pas en échanger deux.
fn context(friend: &AccountId) -> String {
    format!("messagerie/v1/contact/{friend}")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{DeviceKeys, Vault};

    pub(crate) fn state(id: &str, name: &str) -> DeviceState {
        let (vault, device) = (Vault::generate(), DeviceKeys::generate());
        let account_id = id.parse().unwrap();
        DeviceState {
            account_id,
            name: name.to_owned(),
            identity_key: vault.identity_key(),
            unconfirmed_code: None,
            recovery_in_doubt: false,
            certificate: vault.certify(&account_id, &device),
            device,
            account_keys: vault.account_keys().to_vec(),
            token: String::new(),
        }
    }

    #[test]
    fn a_contact_only_opens_for_its_friend_and_its_owner() {
        let (lea, zoe) = (state("K7Q4-9MTX", "Léa"), state("2345-6789", "Zoé"));
        let contact = Contact { card: Card::of(&zoe), nickname: Some("Zouzou".to_owned()) };
        let sealed = contact.seal(&lea, &zoe.account_id);
        assert!(Contact::open(&lea, &zoe.account_id, &sealed) == Some(contact));
        assert!(Contact::open(&lea, &lea.account_id, &sealed).is_none());
        assert!(Contact::open(&zoe, &zoe.account_id, &sealed).is_none());
    }

    #[test]
    fn length_is_hidden() {
        let (lea, zoe) = (state("K7Q4-9MTX", "Léa"), state("2345-6789", "Zoé"));
        let short = Contact { card: Card::of(&zoe), nickname: None };
        let longest = "\u{1f33b}".repeat(40);
        let long = Contact {
            card: Card { name: longest.clone(), ..Card::of(&zoe) },
            nickname: Some(longest),
        };
        let [short, long] = [short, long].map(|contact| contact.seal(&lea, &zoe.account_id).len());
        assert_eq!(short, long);
    }

    #[test]
    fn a_deceptive_card_is_refused() {
        let card = Card::of(&state("2345-6789", "Zoé"));
        assert!(card.is_valid());
        for name in ["", " Zoé", "Zoé\u{202e}", &"é".repeat(41)] {
            assert!(!Card { name: name.to_owned(), ..card.clone() }.is_valid(), "{name:?}");
        }
        assert!(!Card { history_key: [0; 32], ..card }.is_valid());
    }
}
