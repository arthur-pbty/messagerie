//! Copies des messages, scellées pour un compte : c'est son historique.
//!
//! Tous les appareils d'un compte trouvent la même paire de clés. HPKE en mode
//! Auth prouve aussi qui a écrit : le serveur ne peut rien inventer.

use hpke_rs::{
    Hpke, HpkeKeyPair, HpkePublicKey, Mode,
    hpke_types::{AeadAlgorithm, KdfAlgorithm, KemAlgorithm},
};
use hpke_rs_rust_crypto::HpkeRustCrypto;
use messagerie_proto::{AccountId, ConversationId, MessageId};
use zeroize::Zeroizing;

use crate::key::Key;

const HISTORY: &str = "messagerie/v1/account/history";
/// Longueur de la clé éphémère, placée au début de chaque copie.
const EPHEMERAL_LENGTH: usize = 32;

pub(crate) struct HistoryKeys(HpkeKeyPair);

impl HistoryKeys {
    pub(crate) fn derive(account_key: &[u8]) -> Self {
        let seed = Key::derive(account_key, HISTORY);
        Self(hpke().derive_key_pair(seed.as_bytes()).expect("32 octets donnent toujours une clé"))
    }

    pub(crate) fn public(&self) -> [u8; 32] {
        self.0.public_key().as_slice().try_into().expect("une clé X25519 fait 32 octets")
    }
}

/// Une app trafiquée peut annoncer une clé avec laquelle rien ne se scelle.
pub(crate) fn is_usable(public: &[u8; 32]) -> bool {
    let from = HistoryKeys::derive(b"");
    let (to, from) = (HpkePublicKey::from(&public[..]), Some(from.0.private_key()));
    hpke().seal(&to, Place::Message.context(), b"", b"", None, None, from).is_ok()
}

/// Une réaction ou un signal d'appel ne peuvent pas passer pour un message, ni
/// l'inverse.
#[derive(Clone, Copy)]
pub(crate) enum Place {
    Message,
    Reaction,
    Call,
}

impl Place {
    fn context(self) -> &'static [u8] {
        match self {
            Self::Message => b"messagerie/v1/message/copy",
            Self::Reaction => b"messagerie/v1/reaction/copy",
            Self::Call => b"messagerie/v1/call/signal",
        }
    }
}

/// À quoi appartient une copie. Mise ailleurs, elle ne s'ouvre pas.
#[derive(Clone, Copy)]
pub(crate) struct Label {
    pub(crate) place: Place,
    pub(crate) conversation: ConversationId,
    pub(crate) message: MessageId,
    pub(crate) from: AccountId,
    pub(crate) to: AccountId,
}

impl Label {
    fn to_bytes(self) -> Vec<u8> {
        let Self { place: _, conversation, message, from, to } = self;
        [&conversation.as_bytes()[..], message.as_bytes(), from.as_bytes(), to.as_bytes()].concat()
    }
}

/// `None` si la clé du destinataire est inutilisable.
pub(crate) fn seal_copy(
    from: &HistoryKeys,
    to: &[u8; 32],
    label: &Label,
    content: &[u8],
) -> Option<Vec<u8>> {
    let (to, from) = (HpkePublicKey::from(&to[..]), Some(from.0.private_key()));
    let (ephemeral, sealed) = hpke()
        .seal(&to, label.place.context(), &label.to_bytes(), content, None, None, from)
        .ok()?;
    Some([ephemeral, sealed].concat())
}

/// `None` si rien ne prouve que `from` a écrit cette copie pour `to`.
pub(crate) fn open_copy(
    to: &HistoryKeys,
    from: &[u8; 32],
    label: &Label,
    sealed: &[u8],
) -> Option<Zeroizing<Vec<u8>>> {
    let (ephemeral, sealed) = sealed.split_at_checked(EPHEMERAL_LENGTH)?;
    let (to, from) = (to.0.private_key(), Some(&HpkePublicKey::from(&from[..])));
    hpke()
        .open(ephemeral, to, label.place.context(), &label.to_bytes(), sealed, None, None, from)
        .map(Zeroizing::new)
        .ok()
}

fn hpke() -> Hpke<HpkeRustCrypto> {
    Hpke::new(
        Mode::Auth,
        KemAlgorithm::DhKem25519,
        KdfAlgorithm::HkdfSha256,
        AeadAlgorithm::ChaCha20Poly1305,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;

    fn label() -> Label {
        let [from, to] = ["K7Q4-9MTX", "2345-6789"].map(|id| id.parse().unwrap());
        Label {
            place: Place::Message,
            conversation: ConversationId::between(&from, &to),
            message: MessageId::random(),
            from,
            to,
        }
    }

    #[test]
    fn a_text_survives_sealing() {
        let (lea, zoe, label) = (HistoryKeys::derive(b"lea"), HistoryKeys::derive(b"zoe"), label());
        let content = Content::text("À demain 👋", None).unwrap();
        let sealed = seal_copy(&lea, &zoe.public(), &label, &content.to_bytes()).unwrap();
        let opened = open_copy(&zoe, &lea.public(), &label, &sealed).unwrap();
        assert!(Content::from_bytes(&opened) == Some(content));
    }

    // Chacun reçoit aussi une copie de ce qu'il écrit.
    #[test]
    fn a_copy_for_oneself_opens() {
        let (lea, label) = (HistoryKeys::derive(b"lea"), label());
        let sealed = seal_copy(&lea, &lea.public(), &label, b"oui").unwrap();
        assert_eq!(open_copy(&lea, &lea.public(), &label, &sealed).unwrap().as_slice(), b"oui");
    }

    #[test]
    fn length_is_hidden() {
        let (lea, zoe, label) = (HistoryKeys::derive(b"lea"), HistoryKeys::derive(b"zoe"), label());
        let [short, long] = ["oui", "non merci"].map(|text| {
            let content = Content::text(text, None).unwrap().to_bytes();
            seal_copy(&lea, &zoe.public(), &label, &content).unwrap().len()
        });
        assert_eq!(short, long);
    }

    #[test]
    fn a_copy_only_opens_where_it_belongs() {
        let [lea, zoe, max] = [&b"lea"[..], b"zoe", b"max"].map(HistoryKeys::derive);
        let sealed = seal_copy(&lea, &zoe.public(), &label(), b"oui").unwrap();
        assert!(open_copy(&zoe, &lea.public(), &label(), &sealed).is_none(), "autre message");

        let label = label();
        let sealed = seal_copy(&lea, &zoe.public(), &label, b"oui").unwrap();
        assert!(open_copy(&zoe, &lea.public(), &label, &sealed).is_some());
        assert!(open_copy(&max, &lea.public(), &label, &sealed).is_none(), "autre destinataire");
        assert!(open_copy(&zoe, &max.public(), &label, &sealed).is_none(), "autre expéditeur");

        let stranger = "2345-678A".parse().unwrap();
        for moved in [
            Label { conversation: ConversationId::between(&label.from, &stranger), ..label },
            Label { from: stranger, ..label },
            Label { place: Place::Reaction, ..label },
            Label { to: stranger, ..label },
        ] {
            assert!(open_copy(&zoe, &lea.public(), &moved, &sealed).is_none());
        }
        for position in 0..sealed.len() {
            let mut damaged = sealed.clone();
            damaged[position] ^= 1;
            assert!(open_copy(&zoe, &lea.public(), &label, &damaged).is_none(), "octet {position}");
        }
        for length in 0..sealed.len() {
            assert!(open_copy(&zoe, &lea.public(), &label, &sealed[..length]).is_none());
        }
    }

    // Une app trafiquée peut annoncer n'importe quelle clé.
    #[test]
    fn a_useless_key_is_refused() {
        let lea = HistoryKeys::derive(b"lea");
        let mut one = [0; 32];
        one[0] = 1;
        for useless in [[0; 32], one] {
            assert!(seal_copy(&lea, &useless, &label(), b"oui").is_none());
            assert!(!is_usable(&useless));
        }
        assert!(is_usable(&lea.public()));
    }

    // La changer rendrait tout l'historique illisible.
    #[test]
    fn history_keys_never_change() {
        let account_key: [u8; 32] = std::array::from_fn(|index| index as u8);
        let public = HistoryKeys::derive(&account_key).public();
        let hex: String = public.iter().map(|byte| format!("{byte:02x}")).collect();
        // Calculé à part, avec Python et OpenSSL.
        assert_eq!(hex, "c1fc050a96d1b02b9f5b59cda33ea8149d3d4b77ff9c8e7d1515d3f2114a9716");
    }
}
