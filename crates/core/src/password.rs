//! Mot de passe : règles, et preuve de connaissance sans jamais l'envoyer.

use std::collections::HashSet;

use messagerie_proto::{
    AccountId,
    opaque::{Suite, identifiers, login_parameters},
};
use opaque_ke::{
    ClientLogin, ClientLoginFinishParameters, ClientRegistration,
    ClientRegistrationFinishParameters, CredentialResponse, RegistrationResponse,
    argon2::{Algorithm, Argon2, Params, Version},
    errors::ProtocolError,
};
use rand::rngs::OsRng;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use zeroize::Zeroizing;

use crate::Error;

const SHORTEST: usize = 10;
const LONGEST: usize = 256;
const FEWEST_DIFFERENT: usize = 5;

/// Un mot par ligne, écrit comme le rend `plain`. Les lignes qui commencent par
/// `#` disent d'où vient la liste.
const COMMON: &str = include_str!("common-passwords.txt");

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WeakPassword {
    #[error("mot de passe trop court")]
    TooShort,
    #[error("mot de passe trop long")]
    TooLong,
    #[error("mot de passe trop facile à deviner")]
    TooCommon,
    #[error("mot de passe tiré du nom")]
    OnlyName,
}

/// Refuse les mots de passe qui seraient devinés en quelques essais.
pub fn check(password: &str, name: &str) -> Result<(), WeakPassword> {
    let password = normalize(password);
    let length = password.chars().count();
    if length < SHORTEST {
        return Err(WeakPassword::TooShort);
    }
    if is_too_long(&password) {
        return Err(WeakPassword::TooLong);
    }

    let word = plain(&password);
    if !word.is_empty() && word == plain(name) {
        return Err(WeakPassword::OnlyName);
    }
    let different: HashSet<char> = password.chars().collect();
    if is_common(&word) || different.len() < FEWEST_DIFFERENT {
        return Err(WeakPassword::TooCommon);
    }
    Ok(())
}

fn is_common(word: &str) -> bool {
    ["", "messagerie"].contains(&word) || COMMON.lines().any(|common| common == word)
}

/// Ce qui reste d'un mot de passe sans les détails qu'on ajoute pour le rendre
/// acceptable : majuscules, accents, chiffres et ponctuation autour.
fn plain(text: &str) -> Zeroizing<String> {
    let mut plain = Zeroizing::new(String::with_capacity(LARGEST_GROWTH * text.len()));
    let letters = text.chars().flat_map(char::to_lowercase).nfd();
    plain.extend(letters.filter(|&letter| !is_combining_mark(letter)));
    let around = |c: char| c.is_ascii_digit() || c.is_ascii_punctuation() || c == ' ';
    let end = plain.trim_end_matches(around).len();
    plain.truncate(end);
    let start = end - plain.trim_start_matches(around).len();
    plain.drain(..start);
    plain
}

/// Clé que seul le bon mot de passe permet de retrouver. Le serveur ne la voit jamais.
pub(crate) type ExportKey = Zeroizing<Vec<u8>>;

/// Choix d'un mot de passe, à la création du compte ou à sa récupération.
pub(crate) struct Registering {
    state: ClientRegistration<Suite>,
    password: Zeroizing<String>,
}

impl Registering {
    pub(crate) fn start(password: &str) -> Result<(Self, Vec<u8>), Error> {
        let password = normalize(password);
        if is_too_long(&password) {
            return Err(WeakPassword::TooLong.into());
        }
        let started = ClientRegistration::start(&mut OsRng, password.as_bytes())
            .expect("256 caractères tiennent dans la limite d'OPAQUE");
        let request = started.message.serialize().to_vec();
        Ok((Self { state: started.state, password }, request))
    }

    pub(crate) fn finish(
        self,
        account: &AccountId,
        response: &[u8],
    ) -> Result<(Vec<u8>, ExportKey), Error> {
        let response = RegistrationResponse::deserialize(response)?;
        let stretching = stretching();
        let parameters =
            ClientRegistrationFinishParameters::new(identifiers(account), Some(&stretching));
        let finished =
            self.state.finish(&mut OsRng, self.password.as_bytes(), response, parameters)?;
        Ok((finished.message.serialize().to_vec(), Zeroizing::new(finished.export_key.to_vec())))
    }
}

/// Connexion avec un mot de passe déjà choisi.
pub(crate) struct LoggingIn {
    state: ClientLogin<Suite>,
    password: Zeroizing<String>,
}

impl LoggingIn {
    pub(crate) fn start(password: &str) -> Result<(Self, Vec<u8>), Error> {
        let password = normalize(password);
        if is_too_long(&password) {
            return Err(Error::InvalidCredentials);
        }
        let started = ClientLogin::start(&mut OsRng, password.as_bytes())
            .expect("256 caractères tiennent dans la limite d'OPAQUE");
        let request = started.message.serialize().to_vec();
        Ok((Self { state: started.state, password }, request))
    }

    pub(crate) fn finish(
        self,
        account: &AccountId,
        response: &[u8],
    ) -> Result<(Vec<u8>, ExportKey), Error> {
        let response = CredentialResponse::deserialize(response)?;
        let stretching = stretching();
        let shared = login_parameters(account);
        let parameters =
            ClientLoginFinishParameters::new(shared.context, shared.identifiers, Some(&stretching));
        let finished =
            self.state.finish(&mut OsRng, self.password.as_bytes(), response, parameters)?;
        Ok((finished.message.serialize().to_vec(), Zeroizing::new(finished.export_key.to_vec())))
    }
}

impl From<ProtocolError> for Error {
    fn from(error: ProtocolError) -> Self {
        match error {
            ProtocolError::InvalidLoginError => Self::InvalidCredentials,
            _ => Self::Server,
        }
    }
}

/// Deuxième réglage conseillé par la RFC 9106, avec un seul fil car un
/// navigateur n'en offre pas plus : 64 Mio, 3 passes.
fn stretching() -> Argon2<'static> {
    let parameters = Params::new(64 * 1024, 3, 1, None).expect("réglage valide");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, parameters)
}

/// Au-delà, aucun compte n'a pu être créé avec ce mot de passe.
fn is_too_long(password: &str) -> bool {
    password.chars().count() > LONGEST
}

/// Même texte, mêmes octets, quel que soit le clavier : le profil OpaqueString
/// (RFC 8265), et ce que les téléphones changent sans le dire.
///
/// Y toucher plus tard rendrait faux des mots de passe déjà choisis.
fn normalize(text: &str) -> Zeroizing<String> {
    let mut normalized = String::with_capacity(LARGEST_GROWTH * text.len());
    normalized.extend(text.trim().chars().flat_map(as_typed).nfc());
    Zeroizing::new(normalized)
}

/// NFC peut tripler la taille d'un texte. En réservant d'avance, il n'en reste
/// pas de copie ailleurs dans la mémoire.
const LARGEST_GROWTH: usize = 3;

/// Les touches frappées, d'après ce que le clavier en a fait.
fn as_typed(character: char) -> impl Iterator<Item = char> {
    let (key, count) = match character {
        '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}' => {
            (' ', 1)
        }
        '‘' | '’' | '‚' | '‛' | 'ʼ' => ('\'', 1),
        '“' | '”' | '„' | '‟' | '«' | '»' => ('"', 1),
        '–' => ('-', 1),
        '—' => ('-', 2),
        '…' => ('.', 3),
        unchanged => (unchanged, 1),
    };
    std::iter::repeat_n(key, count)
}

#[cfg(test)]
mod tests {
    use messagerie_proto::opaque::login_parameters;
    use opaque_ke::{
        CredentialFinalization, CredentialRequest, RegistrationRequest, RegistrationUpload,
        ServerLogin, ServerRegistration, ServerSetup,
    };

    use super::{WeakPassword::*, *};

    fn account() -> AccountId {
        "K7Q4-9MTX".parse().unwrap()
    }

    /// Un vrai serveur OPAQUE, avec un seul compte.
    struct Server {
        setup: ServerSetup<Suite>,
        record: Option<ServerRegistration<Suite>>,
    }

    impl Server {
        fn register(password: &str) -> (Self, ExportKey) {
            let setup = ServerSetup::new(&mut OsRng);
            let (client, request) = Registering::start(password).unwrap();
            let request = RegistrationRequest::deserialize(&request).unwrap();
            let response =
                ServerRegistration::start(&setup, request, account().as_bytes()).unwrap().message;
            let (upload, export_key) = client.finish(&account(), &response.serialize()).unwrap();
            let upload = RegistrationUpload::deserialize(&upload).unwrap();
            (Self { setup, record: Some(ServerRegistration::finish(upload)) }, export_key)
        }

        fn login(&self, password: &str) -> Result<ExportKey, Error> {
            let (client, request) = LoggingIn::start(password)?;
            let started = ServerLogin::start(
                &mut OsRng,
                &self.setup,
                self.record.clone(),
                CredentialRequest::deserialize(&request).unwrap(),
                account().as_bytes(),
                login_parameters(&account()),
            )
            .unwrap();
            let (proof, export_key) = client.finish(&account(), &started.message.serialize())?;
            let proof = CredentialFinalization::deserialize(&proof).unwrap();
            started.state.finish(proof, login_parameters(&account())).expect("preuve acceptée");
            Ok(export_key)
        }
    }

    #[test]
    fn weak_passwords_are_refused() {
        for (password, expected) in [
            ("court", TooShort),
            ("0612345678", TooCommon),
            ("Motdepasse2026!", TooCommon),
            ("aaaaaaaaaaaa", TooCommon),
            ("Margaux2010!", OnlyName),
        ] {
            assert_eq!(check(password, "Margaux"), Err(expected), "{password}");
        }
        assert_eq!(check(&"x1y2z3".repeat(50), "Léa"), Err(TooLong));
        assert_eq!(check("trois chats dorment", "Léa"), Ok(()));
    }

    #[test]
    fn common_french_passwords_are_refused() {
        for common in
            ["qsdfghjklm", "Marseille13", "Camille2012!", "2012-Maëlle-34", "Messagerie26"]
        {
            assert_eq!(check(common, "Zoé"), Err(TooCommon), "{common}");
        }
        for name in ["Zoe2010!!!", "2010zoé2010", "**ZOÉ** 2010"] {
            assert_eq!(check(name, "Zoé"), Err(OnlyName), "{name}");
        }
        assert_eq!(check("zoé2010!!!", "ZOE 1"), Err(OnlyName), "dans l'autre sens aussi");
        for good in ["trois chats dorment", "quatre chiens courent", "marseille-lyon-nice"] {
            assert_eq!(check(good, "Zoé"), Ok(()), "{good}");
        }
        assert_eq!(check("0612345678", "2010"), Err(TooCommon), "un nom sans lettres");
    }

    // Un mot écrit autrement dans la liste ne serait jamais reconnu.
    #[test]
    fn the_list_is_written_the_way_passwords_are_compared() {
        let words: Vec<_> = COMMON.lines().filter(|line| !line.starts_with('#')).collect();
        assert!(words.len() > 3_000, "{}", words.len());
        assert!(words.is_sorted_by(|a, b| a < b), "triés, sans doublon");
        for word in words {
            assert_eq!(*plain(word), *word);
        }
    }

    #[test]
    fn length_counts_characters_not_bytes() {
        assert_eq!(check("éàùçêîôûë", ""), Err(TooShort), "9 caractères, 18 octets");
        assert_eq!(check("éàùçêîôûëï", ""), Ok(()), "10 caractères");
    }

    #[test]
    fn login_gives_back_the_same_export_key() {
        let (server, registered) = Server::register("trois chats dorment");
        assert_eq!(server.login("trois chats dorment").unwrap(), registered);
        assert_eq!(registered.len(), 64);
    }

    #[test]
    fn wrong_password_is_invalid_credentials() {
        let (server, _) = Server::register("trois chats dorment");
        assert_eq!(server.login("trois chats dorment.").unwrap_err(), Error::InvalidCredentials);
    }

    // Un même texte peut être codé de deux façons selon le système. Et sur Mac,
    // Option+Espace tape une espace insécable sans que ça se voie.
    #[test]
    fn accents_typed_on_another_system_still_work() {
        let (server, _) = Server::register("cre\u{300}me bru\u{302}le\u{301}e");
        assert!(server.login("crème brûlée").is_ok());
        assert!(server.login("crème\u{a0}brûlée").is_ok());
        assert_eq!(server.login("creme brulee").unwrap_err(), Error::InvalidCredentials);
    }

    // Selon le champ, un téléphone remplace les apostrophes, les guillemets et
    // les tirets sans prévenir, et ajoute une espace après un mot suggéré.
    #[test]
    fn what_a_phone_changes_by_itself_still_works() {
        let (server, _) = Server::register("j'aime \"mon chat\" -- roux...");
        for typed in [
            "j\u{2019}aime \u{201c}mon chat\u{201d} \u{2014} roux\u{2026}",
            "j\u{2018}aime \u{ab}mon chat\u{bb} \u{2014} roux...",
            " j'aime \"mon chat\" -- roux... ",
        ] {
            assert!(server.login(typed).is_ok(), "{typed}");
        }
        let (server, _) = Server::register("j\u{2019}aime mon chat ");
        assert!(server.login("j'aime mon chat").is_ok());
        assert_eq!(server.login("J'aime mon chat").unwrap_err(), Error::InvalidCredentials);
        assert_eq!(check("  abcdefg   ", ""), Err(TooShort), "les espaces autour ne comptent pas");
    }

    #[test]
    fn unknown_account_is_invalid_credentials() {
        let (server, _) = Server::register("trois chats dorment");
        let stranger = Server { record: None, ..server };
        assert_eq!(stranger.login("trois chats dorment").unwrap_err(), Error::InvalidCredentials);
    }

    // Un document entier collé par erreur dans le champ.
    #[test]
    fn a_pasted_document_is_just_a_wrong_password() {
        let document = "Compte rendu de la réunion. ".repeat(5_000);
        assert_eq!(LoggingIn::start(&document).err(), Some(Error::InvalidCredentials));
        assert_eq!(Registering::start(&document).err(), Some(TooLong.into()));
    }

    #[test]
    fn garbled_answers_blame_the_server() {
        let (client, _) = LoggingIn::start("trois chats dorment").unwrap();
        assert_eq!(client.finish(&account(), b"n'importe quoi").unwrap_err(), Error::Server);
        let (client, _) = Registering::start("trois chats dorment").unwrap();
        assert_eq!(client.finish(&account(), b"n'importe quoi").unwrap_err(), Error::Server);
    }
}
