//! Tous les textes de l'app.

import type { CallEnd, Message } from '../core/types.ts';
import { APP_NAME } from './app.ts';

export const EXAMPLE_ID = 'K7Q4-9MTX';

export const text = {
  noScript: `${APP_NAME} a besoin de JavaScript pour chiffrer tes messages.`,
  back: 'Retour',
  copy: 'Copier',
  copied: 'Copié',
  showPassword: { label: 'Afficher', name: 'Afficher le mot de passe' },
  hidePassword: { label: 'Masquer', name: 'Masquer le mot de passe' },
  opening: 'Ouverture…',
  unsaved:
    "Cet appareil n'a plus de place. Libères-en, sinon l'app oubliera ton compte en se fermant.",

  welcome: {
    title: 'Parle à tes proches, et à eux seuls',
    intro:
      'Seule la personne à qui tu écris peut lire tes messages. Même celle qui gère le serveur ne peut pas les ouvrir.',
    signUp: 'Créer un compte',
    login: "J'ai déjà un compte",
  },

  apps: {
    why: "Elle sonne quand on t'appelle, même fermée.",
    download: "Télécharger l'app",
    android: {
      title: "L'app pour ton téléphone",
      steps: [
        'Ouvre le fichier téléchargé.',
        "Android demande si ton navigateur a le droit d'installer des apps : accepte.",
      ],
    },
    windows: {
      title: "L'app pour ton ordinateur",
      steps: [
        "Ton navigateur ne connaît pas encore cette app et peut la retenir. Dans Edge : passe la souris sur le fichier, clique sur « … », « Conserver », « Afficher plus », puis « Conserver quand même ».",
        'Ouvre le fichier téléchargé.',
        "Windows peut l'arrêter aussi : clique sur « Informations complémentaires », puis sur « Exécuter quand même ».",
      ],
    },
    linux: {
      title: "L'app pour ton ordinateur",
      steps: [
        'Il lui faut un système récent : Debian 13, Ubuntu 26.04, Fedora 42, Arch Linux, ou plus récent.',
        "Ouvre l'archive téléchargée et sors-en le fichier « messagerie ».",
        "Ouvre ce fichier : l'app propose de s'installer.",
      ],
    },
    again: (name: string) => `Ouvre de nouveau le lien de ${name}, il dure 10 minutes.`,
  },

  signUp: {
    title: 'Créer ton compte',
    name: 'Ton nom',
    nameHint: 'Tes amis le verront. Plusieurs personnes peuvent avoir le même.',
    password: 'Mot de passe',
    passwordHint: '10 caractères au moins. Quelques mots à la suite suffisent.',
    submit: 'Créer mon compte',
    busy: 'Création du compte…',
  },

  saveCode: {
    title: 'Note ton ID et ton code de secours',
    id: 'Ton ID',
    idUse: 'Avec ton mot de passe, il te connecte sur un autre appareil.',
    code: 'Ton code de secours',
    codeUse: "Si tu oublies ton mot de passe, il te permet d'en choisir un nouveau.",
    copy: 'Copier les deux',
    toCopy: (id: string, code: string) => `${APP_NAME}\nID : ${id}\nCode de secours : ${code}`,
    warning:
      'Si tu perds ton mot de passe et ce code, ton compte est perdu. Personne ne peut le récupérer, pas même la personne qui gère le serveur.',
    confirm: "J'ai noté mon ID et mon code de secours",
    next: 'Continuer',
  },

  login: {
    title: 'Se connecter',
    id: 'Ton ID',
    idHint: `8 caractères, comme ${EXAMPLE_ID}.`,
    password: 'Mot de passe',
    submit: 'Se connecter',
    busy: 'Connexion…',
    forgotten: 'Mot de passe oublié ?',
    byQrCode: 'Me connecter avec un QR code',
  },

  arrival: {
    title: 'Te connecter avec un QR code',
    steps: [
      `Ouvre ${APP_NAME} sur ton téléphone Android déjà connecté.`,
      'Dans «\u00a0Mon compte\u00a0», touche «\u00a0Connecter un appareil\u00a0».',
      'Vise ce code avec sa caméra.',
    ],
    busy: 'Création du code…',
    qrCode: 'QR code de cet appareil',
    expired: 'Ce code a expiré.',
    again: 'Montrer un nouveau code',
    retry: 'Réessayer',
  },

  recover: {
    titleForgotten: 'Choisir un nouveau mot de passe',
    titleChange: 'Changer de mot de passe',
    intro: 'Il te faut le code de secours noté à la création du compte. Il restera valable après. Tes autres appareils seront déconnectés.',
    id: 'Ton ID',
    code: 'Ton code de secours',
    codeHint: '24 caractères, par groupes de 4.',
    password: 'Nouveau mot de passe',
    passwordHint: '10 caractères au moins. Quelques mots à la suite suffisent.',
    submit: 'Changer mon mot de passe',
    busy: 'Changement en cours…',
    done: 'Ton mot de passe est changé, et tes autres appareils sont déconnectés.',
  },

  account: {
    tab: 'Mon compte',
    id: 'Ton ID',
    idUse: 'Avec ton mot de passe, il te connecte sur un autre appareil.',
    devices: 'Tes appareils',
    current: 'Cet appareil',
    unknownDevice: 'Appareil inconnu',
    unverified: "Tu n'as pas ajouté cet appareil. Déconnecte-le et change ton mot de passe.",
    disconnect: 'Déconnecter',
    retry: 'Réessayer',
    privacy: 'Confidentialité',
    presence: "Montrer quand je lis et quand j'écris",
    presenceHint: 'Si tu le désactives, tu ne verras plus non plus quand tes amis lisent et écrivent.',
    keep: 'Garder mes messages',
    keepForever: 'Toujours',
    keepHint:
      'Compté depuis que tu les as lus ou envoyés. Tes amis gardent les leurs. Un message pas encore lu ne disparaît jamais.',
    keepSaved: "C'est fait.",
    shorten: (lasts: string) => ({
      button: 'Appliquer',
      title: `Garder tes messages ${lasts} seulement ?`,
      text: `Ceux que tu as lus ou envoyés depuis plus longtemps disparaissent maintenant de tous tes appareils, avec leurs photos. Tu ne pourras pas les retrouver.`,
      cancel: 'Annuler',
      action: 'Effacer les anciens',
    }),
    storageUse: (used: string, limit: string) =>
      `Tes photos et fichiers prennent ${used} sur ${limit}.`,
    secrets: 'Mot de passe et code de secours',
    changePassword: 'Changer de mot de passe',
    renewCode: 'Refaire mon code de secours',
    delete: 'Supprimer mon compte',
    logout: 'Se déconnecter',
    logoutTitle: 'Se déconnecter de cet appareil ?',
    logoutReminder: (id: string) =>
      `Pour revenir, il te faudra ton ID, ${id}, et ton mot de passe.`,
    stay: 'Rester connecté',
  },

  recoveryInDoubt:
    "Le changement de code de secours a été coupé : l'ancien ne marche peut-être plus. Refais-en un maintenant.",

  renewCode: {
    title: 'Refaire ton code de secours',
    intro: 'Ton ancien code de secours ne marchera plus.',
    password: 'Mot de passe',
    submit: 'Faire un nouveau code',
    busy: 'Changement en cours…',
  },

  notify: {
    title: 'Notifications',
    offer: "Être prévenu quand un ami t'écrit ou t'appelle, même si l'app est fermée ?",
    hint: "Même si l'app est fermée. La notification ne dit ni qui t'écrit, ni quoi.",
    turnOn: 'Me prévenir sur cet appareil',
    later: 'Plus tard',
    on: "Cet appareil te prévient des messages et des appels, même si l'app est fermée.",
    turnOff: 'Ne plus me prévenir',
    blocked:
      'Ton navigateur bloque les notifications de ce site. Pour en recevoir, autorise-les dans ses réglages.',
    install:
      "Pour être prévenu sur ton iPhone, ajoute l'app à ton écran d'accueil : dans Safari, touche Partager, puis « Sur l'écran d'accueil ». Ouvre-la ensuite de là, et connecte-toi une fois.",
    failed: "Ce navigateur n'a pas réussi à activer les notifications.",
  },

  deleteAccount: {
    title: 'Supprimer ton compte',
    warning:
      "Ton compte, tes discussions et ta liste d'amis seront effacés pour toujours. Tes amis garderont les messages que tu leur as envoyés.",
    password: 'Mot de passe',
    submit: 'Supprimer mon compte',
    busy: 'Suppression en cours…',
    done: 'Ton compte est supprimé.',
  },

  conversations: {
    title: 'Discussions',
    empty: "Il n'y a encore personne ici. Ajoute quelqu'un pour commencer à discuter.",
    add: 'Ajouter un ami',
    account: 'Mon compte',
    unread: (count: number) => (count === 1 ? '1 message non lu' : `${count} messages non lus`),
    refused: 'Message pas envoyé',
    choose: 'Choisis une discussion.',
  },

  offline: 'Pas de connexion',

  conversation: {
    card: 'Fiche',
    messages: 'Messages',
    me: 'Toi',
    empty: 'Vous êtes amis. Écris le premier message.',
    older: 'Messages plus anciens',
    retry: 'Réessayer',
    down: 'Revenir en bas',
    arrived: 'Nouveau message',
    write: 'Ton message',
    send: 'Envoyer',
    saving: 'Enregistrement…',
    typing: 'Écrit…',
    read: 'Lu',
    /** Au-dessus du champ. */
    vanishing: (lasts: string) => `Messages effacés ${lasts} après lecture`,
    waiting: 'Partira dès que la connexion revient',
    refused: "Pas envoyé : vous n'êtes plus amis.",
    discard: 'Effacer',
    removed: "Vous n'êtes plus amis. Tu peux relire la discussion, mais plus y écrire.",
    deleted: "Ce compte n'existe plus. Tu peux relire la discussion, mais plus y écrire.",
    replying: (name: string) => `Réponse à ${name}`,
    replyingToMe: 'Réponse à ton message',
    stopReplying: 'Ne plus répondre',
    editing: 'Modifier ton message',
    stopEditing: 'Ne plus modifier',
    save: 'Enregistrer',
    attach: 'Joindre',
    pictures: 'Photo ou vidéo',
    files: 'Fichier',
    chosen: 'À envoyer',
    remove: (name: string) => `Retirer ${name}`,
    unreadable: (name: string) =>
      `Ce navigateur ne sait pas lire la photo ${name}. Si tu l'envoies, elle partira telle quelle, avec le lieu où elle a été prise.`,
    /** L'app s'est fermée pendant l'envoi. */
    lost: (files: { kind: string; name: string }[]) => {
      const named = files.map(({ kind, name }) =>
        kind === 'image' ? 'une photo' : kind === 'voice' ? 'un message vocal' : name,
      );
      const what = named.length ? ` : ${named.join(', ')}. À choisir de nouveau.` : '.';
      return `Pas parti, car l'app s'est fermée pendant l'envoi${what}`;
    },
    drop: 'Dépose tes fichiers ici',
    tooMany: '10 fichiers à la fois, pas plus.',
    again: 'Réessayer',
  },

  file: {
    progress: 'Transfert',
    cancel: 'Annuler',
    open: 'Ouvrir la photo',
    show: 'Voir la photo',
    play: 'Regarder la vidéo',
    save: 'Enregistrer',
    saveNamed: (name: string, told: string) => `Enregistrer ${name}, ${told}`,
    close: 'Fermer',
    retry: 'Réessayer',
    /** Ce navigateur ne sait pas le montrer. */
    broken: {
      image: 'Ce navigateur ne sait pas montrer cette image.',
      video: 'Ce navigateur ne sait pas lire cette vidéo.',
      voice: 'Ce navigateur ne sait pas lire ce message vocal.',
      file: '',
    },
  },

  voice: {
    record: 'Message vocal',
    recording: 'Enregistrement',
    cancel: 'Annuler',
    longest: "15 minutes, c'est le maximum.",
    problem: {
      refused:
        "L'app n'a pas accès au micro. Autorise-le dans les réglages du navigateur, puis réessaie.",
      missing: 'Aucun micro trouvé sur cet appareil.',
      busy: "Le micro ne répond pas. Une autre app l'utilise peut-être.",
    },
    play: 'Écouter',
    pause: 'Pause',
    seek: 'Avancer',
    position: (at: string, length: string) => `${at} sur ${length}`,
    speed: (speed: number) => `Vitesse ${speed.toLocaleString('fr')}×`,
  },

  call: {
    audio: 'Appeler',
    video: 'Visio',
    with: (name: string) => `Appel avec ${name}`,
    /** Dans le titre de l'onglet. */
    tab: 'Appel entrant',
    incoming: (name: string, video: boolean) =>
      video ? `${name} t'appelle en visio` : `${name} t'appelle`,
    answer: 'Répondre',
    withoutCamera: 'Répondre sans caméra',
    decline: 'Refuser',
    stage: {
      calling: 'Appel…',
      connecting: 'Connexion…',
      interrupted: 'Connexion coupée. Ça revient…',
    },
    over: (reason: string, name: string) =>
      ({
        ended: 'Appel terminé',
        cancelled: 'Appel terminé',
        declined: 'Pas de réponse',
        noAnswer: 'Pas de réponse',
        busy: `${name} est déjà en appel`,
        failed: "L'appel n'a pas pu passer",
        lost: "L'appel a été coupé",
      })[reason] ?? 'Appel terminé',
    muted: (name: string) => `${name} a coupé son micro`,
    noCamera:
      "L'app n'a pas accès à la caméra : l'appel continue sans elle. Autorise-la dans les réglages du navigateur, ou ferme l'app qui l'utilise.",
    image: (name: string) => `Image de ${name}`,
    self: 'Ton image',
    mute: 'Couper le micro',
    unmute: 'Rallumer le micro',
    cameraOn: 'Allumer la caméra',
    cameraOff: 'Éteindre la caméra',
    turn: 'Changer de caméra',
    hangUp: 'Raccrocher',
    fold: 'Revenir à la discussion',
    /** Sous les boutons. */
    short: { micro: 'Micro', camera: 'Caméra', fold: 'Discussion' },
    open: 'Revenir',
    close: 'Fermer',
    again: 'Rappeler',
  },

  schedule: {
    /** Dans le menu « Joindre », et en titre. */
    title: 'Programmer',
    message: 'Message',
    suggested: 'Propositions',
    when: 'Date et heure',
    submit: (moment: string) => `Programmer pour ${moment}`,
    cancel: 'Annuler',
    noMessage: "Écris d'abord ton message.",
    noDate: 'Choisis une date et une heure.',
    past: 'Choisis une heure à venir.',
    tooFar: "Un an à l'avance, c'est le maximum.",
    tooMany: 'Tu peux programmer 100 messages à la fois, pas plus.',
    /** Au-dessus du champ. */
    count: (count: number) =>
      count === 1 ? '1 message programmé' : `${count} messages programmés`,
    /** Sous un fichier qui n'est pas encore sur le serveur. */
    willLeave: (moment: string) => `Partira ${moment}`,

    list: 'Messages programmés',
    to: (name: string) => `Pour ${name}`,
    empty: 'Aucun message programmé.',
    edit: 'Modifier',
    sendNow: 'Envoyer maintenant',
    remove: {
      button: 'Supprimer',
      title: 'Supprimer ce message programmé ?',
      text: 'Il ne partira pas.',
      cancel: 'Garder',
      action: 'Supprimer',
    },
    retry: 'Réessayer',
    pending: 'Sera programmé au retour du réseau.',
    missed: "N'est pas parti : vous n'étiez plus amis.",
    refused: "N'est pas programmé : tu en as déjà 100, c'est le maximum.",
    sent: 'Envoyé.',
    removed: 'Supprimé.',
    changed: (moment: string) => `Partira ${moment}.`,
    tooLate: 'Il vient de partir.',
    removedElsewhere: 'Il a été supprimé depuis un autre appareil.',
  },

  message: {
    /** À la place du texte. */
    notice: {
      deleted: 'Message supprimé',
      unknown: "Ce message demande une version plus récente de l'app.",
      unreadable: 'Ce message est illisible.',
    },
    image: 'Photo',
    video: 'Vidéo',
    voice: 'Message vocal',
    edited: 'modifié',
    vanishing: 'éphémère',
    timer: (lasts: string) => `Messages éphémères : ${lasts}`,
    noTimer: 'Messages éphémères désactivés',
    inReplyTo: 'En réponse à',
    /** Cité, mais introuvable. */
    lost: "Message d'avant",
    reaction: (emoji: string, names: string[]) => `${emoji} : ${names.join(' et ')}`,
    me: 'toi',
  },

  actions: {
    title: 'Actions',
    react: 'Réagir',
    otherEmoji: 'Autre emoji',
    emoji: 'Un emoji de ton clavier',
    notEmoji: 'Il faut un emoji, et un seul.',
    reply: 'Répondre',
    copy: 'Copier',
    copied: 'Copié',
    edit: 'Modifier',
    delete: 'Supprimer',
    deleteTitle: 'Supprimer ce message ?',
    forMe: 'Pour moi',
    forMeUse: (name: string) =>
      `Pour moi : il disparaît de tous tes appareils. ${name} garde le sien.`,
    forAll: 'Pour tous',
    forAllUse: (name: string) =>
      `Pour tous : il disparaît aussi chez ${name}, qui a pu le lire avant.`,
    cancel: 'Annuler',
  },

  add: {
    title: 'Ajouter un ami',
    use: 'Envoie ce lien à une seule personne. Il marche une fois, pendant 10 minutes.',
    busy: 'Création du lien…',
    link: 'Ton lien',
    share: 'Partager',
    /** Ce que reçoit l'ami, avant le lien. */
    toShare: `Ajoute-moi sur ${APP_NAME}. Ce lien marche une fois, pendant 10 minutes.`,
    scan: 'Si la personne est à côté de toi, elle peut scanner ce code.',
    qrCode: 'QR code du lien',
    expired: 'Ce lien a expiré.',
    again: 'Créer un autre lien',
    retry: 'Réessayer',
  },

  invited: {
    tab: 'Invitation',
    opening: 'Ouverture du lien…',
    title: (name: string) => `${name} t'invite à discuter.`,
    signUpFirst: 'Crée ton compte et vous serez amis.',
    id: (name: string) => `L'ID de ${name}`,
    accept: 'Accepter',
    accepting: 'Ajout en cours…',
    refuse: 'Refuser',
    failed: "Le lien n'a pas pu s'ouvrir",
    retry: 'Réessayer',
    next: 'Continuer',
    tooLate: (name: string) =>
      `Ton compte est prêt, mais le lien de ${name} n'était plus valable. Demande-lui un nouveau lien.`,
  },

  friend: {
    tab: 'Fiche',
    name: 'Son nom',
    id: 'Son ID',
    nickname: 'Surnom',
    nicknameHint: 'Il remplace son nom, et toi seul le vois.',
    save: 'Enregistrer',
    timer: 'Messages éphémères',
    noTimer: 'Désactivés',
    timerHint: (name: string) =>
      `Les prochains messages disparaîtront pour vous deux : les tiens après ce temps, ceux de ${name} quand tu les auras lus depuis ce temps. ${name} peut aussi changer ce réglage.`,
    timerSave: 'Appliquer',
    code: 'Code de vérification',
    codeUse: (name: string) =>
      `Compare ces chiffres avec ceux de ${name}, côte à côte ou de vive voix. S'ils sont identiques, personne ne s'est glissé entre vous.`,
    cancel: 'Annuler',
    remove: (name: string) => ({
      button: `Retirer ${name}`,
      title: `Retirer ${name} ?`,
      text: `La discussion disparaîtra de tous tes appareils. ${name} gardera la sienne, mais ne pourra plus t'écrire.`,
      action: 'Retirer',
    }),
    erase: (name: string) => ({
      button: 'Supprimer la discussion',
      title: `Supprimer la discussion avec ${name} ?`,
      text: 'Elle disparaîtra de tous tes appareils.',
      action: 'Supprimer',
    }),
  },

  elsewhere: {
    title: "L'app est déjà ouverte dans un autre onglet.",
    useHere: 'Utiliser cet onglet',
  },

  unavailable: {
    title: "L'app n'a pas pu démarrer",
    advice: 'Recharge la page. Si rien ne change, mets ton navigateur à jour.',
    reload: 'Recharger la page',
  },
};

const errors: Record<string, string> = {
  invalid_name: 'Écris un nom de 1 à 40 caractères.',
  password_too_short: 'Il faut 10 caractères au moins. Quelques mots à la suite suffisent.',
  password_too_long: 'Il faut 256 caractères au plus.',
  password_too_common:
    "Ce mot de passe est trop facile à deviner. Quelques mots à la suite, que toi seul choisirais, c'est bien mieux.",
  password_only_name: 'Ton nom ne peut pas servir de mot de passe : tes amis le connaissent.',
  invalid_account_id: `Ça ne ressemble pas à un ID. Ton ID a 8 caractères, comme ${EXAMPLE_ID}. Tu le trouves dans l'app sur un autre appareil, ou là où tu as noté ton code de secours.`,
  invalid_recovery_code:
    "Ce code n'est pas complet, ou un caractère est faux. Il en a 24, sans la lettre O ni le chiffre 0.",
  invalid_message: 'Un message fait de 1 à 4 000 caractères.',
  message_gone: "Ce message n'existe plus.",
  file_too_large: 'Ce fichier est trop lourd. Le maximum est de 100 Mo.',
  invalid_file: "Ce fichier a changé pendant l'envoi. Choisis-le de nouveau.",
  file_gone: "Ce fichier n'est plus sur le serveur. Envoie-le de nouveau.",
  storage_full:
    "Tu n'as plus de place. Supprime des photos ou des fichiers pour tous, puis réessaie.",
  expired_invitation:
    "Ce lien ne marche plus : il a déjà servi, ou ses 10 minutes sont passées. Demande un nouveau lien à la personne qui te l'a envoyé.",
  own_invitation: "C'est ton propre lien. Envoie-le à la personne que tu veux ajouter.",
  already_friends: 'Vous êtes déjà amis.',
  not_friends: "Vous n'êtes plus amis.",
  invalid_credentials: `ID ou mot de passe incorrect. L'ID n'est pas ton nom : il ressemble à ${EXAMPLE_ID}.`,
  session_revoked: 'Cet appareil a été déconnecté. Reconnecte-toi pour continuer.',
  expired: 'Ça a pris trop de temps. Réessaie.',
  rate_limited: "Trop d'essais. Attends quelques minutes et réessaie.",
  network: 'Pas de connexion au serveur. Vérifie ta connexion et réessaie.',
  server: 'Le serveur a un problème. Réessaie dans quelques minutes.',
  storage: "Cet appareil n'a plus de place. Libères-en et réessaie.",
  unavailable: "L'app s'est arrêtée. Recharge la page.",
  stopped: "L'app est déjà ouverte dans un autre onglet.",
};

/** Un message en une ligne, pour le citer ou l'annoncer. */
export function summary({ kind, text: written, file, call, timer, fromMe }: Message): string {
  if (kind === 'text') return written;
  if (kind === 'timer') {
    return timer === null ? text.message.noTimer : text.message.timer(durationOf(timer));
  }
  if (call) return callLine(call, fromMe);
  if (kind !== 'file' || !file) return text.message.notice[kind as Notice];
  const told = file.kind === 'file' ? file.name : text.message[file.kind];
  return written ? `${told} : ${written}` : told;
}

/** « Appel, 12 min ». Celui qui a appelé n'apprend pas qu'on a refusé. */
export function callLine({ video, outcome, seconds }: CallEnd, fromMe: boolean): string {
  if (outcome === 'answered') return `${video ? 'Visio' : 'Appel'}, ${lengthOf(seconds)}`;
  if (fromMe) return 'Pas de réponse';
  if (outcome === 'declined') return video ? 'Visio refusée' : 'Appel refusé';
  return video ? 'Visio manquée' : 'Appel manqué';
}

const DURATIONS: [seconds: number, one: string, many: string][] = [
  [24 * 3_600, 'jour', 'jours'],
  [3_600, 'heure', 'heures'],
  [60, 'minute', 'minutes'],
  [1, 'seconde', 'secondes'],
];

/** « 7 jours », « 1 heure » */
export function durationOf(seconds: number): string {
  const [unit, one, many] = DURATIONS.find(([unit]) => seconds % unit === 0)!;
  const count = seconds / unit;
  return `${count}\u00a0${count > 1 ? many : one}`;
}

/** « 45 s », « 12 min », « 1 h 05 » */
function lengthOf(seconds: number): string {
  if (seconds < 60) return `${seconds}\u00a0s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}\u00a0min`;
  return `${Math.floor(minutes / 60)}\u00a0h\u00a0${String(minutes % 60).padStart(2, '0')}`;
}

type Notice = keyof typeof text.message.notice;

export type ErrorScreen = 'login' | 'recover' | 'password' | 'other';

/** La phrase à montrer pour une erreur du noyau. */
export function messageFor(code: string, screen: ErrorScreen): string {
  if (code === 'invalid_credentials' && screen === 'recover') {
    return 'ID ou code de secours incorrect.';
  }
  if (code === 'invalid_credentials' && screen === 'password') return 'Mot de passe incorrect.';
  return errors[code] ?? "Quelque chose n'a pas marché. Recharge la page et réessaie.";
}

/** Pour un fichier qui n'est pas arrivé. */
export function downloadFailure(code: string): string {
  if (code === 'file_gone') return "Ce fichier n'est plus sur le serveur.";
  if (code === 'invalid_file') return 'Ce fichier est arrivé abîmé.';
  return messageFor(code, 'other');
}

const KIB = 1_024;
const SIZES: [unit: string, bytes: number][] = [
  ['Go', KIB ** 3],
  ['Mo', KIB ** 2],
  ['Ko', KIB],
];

/** « 1,2 Mo » */
export function sizeOf(bytes: number): string {
  // Juste en dessous, on lirait « 1 024 Ko ».
  const found = SIZES.find(([, size]) => bytes >= size * 0.9995);
  if (!found) return `${bytes}\u00a0octet${bytes > 1 ? 's' : ''}`;
  const value = bytes / found[1];
  const digits = { maximumFractionDigits: value < 10 ? 1 : 0 };
  return `${value.toLocaleString('fr', digits)}\u00a0${found[0]}`;
}

/** « 1:05 » */
export function clock(seconds: number): string {
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`;
}

/** De 0 à 1. */
export const percent = (done: number): string => `${Math.floor(done * 100)}\u00a0%`;

const MINUTE = 60;

/** Le temps qui reste à un lien. */
export function remaining(seconds: number): string {
  const parts = [
    [Math.floor(seconds / MINUTE), 'min'],
    [seconds % MINUTE, 's'],
  ];
  return `Encore ${parts.flatMap(([count, unit]) => (count ? [`${count} ${unit}`] : [])).join(' ')}`;
}

const UNITS: [unit: Intl.RelativeTimeFormatUnit, seconds: number][] = [
  ['year', 365 * 24 * 60 * MINUTE],
  ['month', 30 * 24 * 60 * MINUTE],
  ['day', 24 * 60 * MINUTE],
  ['hour', 60 * MINUTE],
  ['minute', MINUTE],
];
const relative = new Intl.RelativeTimeFormat('fr', { numeric: 'auto' });

/** Les deux dates sont en secondes depuis 1970. */
export function lastSeen(at: number, now: number): string {
  const elapsed = now - at;
  if (elapsed < 5 * MINUTE) return "Utilisé à l'instant";
  const [unit, seconds] = UNITS.find(([, seconds]) => elapsed >= seconds)!;
  return `Utilisé ${relative.format(-Math.floor(elapsed / seconds), unit)}`;
}
