//! Tous les textes de l'app. Les mêmes que ceux du site, dans web/src/lib/messages.ts, sauf
//! ceux qui parlent de l'ordinateur.

use messagerie_app::{Content, FileKind, Message, Outcome};

use crate::{dates, names};

pub const APP_NAME: &str = "Messagerie";
pub const BACK: &str = "Retour";
pub const COPY: &str = "Copier";
pub const COPIED: &str = "Copié";
pub const COPY_FAILED: &str = "Pas copié, réessaie";
pub const PASTE: &str = "Coller";
pub const PASSWORD_SHOW: &str = "Afficher";
pub const PASSWORD_SHOW_NAME: &str = "Afficher le mot de passe";
pub const PASSWORD_HIDE: &str = "Masquer";
pub const PASSWORD_HIDE_NAME: &str = "Masquer le mot de passe";
pub const OPENING: &str = "Ouverture…";
pub const UNSAVED: &str =
    "Cet ordinateur n'a plus de place. Libères-en, sinon l'app oubliera ton compte en se fermant.";
pub const OFFLINE: &str = "Pas de connexion";
pub const RETRY: &str = "Réessayer";
pub const CANCEL: &str = "Annuler";
pub const NEXT: &str = "Continuer";
pub const START_OVER: &str = "Repartir à neuf";
pub const START_OVER_TITLE: &str = "Effacer l'app de cet ordinateur\u{A0}?";
pub const START_OVER_TEXT: &str = "Tes discussions restent sur le serveur, mais les messages pas encore partis seront perdus. Pour revenir, il te faudra ton ID et ton mot de passe.";
pub const START_OVER_ACTION: &str = "Tout effacer";
pub const UNAVAILABLE_TITLE: &str = "L'app n'a pas pu démarrer";
pub const UNAVAILABLE_ADVICE: &str = "Il manque peut-être de la place sur ton ordinateur, ou ton trousseau de clés est resté fermé. Vérifie, puis réessaie.";
pub const UNREADABLE_ADVICE: &str = "Cet ordinateur n'arrive pas à lire ce que l'app y garde. Réessaie. Si ça continue, tu peux repartir à neuf.";

pub const WELCOME_TITLE: &str = "Parle à tes proches, et à eux seuls";
pub const WELCOME_INTRO: &str = "Seule la personne à qui tu écris peut lire tes messages. Même celle qui gère le serveur ne peut pas les ouvrir.";
pub const WELCOME_SIGN_UP: &str = "Créer un compte";
pub const WELCOME_LOGIN: &str = "J'ai déjà un compte";

pub const SIGN_UP_TITLE: &str = "Créer ton compte";
pub const SIGN_UP_NAME: &str = "Ton nom";
pub const SIGN_UP_NAME_HINT: &str =
    "Tes amis le verront. Plusieurs personnes peuvent avoir le même.";
pub const PASSWORD: &str = "Mot de passe";
pub const PASSWORD_HINT: &str = "10 caractères au moins. Quelques mots à la suite suffisent.";
pub const SIGN_UP_SUBMIT: &str = "Créer mon compte";
pub const SIGN_UP_BUSY: &str = "Création du compte…";

pub const SAVE_CODE_TITLE: &str = "Note ton ID et ton code de secours";
pub const YOUR_ID: &str = "Ton ID";
pub const ID_USE: &str = "Avec ton mot de passe, il te connecte sur un autre appareil.";
pub const YOUR_CODE: &str = "Ton code de secours";
pub const CODE_USE: &str = "Si tu oublies ton mot de passe, il te permet d'en choisir un nouveau.";
pub const SAVE_CODE_COPY: &str = "Copier les deux";
pub const SAVE_CODE_WARNING: &str = "Si tu perds ton mot de passe et ce code, ton compte est perdu. Personne ne peut le récupérer, pas même la personne qui gère le serveur.";
pub const SAVE_CODE_CONFIRM: &str = "J'ai noté mon ID et mon code de secours";

pub const LOGIN_TITLE: &str = "Se connecter";
pub const LOGIN_ID_HINT: &str = "8 caractères, comme K7Q4-9MTX.";
pub const LOGIN_SUBMIT: &str = "Se connecter";
pub const LOGIN_BUSY: &str = "Connexion…";
pub const LOGIN_FORGOTTEN: &str = "Mot de passe oublié\u{A0}?";

pub const RECOVER_TITLE_FORGOTTEN: &str = "Choisir un nouveau mot de passe";
pub const RECOVER_TITLE_CHANGE: &str = "Changer de mot de passe";
pub const RECOVER_INTRO: &str = "Il te faut le code de secours noté à la création du compte. Il restera valable après. Tes autres appareils seront déconnectés.";
pub const RECOVER_CODE_HINT: &str = "24 caractères, par groupes de 4.";
pub const RECOVER_PASSWORD: &str = "Nouveau mot de passe";
pub const RECOVER_SUBMIT: &str = "Changer mon mot de passe";
pub const CHANGING: &str = "Changement en cours…";
pub const RECOVER_DONE: &str =
    "Ton mot de passe est changé, et tes autres appareils sont déconnectés.";

pub const ACCOUNT: &str = "Mon compte";
pub const ACCOUNT_DEVICES: &str = "Tes appareils";
pub const ACCOUNT_CURRENT: &str = "Cet appareil";
pub const ACCOUNT_UNKNOWN_DEVICE: &str = "Appareil inconnu";
pub const ACCOUNT_UNVERIFIED: &str =
    "Tu n'as pas ajouté cet appareil. Déconnecte-le et change ton mot de passe.";
pub const ACCOUNT_DISCONNECT: &str = "Déconnecter";
pub const ACCOUNT_SECRETS: &str = "Mot de passe et code de secours";
pub const ACCOUNT_RENEW_CODE: &str = "Refaire mon code de secours";
pub const ACCOUNT_DELETE: &str = "Supprimer mon compte";
pub const ACCOUNT_LOGOUT: &str = "Se déconnecter";
pub const ACCOUNT_LOGOUT_TITLE: &str = "Se déconnecter de cet appareil\u{A0}?";
pub const ACCOUNT_STAY: &str = "Rester connecté";
pub const RECOVERY_IN_DOUBT: &str = "Le changement de code de secours a été coupé\u{A0}: l'ancien ne marche peut-être plus. Refais-en un maintenant.";
pub const RENEW_TITLE: &str = "Refaire ton code de secours";
pub const RENEW_INTRO: &str = "Ton ancien code de secours ne marchera plus.";
pub const RENEW_SUBMIT: &str = "Faire un nouveau code";
pub const DELETE_TITLE: &str = "Supprimer ton compte";
pub const DELETE_WARNING: &str = "Ton compte, tes discussions et ta liste d'amis seront effacés pour toujours. Tes amis garderont les messages que tu leur as envoyés.";
pub const DELETE_BUSY: &str = "Suppression en cours…";
pub const DELETE_DONE: &str = "Ton compte est supprimé.";

pub const CONVERSATIONS: &str = "Discussions";
pub const CONVERSATIONS_EMPTY: &str =
    "Il n'y a encore personne ici. Ajoute quelqu'un pour commencer à discuter.";
pub const CONVERSATIONS_LOADING: &str = "On cherche tes discussions…";
pub const CONVERSATIONS_CHOOSE: &str = "Choisis une discussion.";
pub const CONVERSATIONS_REFUSED: &str = "Message pas envoyé";
pub const ADD: &str = "Ajouter un ami";
pub const ME: &str = "Toi";
pub const CARD: &str = "Fiche";
pub const MESSAGES: &str = "Messages";
pub const CONVERSATION_EMPTY: &str = "Vous êtes amis. Écris le premier message.";
pub const DOWN: &str = "Revenir en bas";
pub const ARRIVED: &str = "Nouveau message";
pub const WRITE: &str = "Ton message";
pub const SEND: &str = "Envoyer";
pub const SAVING: &str = "Enregistrement…";
pub const TYPING: &str = "Écrit…";
pub const READ: &str = "Lu";
pub const WAITING: &str = "Partira dès que la connexion revient";
pub const REFUSED: &str = "Pas envoyé\u{A0}: vous n'êtes plus amis.";
pub const LOST_FILE: &str = "Ce fichier n'est plus sur le serveur. Envoie-le de nouveau.";
pub const DISCARD: &str = "Effacer";
pub const REMOVED: &str =
    "Vous n'êtes plus amis. Tu peux relire la discussion, mais plus y écrire.";
pub const DELETED_ACCOUNT: &str =
    "Ce compte n'existe plus. Tu peux relire la discussion, mais plus y écrire.";
pub const MESSAGE_EDITED: &str = "modifié";
pub const MESSAGE_VANISHING: &str = "éphémère";
pub const TODAY: &str = "Aujourd'hui";
pub const YESTERDAY_TITLE: &str = "Hier";
pub const YESTERDAY: &str = "hier";

pub const ADD_USE: &str =
    "Envoie ce lien à une seule personne. Il marche une fois, pendant 10 minutes.";
pub const ADD_BUSY: &str = "Création du lien…";
pub const ADD_LINK: &str = "Ton lien";
pub const ADD_COPY: &str = "Copier le lien";
pub const ADD_SCAN: &str = "Si la personne est à côté de toi, elle peut scanner ce code.";
pub const ADD_QR: &str = "QR code du lien";
pub const ADD_EXPIRED: &str = "Ce lien a expiré.";
pub const ADD_AGAIN: &str = "Créer un autre lien";
pub const RECEIVED_TITLE: &str = "Tu as reçu un lien\u{A0}?";
pub const RECEIVED: &str = "Le lien de ton ami";
pub const RECEIVED_OPEN: &str = "Ouvrir le lien";
pub const RECEIVED_WRONG: &str =
    "Ce n'est pas un lien d'ami. Copie tout le message que ton ami t'a envoyé, et colle-le ici.";

pub const INVITED_OPENING: &str = "Ouverture du lien…";
pub const INVITED_SIGN_UP_FIRST: &str = "Crée ton compte et vous serez amis.";
pub const INVITED_ACCEPT: &str = "Accepter";
pub const INVITED_ACCEPTING: &str = "Ajout en cours…";
pub const INVITED_REFUSE: &str = "Refuser";
pub const INVITED_FAILED: &str = "Le lien n'a pas pu s'ouvrir";

pub const FRIEND_NAME: &str = "Son nom";
pub const FRIEND_ID: &str = "Son ID";
pub const FRIEND_NICKNAME: &str = "Surnom";
pub const FRIEND_NICKNAME_HINT: &str = "Il remplace son nom, et toi seul le vois.";
pub const FRIEND_SAVE: &str = "Enregistrer";
pub const FRIEND_CODE: &str = "Code de vérification";
pub const FRIEND_REMOVE_ACTION: &str = "Retirer";
pub const FRIEND_ERASE: &str = "Supprimer la discussion";
pub const FRIEND_ERASE_TEXT: &str = "Elle disparaîtra de tous tes appareils.";
pub const FRIEND_ERASE_ACTION: &str = "Supprimer";

pub const ERROR_CREDENTIALS_LOGIN: &str =
    "ID ou mot de passe incorrect. L'ID n'est pas ton nom\u{A0}: il ressemble à K7Q4-9MTX.";
pub const ERROR_CREDENTIALS_RECOVER: &str = "ID ou code de secours incorrect.";
pub const ERROR_CREDENTIALS_PASSWORD: &str = "Mot de passe incorrect.";
pub const ERROR_SESSION_REVOKED: &str =
    "Cet appareil a été déconnecté. Reconnecte-toi pour continuer.";
pub const ERROR_ALREADY_FRIENDS: &str = "Vous êtes déjà amis.";
pub const ERROR_OTHER: &str = "Quelque chose n'a pas marché. Ferme l'app et réessaie.";

/// Ce que veut dire « mauvais mot de passe » dépend de ce qu'on demandait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Login,
    Recovery,
    Password,
    Other,
}

/// La phrase à montrer pour une erreur du noyau.
pub fn error(code: &str, asked: Asked) -> &'static str {
    match code {
        "invalid_name" => "Écris un nom de 1 à 40 caractères.",
        "password_too_short" => {
            "Il faut 10 caractères au moins. Quelques mots à la suite suffisent."
        }
        "password_too_long" => "Il faut 256 caractères au plus.",
        "password_too_common" => {
            "Ce mot de passe est trop facile à deviner. Quelques mots à la suite, que toi seul choisirais, c'est bien mieux."
        }
        "password_only_name" => {
            "Ton nom ne peut pas servir de mot de passe\u{A0}: tes amis le connaissent."
        }
        "invalid_account_id" => {
            "Ça ne ressemble pas à un ID. Ton ID a 8 caractères, comme K7Q4-9MTX. Tu le trouves dans l'app sur un autre appareil, ou là où tu as noté ton code de secours."
        }
        "invalid_recovery_code" => {
            "Ce code n'est pas complet, ou un caractère est faux. Il en a 24, sans la lettre O ni le chiffre 0."
        }
        "invalid_message" => "Un message fait de 1 à 4 000 caractères.",
        "expired_invitation" => {
            "Ce lien ne marche plus\u{A0}: il a déjà servi, ou ses 10 minutes sont passées. Demande un nouveau lien à la personne qui te l'a envoyé."
        }
        "own_invitation" => "C'est ton propre lien. Envoie-le à la personne que tu veux ajouter.",
        "already_friends" => ERROR_ALREADY_FRIENDS,
        "not_friends" => "Vous n'êtes plus amis.",
        "invalid_credentials" => match asked {
            Asked::Recovery => ERROR_CREDENTIALS_RECOVER,
            Asked::Password => ERROR_CREDENTIALS_PASSWORD,
            Asked::Login | Asked::Other => ERROR_CREDENTIALS_LOGIN,
        },
        "session_revoked" => ERROR_SESSION_REVOKED,
        "expired" => "Ça a pris trop de temps. Réessaie.",
        "rate_limited" => "Trop d'essais. Attends quelques minutes et réessaie.",
        "network" => "Pas de connexion au serveur. Vérifie ta connexion et réessaie.",
        "server" => "Le serveur a un problème. Réessaie dans quelques minutes.",
        "storage" => "Cet ordinateur n'a plus de place. Libères-en et réessaie.",
        _ => ERROR_OTHER,
    }
}

pub fn save_code_to_copy(id: &str, code: &str) -> String {
    format!("Messagerie\nID\u{A0}: {id}\nCode de secours\u{A0}: {code}")
}

pub fn account_logout_reminder(id: &str) -> String {
    format!("Pour revenir, il te faudra ton ID, {id}, et ton mot de passe.")
}

/// « Léa : Salut »
pub fn said(who: &str, what: &str) -> String {
    format!("{who}\u{A0}: {what}")
}

pub fn unread(count: u32) -> String {
    if count < 2 { format!("{count} message non lu") } else { format!("{count} messages non lus") }
}

pub fn invited_title(name: &str) -> String {
    format!("{name} t'invite à discuter.")
}

pub fn invited_id(name: &str, id: &str) -> String {
    format!("L'ID de {name}\u{A0}: {id}")
}

pub fn invited_too_late(name: &str) -> String {
    format!(
        "Ton compte est prêt, mais le lien de {name} n'était plus valable. Demande-lui un nouveau lien."
    )
}

pub fn friend_code_use(name: &str) -> String {
    format!(
        "Compare ces chiffres avec ceux de {name}, côte à côte ou de vive voix. S'ils sont identiques, personne ne s'est glissé entre vous."
    )
}

pub fn friend_remove(name: &str) -> String {
    format!("Retirer {name}")
}

pub fn friend_remove_title(name: &str) -> String {
    format!("Retirer {name}\u{A0}?")
}

pub fn friend_remove_text(name: &str) -> String {
    format!(
        "La discussion disparaîtra de tous tes appareils. {name} gardera la sienne, mais ne pourra plus t'écrire."
    )
}

pub fn friend_erase_title(name: &str) -> String {
    format!("Supprimer la discussion avec {name}\u{A0}?")
}

/// Un message en une ligne, pour l'annoncer.
pub fn summary(message: &Message) -> String {
    match &message.content {
        Content::Text => message.text.clone(),
        Content::File { file } => {
            let told = match file.kind {
                FileKind::Image { .. } => "Photo".to_owned(),
                FileKind::Video { .. } => "Vidéo".to_owned(),
                FileKind::Voice { .. } => "Message vocal".to_owned(),
                FileKind::Other => names::shown(&file.name),
            };
            if message.text.is_empty() { told } else { said(&told, &message.text) }
        }
        Content::Call { video, outcome } => call(*video, *outcome, message.from_me),
        Content::Timer { lasts: Some(lasts) } => {
            said("Messages éphémères", &dates::duration(*lasts))
        }
        Content::Timer { lasts: None } => "Messages éphémères désactivés".to_owned(),
        Content::Deleted => "Message supprimé".to_owned(),
        Content::Unreadable => "Ce message est illisible.".to_owned(),
        Content::Unknown => "Ce message demande une version plus récente de l'app.".to_owned(),
    }
}

/// « Appel, 12 min ». Celui qui a appelé n'apprend pas qu'on a refusé.
fn call(video: bool, outcome: Outcome, from_me: bool) -> String {
    let told = match (outcome, from_me, video) {
        (Outcome::Answered { seconds }, _, _) => {
            let kind = if video { "Visio" } else { "Appel" };
            return format!("{kind}, {}", dates::length(seconds));
        }
        (_, true, _) => "Pas de réponse",
        (Outcome::Declined, _, true) => "Visio refusée",
        (Outcome::Declined, _, false) => "Appel refusé",
        (Outcome::Missed, _, true) => "Visio manquée",
        (Outcome::Missed, _, false) => "Appel manqué",
    };
    told.to_owned()
}

/// « 1 heure », « 3 heures ». « mois » ne change pas.
pub(crate) fn count(count: i64, word: &str, space: char) -> String {
    let plural = if count < 2 || word.ends_with('s') { "" } else { "s" };
    format!("{count}{space}{word}{plural}")
}
