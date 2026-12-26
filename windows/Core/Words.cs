using System.Globalization;
using Messagerie.Native;

namespace Messagerie;

/// <summary>Ce que veut dire « mauvais mot de passe » dépend de ce qu'on demandait.</summary>
public enum Asked
{
    Login,
    Recovery,
    Password,
    Other,
}

/// <summary>
/// Tous les textes de l'app. Les mêmes que ceux du site, dans web/src/lib/messages.ts, sauf
/// ceux qui parlent de l'ordinateur.
/// </summary>
public static class Words
{
    public static string AppName => "Messagerie";
    public static string Back => "Retour";
    public static string Copy => "Copier";
    public static string Copied => "Copié";
    public static string CopyFailed => "Pas copié, réessaie";
    public static string Paste => "Coller";
    public static string PasswordShow => "Afficher";
    public static string PasswordShowName => "Afficher le mot de passe";
    public static string PasswordHide => "Masquer";
    public static string PasswordHideName => "Masquer le mot de passe";
    public static string Opening => "Ouverture…";
    public static string Unsaved => "Cet ordinateur n'a plus de place. Libères-en, sinon l'app oubliera ton compte en se fermant.";
    public static string Offline => "Pas de connexion";
    public static string Retry => "Réessayer";
    public static string Cancel => "Annuler";
    public static string Next => "Continuer";
    public static string StartOver => "Repartir à neuf";
    public static string StartOverTitle => "Effacer l'app de cet ordinateur\u00A0?";
    public static string StartOverText => "Tes discussions restent sur le serveur, mais les messages pas encore partis seront perdus. Pour revenir, il te faudra ton ID et ton mot de passe.";
    public static string StartOverAction => "Tout effacer";
    public static string UnavailableTitle => "L'app n'a pas pu démarrer";
    public static string UnavailableAdvice => "Il manque peut-être de la place sur ton ordinateur, ou ton antivirus bloque l'app. Vérifie, puis réessaie.";
    public static string UnreadableAdvice => "Cet ordinateur n'arrive pas à lire ce que l'app y garde. Réessaie. Si ça continue, tu peux repartir à neuf.";

    public static string WelcomeTitle => "Parle à tes proches, et à eux seuls";
    public static string WelcomeIntro => "Seule la personne à qui tu écris peut lire tes messages. Même celle qui gère le serveur ne peut pas les ouvrir.";
    public static string WelcomeSignUp => "Créer un compte";
    public static string WelcomeLogin => "J'ai déjà un compte";

    public static string SignUpTitle => "Créer ton compte";
    public static string SignUpName => "Ton nom";
    public static string SignUpNameHint => "Tes amis le verront. Plusieurs personnes peuvent avoir le même.";
    public static string Password => "Mot de passe";
    public static string PasswordHint => "10 caractères au moins. Quelques mots à la suite suffisent.";
    public static string SignUpSubmit => "Créer mon compte";
    public static string SignUpBusy => "Création du compte…";

    public static string SaveCodeTitle => "Note ton ID et ton code de secours";
    public static string YourId => "Ton ID";
    public static string IdUse => "Avec ton mot de passe, il te connecte sur un autre appareil.";
    public static string YourCode => "Ton code de secours";
    public static string CodeUse => "Si tu oublies ton mot de passe, il te permet d'en choisir un nouveau.";
    public static string SaveCodeCopy => "Copier les deux";
    public static string SaveCodeWarning => "Si tu perds ton mot de passe et ce code, ton compte est perdu. Personne ne peut le récupérer, pas même la personne qui gère le serveur.";
    public static string SaveCodeConfirm => "J'ai noté mon ID et mon code de secours";

    public static string SaveCodeToCopy(string id, string code) => $"Messagerie\nID\u00A0: {id}\nCode de secours\u00A0: {code}";

    public static string LoginTitle => "Se connecter";
    public static string LoginIdHint => "8 caractères, comme K7Q4-9MTX.";
    public static string LoginSubmit => "Se connecter";
    public static string LoginBusy => "Connexion…";
    public static string LoginForgotten => "Mot de passe oublié\u00A0?";

    // Se connecter en montrant un QR code à son téléphone.
    public static string ArrivalOpen => "Me connecter avec un QR code";
    public static string ArrivalTitle => "Te connecter avec un QR code";
    public static string ArrivalFirst => "1. Ouvre Messagerie sur ton téléphone Android déjà connecté.";
    public static string ArrivalSecond => "2. Dans «\u00A0Mon compte\u00A0», touche «\u00A0Connecter un appareil\u00A0».";
    public static string ArrivalThird => "3. Vise ce code avec sa caméra.";
    public static string ArrivalBusy => "Création du code…";
    public static string ArrivalQr => "QR code de cet ordinateur";
    public static string ArrivalExpired => "Ce code a expiré.";
    public static string ArrivalAgain => "Montrer un nouveau code";


    public static string RecoverTitleForgotten => "Choisir un nouveau mot de passe";
    public static string RecoverTitleChange => "Changer de mot de passe";
    public static string RecoverIntro => "Il te faut le code de secours noté à la création du compte. Il restera valable après. Tes autres appareils seront déconnectés.";
    public static string RecoverCodeHint => "24 caractères, par groupes de 4.";
    public static string RecoverPassword => "Nouveau mot de passe";
    public static string RecoverSubmit => "Changer mon mot de passe";
    public static string Changing => "Changement en cours…";
    public static string RecoverDone => "Ton mot de passe est changé, et tes autres appareils sont déconnectés.";

    public static string Account => "Mon compte";
    public static string AccountDevices => "Tes appareils";
    public static string AccountCurrent => "Cet appareil";
    public static string AccountUnknownDevice => "Appareil inconnu";
    public static string AccountUnverified => "Tu n'as pas ajouté cet appareil. Déconnecte-le et change ton mot de passe.";
    public static string AccountDisconnect => "Déconnecter";
    public static string AccountSecrets => "Mot de passe et code de secours";
    public static string AccountRenewCode => "Refaire mon code de secours";
    public static string AccountDelete => "Supprimer mon compte";
    public static string AccountLogout => "Se déconnecter";
    public static string AccountLogoutTitle => "Se déconnecter de cet appareil\u00A0?";
    public static string AccountStay => "Rester connecté";
    public static string RecoveryInDoubt => "Le changement de code de secours a été coupé\u00A0: l'ancien ne marche peut-être plus. Refais-en un maintenant.";
    public static string RenewTitle => "Refaire ton code de secours";
    public static string RenewIntro => "Ton ancien code de secours ne marchera plus.";
    public static string RenewSubmit => "Faire un nouveau code";
    public static string DeleteTitle => "Supprimer ton compte";
    public static string DeleteWarning => "Ton compte, tes discussions et ta liste d'amis seront effacés pour toujours. Tes amis garderont les messages que tu leur as envoyés.";
    public static string DeleteBusy => "Suppression en cours…";
    public static string DeleteDone => "Ton compte est supprimé.";

    public static string AccountLogoutReminder(string id) => $"Pour revenir, il te faudra ton ID, {id}, et ton mot de passe.";

    public static string Conversations => "Discussions";
    public static string ConversationsEmpty => "Il n'y a encore personne ici. Ajoute quelqu'un pour commencer à discuter.";
    public static string ConversationsLoading => "On cherche tes discussions…";
    public static string ConversationsChoose => "Choisis une discussion.";
    public static string ConversationsRefused => "Message pas envoyé";
    public static string Add => "Ajouter un ami";
    public static string Me => "Toi";
    public static string Card => "Fiche";
    public static string Messages => "Messages";
    public static string ConversationEmpty => "Vous êtes amis. Écris le premier message.";
    public static string Down => "Revenir en bas";
    public static string Arrived => "Nouveau message";
    public static string Write => "Ton message";
    public static string Send => "Envoyer";
    public static string Saving => "Enregistrement…";
    public static string Typing => "Écrit…";
    public static string Read => "Lu";
    public static string Waiting => "Partira dès que la connexion revient";
    public static string Refused => "Pas envoyé\u00A0: vous n'êtes plus amis.";
    public static string LostFile => "Ce fichier n'est plus sur le serveur. Envoie-le de nouveau.";
    public static string Discard => "Effacer";
    public static string Removed => "Vous n'êtes plus amis. Tu peux relire la discussion, mais plus y écrire.";
    public static string DeletedAccount => "Ce compte n'existe plus. Tu peux relire la discussion, mais plus y écrire.";
    public static string MessageEdited => "modifié";
    public static string MessageVanishing => "éphémère";
    public static string Today => "Aujourd'hui";
    public static string YesterdayTitle => "Hier";
    public static string Yesterday => "hier";

    /// <summary>« Léa : Salut »</summary>
    public static string Said(string who, string what) => $"{who}\u00A0: {what}";

    public static string NewMessage => "Nouveau message";

    public static string Unread(uint count) => count < 2 ? $"{count} message non lu" : $"{count} messages non lus";

    public static string Actions => "Actions";
    public static string OtherEmoji => "Autre emoji";
    public static string Emoji => "Un emoji de ton clavier";
    public static string EmojiHint => "Pour ouvrir le choix, appuie sur la touche Windows et le point.";
    public static string NotEmoji => "Il faut un emoji, et un seul.";
    public static string Reply => "Répondre";
    public static string Edit => "Modifier";
    public static string Delete => "Supprimer";
    public static string DeleteMessageTitle => "Supprimer ce message\u00A0?";
    public static string ForMe => "Pour moi";
    public static string ForAll => "Pour tous";
    public static string StopReplying => "Ne plus répondre";
    public static string Editing => "Modifier ton message";
    public static string StopEditing => "Ne plus modifier";
    public static string LostQuote => "Message d'avant";

    public static string ForMeUse(string name) => $"Pour moi\u00A0: il disparaît de tous tes appareils. {name} garde le sien.";

    public static string ForAllUse(string name) => $"Pour tous\u00A0: il disparaît aussi chez {name}, qui a pu le lire avant.";

    public static string Replying(string? friend) => friend == null ? "Réponse à ton message" : $"Réponse à {friend}";

    public static string InReplyTo(string who, string what) => $"En réponse à {Said(who, what)}";

    /// <summary>« 👍 : Léa et toi »</summary>
    public static string Reacted(string emoji, bool friend, bool me, string name) =>
        Said(emoji, friend && me ? $"{name} et toi" : me ? "toi" : name);

    public static string Schedule => "Programmer";
    public static string ScheduleMessage => "Message";
    public static string ScheduleDay => "Jour";
    public static string ScheduleTime => "Heure";
    public static string ScheduleNoMessage => "Écris d'abord ton message.";
    public static string Past => "Choisis une heure à venir.";
    public static string TooFar => "Un an à l'avance, c'est le maximum.";
    public static string ScheduleTooMany => "Tu peux programmer 100 messages à la fois, pas plus.";
    public static string Scheduled => "Messages programmés";
    public static string ScheduledEmpty => "Aucun message programmé.";
    public static string SendNow => "Envoyer maintenant";
    public static string UnscheduleTitle => "Supprimer ce message programmé\u00A0?";
    public static string UnscheduleText => "Il ne partira pas.";
    public static string Keep => "Garder";
    public static string SchedulePending => "Sera programmé au retour du réseau.";
    public static string ScheduleMissed => "N'est pas parti\u00A0: vous n'étiez plus amis.";
    public static string ScheduleRefused => "N'est pas programmé\u00A0: tu en as déjà 100, c'est le maximum.";
    public static string Sent => "Envoyé.";
    public static string MessageRemoved => "Supprimé.";
    public static string TooLate => "Il vient de partir.";
    public static string RemovedElsewhere => "Il a été supprimé depuis un autre appareil.";
    public static string ThisMorning => "Ce matin à 8:00";
    public static string Tonight => "Ce soir à 20:00";
    public static string Tomorrow => "Demain à 8:00";
    public static string Monday => "Lundi à 8:00";
    public static string NextMonday => "Lundi prochain à 8:00";

    public static string WillLeave(string moment) => $"Partira {moment}";

    public static string ScheduleFor(string moment) => $"Programmer pour {moment}";

    public static string ScheduledTo(string name) => $"Pour {name}";

    public static string ScheduledCount(int count) => count < 2 ? $"{count} message programmé" : $"{count} messages programmés";

    public static string Timer => "Messages éphémères";
    public static string NoTimer => "Désactivés";
    public static string Apply => "Appliquer";
    public static string Done => "C'est fait.";

    public static string TimerHint(string name) =>
        $"Les prochains messages disparaîtront pour vous deux\u00A0: les tiens après ce temps, ceux de {name} quand tu les auras lus depuis ce temps. {name} peut aussi changer ce réglage.";

    public static string Vanishing(string duration) => $"Messages effacés {duration} après lecture";

    public static string Notify => "Notifications";
    public static string NotifyOffer => "Être prévenu quand un ami t'écrit ou t'appelle, même si la fenêtre est fermée\u00A0?";
    public static string NotifyHint => "Même si la fenêtre est fermée\u00A0: l'app s'ouvre avec Windows et reste à côté de l'heure. Une notification dit qui t'écrit, jamais quoi.";
    public static string NotifyOn => "Cet ordinateur te prévient des messages et des appels, même si la fenêtre est fermée. L'app reste alors à côté de l'heure\u00A0: un clic droit sur son icône permet de la quitter.";
    public static string NotifyBlocked => "Windows bloque les notifications de l'app. Pour en recevoir, autorise-les dans ses réglages.";
    public static string NotifyTurnOn => "Me prévenir sur cet ordinateur";
    public static string NotifyLater => "Plus tard";
    public static string NotifyTurnOff => "Ne plus me prévenir";
    public static string NotifySettings => "Ouvrir les réglages";
    public static string Open => "Ouvrir";
    public static string Quit => "Quitter";

    public static string Privacy => "Confidentialité";
    public static string Presence => "Montrer quand je lis et quand j'écris";
    public static string PresenceHint => "Si tu le désactives, tu ne verras plus non plus quand tes amis lisent et écrivent.";
    public static string KeepMessages => "Garder mes messages";
    public static string KeepForever => "Toujours";
    public static string KeepHint => "Compté depuis que tu les as lus ou envoyés. Tes amis gardent les leurs. Un message pas encore lu ne disparaît jamais.";
    public static string ShortenText => "Ceux que tu as lus ou envoyés depuis plus longtemps disparaissent maintenant de tous tes appareils, avec leurs photos. Tu ne pourras pas les retrouver.";
    public static string ShortenAction => "Effacer les anciens";

    public static string ShortenTitle(string duration) => $"Garder tes messages {duration} seulement\u00A0?";

    public static string StorageUse(string used, string limit) => $"Tes photos et fichiers prennent {used} sur {limit}.";

    public static string Attach => "Joindre";
    public static string AttachPictures => "Photo ou vidéo";
    public static string AttachFiles => "Fichier";
    public static string Drop => "Dépose pour joindre";
    public static string ChosenFiles => "À envoyer";
    public static string Preparing => "Préparation…";
    public static string FilesPreparing => "Tes fichiers se préparent encore. Attends un instant.";
    public static string FilesChanged => "Rien n'est parti. Vérifie tes fichiers, puis recommence.";
    public static string TooManyFiles => "10 fichiers à la fois, pas plus.";
    public static string FileUnreadable => "Ce fichier ne peut pas être lu. Il a peut-être été déplacé, ou il est ouvert ailleurs.";
    public static string FolderRefused => "Un dossier ne s'envoie pas. Choisis les fichiers qu'il contient.";
    public static string FileProgress => "Transfert";
    public static string FileOpen => "Ouvrir la photo";
    public static string FilePlay => "Regarder la vidéo";
    public static string Download => "Télécharger";
    public static string Close => "Fermer";
    public static string Save => "Enregistrer";
    public static string SaveFailed => "L'enregistrement n'a pas marché. Il manque peut-être de la place sur ton ordinateur.";
    public static string DamagedFile => "Ce fichier est arrivé abîmé.";
    public static string BrokenImage => "Ton ordinateur ne sait pas montrer cette image.";
    public static string BrokenVideo => "Ton ordinateur ne sait pas lire cette vidéo.";
    public static string BrokenVoice => "Ton ordinateur ne sait pas lire ce message vocal.";

    public static string RemoveFile(string name) => $"Retirer {name}";

    public static string UnreadablePhoto(string name) =>
        $"Ton ordinateur ne sait pas lire la photo {name}. Si tu l'envoies, elle partira telle quelle, avec le lieu où elle a été prise.";

    public static string SaveNamed(string name, string size) => $"Enregistrer {name}, {size}";

    public static string SavedIn(string folder) => $"Enregistré dans «\u00A0{folder}\u00A0».";

    public static string SoundPlay => "Écouter";
    public static string SoundPause => "Pause";
    public static string SoundSeek => "Avancer";
    public static string VoiceRecord => "Message vocal";
    public static string VoiceRecording => "Enregistrement";
    public static string VoiceStopped => "L'enregistrement s'est arrêté. Tu peux l'envoyer.";
    public static string MicrophoneRefused => "L'app n'a pas accès au micro. Autorise-le dans les paramètres de Windows, puis réessaie.";
    public static string MicrophoneSettings => "Ouvrir les paramètres";
    public static string MicrophoneMissing => "Cet ordinateur n'a pas de micro. Branche un casque ou un micro, puis réessaie.";

    public static string SoundPosition(string at, string length) => $"{at} sur {length}";

    public static string SoundSpeed(double speed) => $"Vitesse {speed.ToString(CultureInfo.GetCultureInfo("fr-FR"))}×";

    public static string AddUse => "Envoie ce lien à une seule personne. Il marche une fois, pendant 10 minutes.";
    public static string AddBusy => "Création du lien…";
    public static string AddLink => "Ton lien";
    public static string AddCopy => "Copier le lien";
    public static string AddScan => "Si la personne est à côté de toi, elle peut scanner ce code.";
    public static string AddQr => "QR code du lien";
    public static string AddExpired => "Ce lien a expiré.";
    public static string AddAgain => "Créer un autre lien";
    public static string ReceivedTitle => "Tu as reçu un lien\u00A0?";
    public static string Received => "Le lien de ton ami";
    public static string ReceivedOpen => "Ouvrir le lien";
    public static string ReceivedWrong => "Ce n'est pas un lien d'ami. Copie tout le message que ton ami t'a envoyé, et colle-le ici.";

    public static string InvitedOpening => "Ouverture du lien…";
    public static string InvitedSignUpFirst => "Crée ton compte et vous serez amis.";
    public static string InvitedAccept => "Accepter";
    public static string InvitedAccepting => "Ajout en cours…";
    public static string InvitedRefuse => "Refuser";
    public static string InvitedFailed => "Le lien n'a pas pu s'ouvrir";

    public static string InvitedTitle(string name) => $"{name} t'invite à discuter.";

    public static string InvitedId(string name, string id) => $"L'ID de {name}\u00A0: {id}";

    public static string InvitedTooLate(string name) =>
        $"Ton compte est prêt, mais le lien de {name} n'était plus valable. Demande-lui un nouveau lien.";

    public static string FriendName => "Son nom";
    public static string FriendId => "Son ID";
    public static string FriendNickname => "Surnom";
    public static string FriendNicknameHint => "Il remplace son nom, et toi seul le vois.";
    public static string FriendSave => "Enregistrer";
    public static string FriendCode => "Code de vérification";
    public static string FriendRemoveAction => "Retirer";
    public static string FriendErase => "Supprimer la discussion";
    public static string FriendEraseText => "Elle disparaîtra de tous tes appareils.";
    public static string FriendEraseAction => "Supprimer";

    public static string FriendCodeUse(string name) =>
        $"Compare ces chiffres avec ceux de {name}, côte à côte ou de vive voix. S'ils sont identiques, personne ne s'est glissé entre vous.";

    public static string FriendRemove(string name) => $"Retirer {name}";

    public static string FriendRemoveTitle(string name) => $"Retirer {name}\u00A0?";

    public static string FriendRemoveText(string name) =>
        $"La discussion disparaîtra de tous tes appareils. {name} gardera la sienne, mais ne pourra plus t'écrire.";

    public static string FriendEraseTitle(string name) => $"Supprimer la discussion avec {name}\u00A0?";

    public static string ErrorCredentialsLogin => "ID ou mot de passe incorrect. L'ID n'est pas ton nom\u00A0: il ressemble à K7Q4-9MTX.";
    public static string ErrorCredentialsRecover => "ID ou code de secours incorrect.";
    public static string ErrorCredentialsPassword => "Mot de passe incorrect.";
    public static string ErrorSessionRevoked => "Cet appareil a été déconnecté. Reconnecte-toi pour continuer.";
    public static string ErrorAlreadyFriends => "Vous êtes déjà amis.";
    public static string ErrorOther => "Quelque chose n'a pas marché. Ferme l'app et réessaie.";

    /// <summary>La phrase à montrer pour une erreur du noyau.</summary>
    public static string Error(string code, Asked asked = Asked.Other) => code switch
    {
        "invalid_name" => "Écris un nom de 1 à 40 caractères.",
        "password_too_short" => "Il faut 10 caractères au moins. Quelques mots à la suite suffisent.",
        "password_too_long" => "Il faut 256 caractères au plus.",
        "password_too_common" => "Ce mot de passe est trop facile à deviner. Quelques mots à la suite, que toi seul choisirais, c'est bien mieux.",
        "password_only_name" => "Ton nom ne peut pas servir de mot de passe\u00A0: tes amis le connaissent.",
        "invalid_account_id" => "Ça ne ressemble pas à un ID. Ton ID a 8 caractères, comme K7Q4-9MTX. Tu le trouves dans l'app sur un autre appareil, ou là où tu as noté ton code de secours.",
        "invalid_recovery_code" => "Ce code n'est pas complet, ou un caractère est faux. Il en a 24, sans la lettre O ni le chiffre 0.",
        "invalid_message" => "Un message fait de 1 à 4 000 caractères.",
        "message_gone" => "Ce message n'existe plus.",
        "file_too_large" => "Ce fichier est trop lourd. Le maximum est de 100 Mo.",
        "invalid_file" => "Ce fichier a changé pendant l'envoi. Choisis-le de nouveau.",
        "file_gone" => LostFile,
        // Dits par l'app elle-même.
        "file_unreadable" => FileUnreadable,
        "files_preparing" => FilesPreparing,
        "files_changed" => FilesChanged,
        "too_many_files" => TooManyFiles,
        "schedule_too_many" => ScheduleTooMany,
        "microphone_refused" => MicrophoneRefused,
        "microphone_missing" => MicrophoneMissing,
        "microphone_busy" => "Le micro ne répond pas. Une autre app l'utilise peut-être.",
        "voice_unwritable" => "Windows ne sait pas enregistrer le son sur cet ordinateur. Installe son «\u00A0Pack de fonctionnalités multimédias\u00A0», puis réessaie.",
        "storage_full" => "Tu n'as plus de place. Supprime des photos ou des fichiers pour tous, puis réessaie.",
        "expired_invitation" => "Ce lien ne marche plus\u00A0: il a déjà servi, ou ses 10 minutes sont passées. Demande un nouveau lien à la personne qui te l'a envoyé.",
        "own_invitation" => "C'est ton propre lien. Envoie-le à la personne que tu veux ajouter.",
        "already_friends" => ErrorAlreadyFriends,
        "not_friends" => "Vous n'êtes plus amis.",
        "invalid_credentials" => asked switch
        {
            Asked.Recovery => ErrorCredentialsRecover,
            Asked.Password => ErrorCredentialsPassword,
            _ => ErrorCredentialsLogin,
        },
        "session_revoked" => ErrorSessionRevoked,
        "expired" => "Ça a pris trop de temps. Réessaie.",
        "rate_limited" => "Trop d'essais. Attends quelques minutes et réessaie.",
        "network" => "Pas de connexion au serveur. Vérifie ta connexion et réessaie.",
        "server" => "Le serveur a un problème. Réessaie dans quelques minutes.",
        "storage" => "Cet ordinateur n'a plus de place. Libères-en et réessaie.",
        _ => ErrorOther,
    };

    /// <summary>Pourquoi un fichier reçu n'arrive pas.</summary>
    public static string NotReceived(string code) => code == "invalid_file" ? DamagedFile : Error(code);

    /// <summary>« 42 % »</summary>
    public static string Percent(float done) => $"{(int)(done * 100)}\u00A0%";

    /// <summary>Un message en une ligne, pour le citer ou l'annoncer.</summary>
    public static string Summary(Message message)
    {
        switch (message.Content)
        {
            case Content.Text:
                return message.Text;
            case Content.File { FileValue: var file }:
                var told = file.Kind switch
                {
                    FileKind.Image => "Photo",
                    FileKind.Video => "Vidéo",
                    FileKind.Voice => VoiceRecord,
                    _ => Names.Shown(file.Name),
                };
                return message.Text.Length == 0 ? told : Said(told, message.Text);
            case Content.Call call:
                return Call(call, message.FromMe);
            case Content.Timer { Lasts: var lasts }:
                return lasts is { } seconds ? Said(Timer, Dates.Duration(seconds)) : "Messages éphémères désactivés";
            case Content.Deleted:
                return "Message supprimé";
            case Content.Unreadable:
                return "Ce message est illisible.";
            default:
                return "Ce message demande une version plus récente de l'app.";
        }
    }

    /// <summary>« Appel, 12 min ». Celui qui a appelé n'apprend pas qu'on a refusé.</summary>
    private static string Call(Content.Call call, bool fromMe) => call.Outcome switch
    {
        Outcome.Answered answered => $"{(call.Video ? "Visio" : "Appel")}, {Dates.Length(answered.Seconds)}",
        _ when fromMe => "Pas de réponse",
        Outcome.Declined => call.Video ? "Visio refusée" : "Appel refusé",
        _ => call.Video ? "Visio manquée" : "Appel manqué",
    };

    public static string CallAudio => "Appeler";
    public static string CallVideo => "Visio";
    public static string CallAnswer => "Répondre";
    public static string CallWithoutCamera => "Répondre sans caméra";
    public static string CallDecline => "Refuser";
    public static string CallSelf => "Ton image";
    public static string CallMute => "Couper le micro";
    public static string CallUnmute => "Rallumer le micro";
    public static string CallCameraOn => "Allumer la caméra";
    public static string CallCameraOff => "Éteindre la caméra";
    public static string CallTurn => "Changer de caméra";
    public static string CallHangUp => "Raccrocher";
    public static string CallFold => "Revenir à la discussion";
    public static string CallOpen => "Revenir";
    public static string CallAgain => "Rappeler";

    /// <summary>Sous les boutons.</summary>
    public static string CallShortMicro => "Micro";
    public static string CallShortCamera => "Caméra";
    public static string CallShortTurn => "Changer";
    public static string CallShortFold => "Discussion";

    public static string CallWith(string name) => $"Appel avec {name}";

    public static string CallIncoming(string name, bool video) => video ? $"{name} t'appelle en visio" : $"{name} t'appelle";

    public static string CallMuted(string name) => $"{name} a coupé son micro";

    public static string CallImage(string name) => $"Image de {name}";

    /// <summary>Comment va l'appel. Vide quand il n'y a rien à dire.</summary>
    public static string CallStatus(CallNow call, string name) => (call.Reason, call.Stage) switch
    {
        (Reason.Declined or Reason.NoAnswer, _) => "Pas de réponse",
        (Reason.Busy, _) => $"{name} est déjà en appel",
        (Reason.Failed, _) => "L'appel n'a pas pu passer",
        (Reason.Lost, _) => "L'appel a été coupé",
        (not null, _) => "Appel terminé",
        (_, Stage.Calling) => "Appel…",
        (_, Stage.Connecting) => "Connexion…",
        (_, Stage.Interrupted) => "Connexion coupée. Ça revient…",
        _ => "",
    };

    public static string CallTrouble(CallProblem problem) => problem switch
    {
        CallProblem.MicroRefused => MicrophoneRefused,
        CallProblem.MicroBusy => "Le micro ne répond pas. Branche-le, ou ferme l'app qui l'utilise, puis réessaie.",
        _ => "L'app n'a pas accès à la caméra\u00A0: l'appel continue sans elle. Autorise-la dans les paramètres de Windows, ou ferme l'app qui l'utilise.",
    };

    public static string UpdateOffer => "Une nouvelle version de l'app est prête.";
    public static string UpdateTake => "Mettre à jour";
    public static string UpdateFetching => "Téléchargement de la nouvelle version…";
    public static string UpdateInstalling => "L'app va se fermer, puis se rouvrir.";

    public static string UpdateFailed(string code) => code switch
    {
        "invalid_file" => "La nouvelle version est arrivée abîmée. Réessaie dans quelques minutes.",
        "blocked" => "Windows n'a pas voulu ouvrir la nouvelle version. Ton antivirus la bloque peut-être.",
        _ => Error(code),
    };

    public static string CallNeedsWebView => "Il manque à Windows un composant gratuit de Microsoft, WebView2. Installe-le, puis rappelle.";
    public static string CallGetWebView => "Télécharger WebView2 chez Microsoft";

    /// <summary>« 1 heure », « 3 heures ». « mois » ne change pas.</summary>
    internal static string Count(long count, string word, char space = ' ') =>
        $"{count}{space}{word}{(count < 2 || word.EndsWith('s') ? "" : "s")}";

    /// <summary>« 1,2 Mo »</summary>
    public static string Size(long bytes)
    {
        const double kib = 1_024;
        (double Size, string Name)[] units = [(kib * kib * kib, "Go"), (kib * kib, "Mo"), (kib, "Ko")];
        // Juste en dessous, on lirait « 1 024 Ko ».
        var (size, name) = units.FirstOrDefault(one => bytes >= one.Size * 0.9995);
        if (name == null) return Count(bytes, "octet", '\u00A0');
        var value = bytes / size;
        return value.ToString(value < 10 ? "0.#" : "0", CultureInfo.GetCultureInfo("fr-FR")) + "\u00A0" + name;
    }
}
