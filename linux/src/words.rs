//! Tous les textes de l'app. Les mêmes que ceux du site, dans web/src/lib/messages.ts, sauf
//! ceux qui parlent de l'ordinateur.

use messagerie_app::{Content, FileKind, Message, Outcome};

use crate::{dates, names};

pub const APP_NAME: &str = "Messagerie";
pub const BACK: &str = "Retour";
pub const COPY: &str = "Copier";
pub const COPIED: &str = "Copié";
pub const COPY_FAILED: &str = "Pas copié, réessaie";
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
pub const INSTALL_TITLE: &str = "Installer Messagerie";
pub const INSTALL_TEXT: &str =
    "Elle ira dans le menu de tes applications. Aucun mot de passe ne te sera demandé.";
pub const INSTALL: &str = "Installer";
pub const INSTALL_NEWER_TITLE: &str = "Mettre à jour Messagerie";
pub const INSTALL_NEWER_TEXT: &str = "Cette version remplace la tienne. Tes messages restent.";
pub const INSTALL_NEWER: &str = "Mettre à jour";
pub const INSTALL_BUSY: &str = "Installation…";
pub const INSTALL_WITHOUT: &str = "Ouvrir sans installer";
pub const INSTALL_FAILED: &str =
    "L'app n'a pas pu s'installer. Vérifie qu'il reste de la place sur ton disque, puis réessaie.";

pub const INSTALL_STILL_OPEN: &str =
    "L'app est installée, mais l'ancienne est encore ouverte. Ferme-la, puis réessaie.";

pub const UPDATE_OFFER: &str = "Une nouvelle version de l'app est prête.";
pub const UPDATE_TAKE: &str = "Mettre à jour";
pub const UPDATE_FETCHING: &str = "Téléchargement de la nouvelle version…";
pub const UPDATE_INSTALLING: &str = "L'app va se fermer, puis se rouvrir.";

pub fn update_failed(code: &str) -> &'static str {
    match code {
        "invalid_file" => "La nouvelle version est arrivée abîmée. Réessaie dans quelques minutes.",
        "system" => {
            "La nouvelle version ne démarre pas sur cet ordinateur. Mets ton système à jour, puis réessaie."
        }
        _ => error(code, Asked::Other),
    }
}

pub const UNINSTALL: &str = "Désinstaller l'app";
pub const UNINSTALL_TITLE: &str = "Désinstaller Messagerie\u{A0}?";
pub const UNINSTALL_TEXT: &str =
    "Tes messages restent sur cet ordinateur, au cas où tu la réinstalles.";
pub const UNINSTALL_ERASE: &str = "Effacer aussi mes messages de cet ordinateur";
pub const UNINSTALL_ERASE_HINT: &str =
    "Pour revenir, il te faudra alors ton ID et ton mot de passe.";
pub const UNINSTALL_ACTION: &str = "Désinstaller";
/// Sous le nom de l'app, dans le menu du bureau.
pub const APP_ABOUT: &str = "Discuter et s'appeler entre amis et en famille";

pub const ARRIVAL_OPEN: &str = "Me connecter avec un QR code";
pub const ARRIVAL_TITLE: &str = "Connexion par QR code";
pub const ARRIVAL_FIRST: &str = "1. Ouvre Messagerie sur ton téléphone Android.";
pub const ARRIVAL_SECOND: &str =
    "2. Dans «\u{A0}Mon compte\u{A0}», touche «\u{A0}Connecter un appareil\u{A0}».";
pub const ARRIVAL_THIRD: &str = "3. Vise ce code avec sa caméra.";
pub const ARRIVAL_BUSY: &str = "Création du code…";
pub const ARRIVAL_QR: &str = "QR code de cet ordinateur";
pub const ARRIVAL_EXPIRED: &str = "Ce code a expiré.";
pub const ARRIVAL_AGAIN: &str = "Montrer un nouveau code";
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

pub const ACTIONS: &str = "Actions";
pub const OTHER_EMOJI: &str = "Autre emoji";
pub const REPLY: &str = "Répondre";
pub const EDIT: &str = "Modifier";
pub const DELETE: &str = "Supprimer";
pub const DELETE_MESSAGE_TITLE: &str = "Supprimer ce message\u{A0}?";
pub const FOR_ME: &str = "Pour moi";
pub const FOR_ALL: &str = "Pour tous";
pub const STOP_REPLYING: &str = "Ne plus répondre";
pub const EDITING: &str = "Modifier ton message";
pub const STOP_EDITING: &str = "Ne plus modifier";
pub const LOST_QUOTE: &str = "Message d'avant";
pub const SCHEDULE: &str = "Programmer";
pub const SCHEDULE_MESSAGE: &str = "Message";
pub const SCHEDULE_DAY: &str = "Jour";
pub const SCHEDULE_TIME: &str = "Heure";
pub const SCHEDULE_MINUTES: &str = "Minutes";
pub const SCHEDULE_NO_MESSAGE: &str = "Écris d'abord ton message.";
pub const PAST: &str = "Choisis une heure à venir.";
pub const TOO_FAR: &str = "Un an à l'avance, c'est le maximum.";
pub const SCHEDULE_TOO_MANY: &str = "Tu peux programmer 100 messages à la fois, pas plus.";
pub const SCHEDULED: &str = "Messages programmés";
pub const SCHEDULED_EMPTY: &str = "Aucun message programmé.";
pub const SEND_NOW: &str = "Envoyer maintenant";
pub const UNSCHEDULE_TITLE: &str = "Supprimer ce message programmé\u{A0}?";
pub const UNSCHEDULE_TEXT: &str = "Il ne partira pas.";
pub const KEEP: &str = "Garder";
pub const SCHEDULE_PENDING: &str = "Sera programmé au retour du réseau.";
pub const SCHEDULE_MISSED: &str = "N'est pas parti\u{A0}: vous n'étiez plus amis.";
pub const SCHEDULE_REFUSED: &str =
    "N'est pas programmé\u{A0}: tu en as déjà 100, c'est le maximum.";
pub const SENT: &str = "Envoyé.";
pub const MESSAGE_REMOVED: &str = "Supprimé.";
pub const TOO_LATE: &str = "Il vient de partir.";
pub const REMOVED_ELSEWHERE: &str = "Il a été supprimé depuis un autre appareil.";
pub const THIS_MORNING: &str = "Ce matin à 8:00";
pub const TONIGHT: &str = "Ce soir à 20:00";
pub const TOMORROW: &str = "Demain à 8:00";
pub const MONDAY: &str = "Lundi à 8:00";
pub const NEXT_MONDAY: &str = "Lundi prochain à 8:00";
pub const TIMER: &str = "Messages éphémères";
pub const NO_TIMER: &str = "Désactivés";
pub const APPLY: &str = "Appliquer";
pub const DONE: &str = "C'est fait.";
pub const NOTIFY: &str = "Notifications";
pub const NOTIFY_OFFER: &str =
    "Être prévenu quand un ami t'écrit, même si la fenêtre est fermée\u{A0}?";
pub const NOTIFY_HINT: &str = "Même si la fenêtre est fermée\u{A0}: l'app s'ouvre avec ta session et reste ouverte sans se montrer. Une notification dit qui t'écrit, jamais quoi.";
pub const NOTIFY_ON: &str = "Cet ordinateur te prévient des messages, même si la fenêtre est fermée\u{A0}: l'app reste alors ouverte sans se montrer.";
pub const NOTIFY_STARTED: &str = "Cet ordinateur te prévient maintenant des messages. Fermer la fenêtre laisse l'app ouverte\u{A0}: pour la quitter, va dans «\u{A0}Mon compte\u{A0}».";
pub const NOTIFY_TURN_ON: &str = "Me prévenir sur cet ordinateur";
pub const NOTIFY_LATER: &str = "Plus tard";
pub const NOTIFY_TURN_OFF: &str = "Ne plus me prévenir";
pub const OPEN: &str = "Ouvrir";
pub const QUIT: &str = "Quitter";
pub const QUIT_APP: &str = "Quitter l'app";

pub const PRIVACY: &str = "Confidentialité";
pub const PRESENCE: &str = "Montrer quand je lis et quand j'écris";
pub const PRESENCE_HINT: &str =
    "Si tu le désactives, tu ne verras plus non plus quand tes amis lisent et écrivent.";
pub const KEEP_MESSAGES: &str = "Garder mes messages";
pub const KEEP_FOREVER: &str = "Toujours";
pub const KEEP_HINT: &str = "Compté depuis que tu les as lus ou envoyés. Tes amis gardent les leurs. Un message pas encore lu ne disparaît jamais.";
pub const SHORTEN_TEXT: &str = "Ceux que tu as lus ou envoyés depuis plus longtemps disparaissent maintenant de tous tes appareils, avec leurs photos. Tu ne pourras pas les retrouver.";
pub const SHORTEN_ACTION: &str = "Effacer les anciens";
pub const ATTACH: &str = "Joindre";
pub const ATTACH_PICTURES: &str = "Photo ou vidéo";
pub const ATTACH_FILES: &str = "Fichier";
pub const DROP: &str = "Dépose pour joindre";
pub const CHOSEN_FILES: &str = "À envoyer";
pub const PREPARING: &str = "Préparation…";
pub const FILES_PREPARING: &str = "Tes fichiers se préparent encore. Attends un instant.";
pub const FILES_CHANGED: &str = "Rien n'est parti. Vérifie tes fichiers, puis recommence.";
pub const TOO_MANY_FILES: &str = "10 fichiers à la fois, pas plus.";
pub const FILE_UNREADABLE: &str =
    "Ce fichier ne peut pas être lu. Il a peut-être été déplacé, ou il est ouvert ailleurs.";
pub const FOLDER_REFUSED: &str = "Un dossier ne s'envoie pas. Choisis les fichiers qu'il contient.";
pub const FILE_PROGRESS: &str = "Transfert";
pub const FILE_OPEN: &str = "Ouvrir la photo";
pub const FILE_PLAY: &str = "Regarder la vidéo";
pub const DOWNLOAD: &str = "Télécharger";
pub const CLOSE: &str = "Fermer";
pub const SAVE: &str = "Enregistrer";
pub const SAVE_FAILED: &str =
    "L'enregistrement n'a pas marché. Il manque peut-être de la place sur ton ordinateur.";
pub const DAMAGED_FILE: &str = "Ce fichier est arrivé abîmé.";
pub const BROKEN_IMAGE: &str = "Ton ordinateur ne sait pas montrer cette image.";
pub const BROKEN_VIDEO: &str = "Ton ordinateur ne sait pas lire cette vidéo.";
pub const BROKEN_VOICE: &str = "Ton ordinateur ne sait pas lire ce message vocal.";
pub const SOUND_PLAY: &str = "Écouter";
pub const SOUND_PAUSE: &str = "Pause";
pub const SOUND_SEEK: &str = "Avancer";
pub const VOICE_RECORD: &str = "Message vocal";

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
        "message_gone" => "Ce message n'existe plus.",
        "file_too_large" => "Ce fichier est trop lourd. Le maximum est de 100 Mo.",
        "invalid_file" => "Ce fichier a changé pendant l'envoi. Choisis-le de nouveau.",
        "file_gone" => LOST_FILE,
        // Dits par l'app elle-même.
        "file_unreadable" => FILE_UNREADABLE,
        "files_preparing" => FILES_PREPARING,
        "files_changed" => FILES_CHANGED,
        "too_many_files" => TOO_MANY_FILES,
        "schedule_too_many" => SCHEDULE_TOO_MANY,
        "past" => PAST,
        "too_far" => TOO_FAR,
        "storage_full" => {
            "Tu n'as plus de place. Supprime des photos ou des fichiers pour tous, puis réessaie."
        }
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

pub const NEW_MESSAGE: &str = "Nouveau message";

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

/// Pourquoi un fichier reçu n'arrive pas.
pub fn not_received(code: &str) -> &'static str {
    if code == "invalid_file" { DAMAGED_FILE } else { error(code, Asked::Other) }
}

/// « 42 % »
pub fn percent(done: f32) -> String {
    format!("{}\u{A0}%", (done * 100.) as u8)
}

pub fn for_me_use(name: &str) -> String {
    format!("Pour moi\u{A0}: il disparaît de tous tes appareils. {name} garde le sien.")
}

pub fn for_all_use(name: &str) -> String {
    format!("Pour tous\u{A0}: il disparaît aussi chez {name}, qui a pu le lire avant.")
}

/// `None` : à notre propre message.
pub fn replying(friend: Option<&str>) -> String {
    friend.map_or_else(|| "Réponse à ton message".to_owned(), |name| format!("Réponse à {name}"))
}

pub fn in_reply_to(who: &str, what: &str) -> String {
    format!("En réponse à {}", said(who, what))
}

/// Qui a mis cet emoji. `friend` : son nom, s'il l'a mis.
pub fn reacted(emoji: &str, friend: Option<&str>, me: bool) -> String {
    match friend {
        Some(name) if me => said(emoji, &format!("{name} et toi")),
        Some(name) => said(emoji, name),
        None => said(emoji, "toi"),
    }
}

pub fn will_leave(moment: &str) -> String {
    format!("Partira {moment}")
}

pub fn schedule_for(moment: &str) -> String {
    format!("Programmer pour {moment}")
}

pub fn scheduled_to(name: &str) -> String {
    format!("Pour {name}")
}

pub fn scheduled_count(count: u32) -> String {
    if count < 2 {
        format!("{count} message programmé")
    } else {
        format!("{count} messages programmés")
    }
}

pub fn timer_hint(name: &str) -> String {
    format!(
        "Les prochains messages disparaîtront pour vous deux\u{A0}: les tiens après ce temps, ceux de {name} quand tu les auras lus depuis ce temps. {name} peut aussi changer ce réglage."
    )
}

pub fn vanishing(duration: &str) -> String {
    format!("Messages effacés {duration} après lecture")
}

pub fn shorten_title(duration: &str) -> String {
    format!("Garder tes messages {duration} seulement\u{A0}?")
}

pub fn storage_use(used: &str, limit: &str) -> String {
    format!("Tes photos et fichiers prennent {used} sur {limit}.")
}

pub fn remove_file(name: &str) -> String {
    format!("Retirer {name}")
}

pub fn unreadable_photo(name: &str) -> String {
    format!(
        "Ton ordinateur ne sait pas lire la photo {name}. Si tu l'envoies, elle partira telle quelle, avec le lieu où elle a été prise."
    )
}

pub fn save_named(name: &str, size: &str) -> String {
    format!("Enregistrer {name}, {size}")
}

pub fn saved_in(folder: &str) -> String {
    format!("Enregistré dans «\u{A0}{folder}\u{A0}».")
}

/// « 1,2 Mo »
pub fn size(bytes: i64) -> String {
    const KIB: f64 = 1_024.;
    let units = [(KIB * KIB * KIB, "Go"), (KIB * KIB, "Mo"), (KIB, "Ko")];
    // Juste en dessous, on lirait « 1 024 Ko ».
    let unit = units.into_iter().find(|(size, _)| bytes as f64 >= size * 0.9995);
    let Some((size, name)) = unit else { return count(bytes, "octet", '\u{A0}') };
    let value = bytes as f64 / size;
    let shown = if value < 10. { format!("{value:.1}") } else { format!("{value:.0}") };
    let shown = shown.trim_end_matches(".0").replace('.', ",");
    format!("{shown}\u{A0}{name}")
}

/// Un message en une ligne, pour le citer ou l'annoncer.
pub fn summary(message: &Message) -> String {
    match &message.content {
        Content::Text => message.text.clone(),
        Content::File { file } => {
            let told = match file.kind {
                FileKind::Image { .. } => "Photo".to_owned(),
                FileKind::Video { .. } => "Vidéo".to_owned(),
                FileKind::Voice { .. } => VOICE_RECORD.to_owned(),
                FileKind::Other => names::shown(&file.name),
            };
            if message.text.is_empty() { told } else { said(&told, &message.text) }
        }
        Content::Call { video, outcome } => call(*video, *outcome, message.from_me),
        Content::Timer { lasts: Some(lasts) } => said(TIMER, &dates::duration(*lasts)),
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
