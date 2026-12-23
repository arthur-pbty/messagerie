//! Liens d'ami : un secret que le serveur ne voit jamais, et les cartes qu'il scelle.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_proto::{AccountId, InvitationId, api::ReceivedCard};
use qrcodegen::{QrCode, QrCodeEcc};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::{
    DeviceState,
    contact::Card,
    key::Key,
    sealed::{open, open_value, seal, seal_value},
};

const ID: &str = "messagerie/v1/invitation/id";
const SECRET: &str = "messagerie/v1/invitation/secret";
/// Assez pour le nom le plus long : la taille d'une carte ne dit rien.
const LENGTH: usize = 320;

/// Un lien à donner à une seule personne.
pub struct Invitation {
    /// 22 caractères, à placer après `#ami/` : un navigateur n'envoie jamais
    /// cette partie de l'adresse au serveur.
    pub secret: String,
    /// En secondes.
    pub expires_in: i64,
}

/// Un lien reçu, à accepter ou à refuser.
pub struct Invited {
    pub secret: String,
    pub account_id: AccountId,
    pub name: String,
}

/// Qui a fait la carte. Le serveur ne peut pas renvoyer à quelqu'un la sienne.
#[derive(Clone, Copy)]
pub(crate) enum Role {
    Inviter,
    Invitee,
}

impl Role {
    fn context(self) -> &'static str {
        match self {
            Self::Inviter => "messagerie/v1/invitation/inviter",
            Self::Invitee => "messagerie/v1/invitation/invitee",
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(transparent)]
pub(crate) struct Secret(#[serde(with = "serde_bytes")] [u8; 16]);

impl Secret {
    pub(crate) fn random() -> Self {
        let mut secret = Self([0; 16]);
        OsRng.fill_bytes(&mut secret.0);
        secret
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        URL_SAFE_NO_PAD.decode(text).ok()?.try_into().ok().map(Self)
    }

    pub(crate) fn reveal(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }

    /// Ce que le serveur connaît du lien. Il n'en déduit pas le secret.
    pub(crate) fn invitation_id(&self) -> InvitationId {
        let id = Key::derive(&self.0, ID);
        InvitationId::from_bytes(std::array::from_fn(|index| id.as_bytes()[index]))
    }

    /// L'ID du compte est lié à la carte : elle ne s'ouvre pas pour un autre.
    pub(crate) fn seal_card(&self, role: Role, account: &AccountId, card: &Card) -> Vec<u8> {
        seal_value(&self.0, role.context(), account, card, LENGTH)
    }

    pub(crate) fn open_card(&self, role: Role, account: &AccountId, sealed: &[u8]) -> Option<Card> {
        let card: Card = open_value(&self.0, role.context(), account, sealed).ok()?;
        card.is_valid().then_some(card)
    }

    /// Pour les autres appareils du compte, qui liront peut-être la réponse.
    pub(crate) fn seal(&self, state: &DeviceState) -> Vec<u8> {
        seal(state.account_key(), SECRET, &state.account_id, &self.0)
    }

    fn open(state: &DeviceState, sealed: &[u8]) -> Option<Self> {
        let secret = open(state.account_key(), SECRET, &state.account_id, sealed).ok()?;
        secret.as_slice().try_into().ok().map(Self)
    }
}

/// La carte de la personne qui a accepté un de nos liens. `None` si rien ne
/// prouve que c'est bien celle de `friend`.
pub(crate) fn open_received(
    state: &DeviceState,
    friend: &AccountId,
    received: &ReceivedCard,
) -> Option<Card> {
    let secret = Secret::open(state, &received.sealed_secret.0)?;
    secret.open_card(Role::Invitee, friend, &received.card.0)
}

/// Un lien ouvert, gardé jusqu'à ce que la personne l'accepte ou le refuse.
#[derive(Serialize, Deserialize)]
pub(crate) struct Pending {
    pub(crate) secret: Secret,
    pub(crate) from: AccountId,
    pub(crate) card: Card,
}

impl Pending {
    pub(crate) fn shown(&self) -> Invited {
        let Self { secret, from, card } = self;
        Invited { secret: secret.reveal(), account_id: *from, name: card.name.clone() }
    }
}

/// Le QR code d'un lien, ligne par ligne : `true` pour un carré noir. À entourer
/// de quatre carrés blancs.
pub fn qr(link: &str) -> Vec<Vec<bool>> {
    let code = QrCode::encode_text(link, QrCodeEcc::Medium).expect("un lien est court");
    let side = 0..code.size();
    side.clone().map(|y| side.clone().map(|x| code.get_module(x, y)).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contact::tests::state;

    #[test]
    fn a_secret_survives_the_trip() {
        let secret = Secret::random();
        let text = secret.reveal();
        assert_eq!(text.len(), 22);
        assert!(Secret::parse(&text).unwrap().0 == secret.0);
        assert_ne!(text, Secret::random().reveal());
        assert_ne!(secret.invitation_id().as_bytes(), &secret.0);
        assert_eq!(secret.invitation_id(), Secret::parse(&text).unwrap().invitation_id());
        for damaged in ["", &text[1..], &format!("{text}A"), &format!("{}!", &text[1..])] {
            assert!(Secret::parse(damaged).is_none(), "{damaged}");
        }
    }

    #[test]
    fn a_card_only_opens_where_it_belongs() {
        let (lea, zoe) = (state("K7Q4-9MTX", "Léa"), state("2345-6789", "Zoé"));
        let (secret, card) = (Secret::random(), Card::of(&zoe));
        let sealed = secret.seal_card(Role::Invitee, &zoe.account_id, &card);
        let open = |secret: &Secret, role, state: &DeviceState| {
            secret.open_card(role, &state.account_id, &sealed)
        };
        assert!(open(&secret, Role::Invitee, &zoe) == Some(card));
        assert!(open(&Secret::random(), Role::Invitee, &zoe).is_none(), "autre lien");
        assert!(open(&secret, Role::Inviter, &zoe).is_none(), "autre rôle");
        assert!(open(&secret, Role::Invitee, &lea).is_none(), "autre compte");

        let longest = Card { name: "\u{1f33b}".repeat(40), ..Card::of(&zoe) };
        let longest = secret.seal_card(Role::Invitee, &zoe.account_id, &longest);
        assert_eq!(longest.len(), sealed.len());
        let empty = Card { name: String::new(), ..Card::of(&zoe) };
        let empty = secret.seal_card(Role::Invitee, &zoe.account_id, &empty);
        assert!(secret.open_card(Role::Invitee, &zoe.account_id, &empty).is_none());
    }

    #[test]
    fn a_link_fits_in_a_qr_code() {
        let code = qr("https://messagerie.example/#ami/AAECAwQFBgcICQoLDA0ODw");
        let side = code.len();
        assert!(code.iter().all(|line| line.len() == side));
        // Les trois grands repères des coins, et aucun dans le quatrième.
        let mark = |top: usize, left: usize| {
            (0..7).all(|y| {
                (0..7).all(|x| {
                    let ring = usize::min(usize::min(x, 6 - x), usize::min(y, 6 - y));
                    code[top + y][left + x] == (ring != 1)
                })
            })
        };
        let corners = [(0, 0), (0, side - 7), (side - 7, 0), (side - 7, side - 7)];
        assert_eq!(corners.map(|(top, left)| mark(top, left)), [true, true, true, false]);
    }
}
