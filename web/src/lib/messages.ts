//! Tous les textes de l'app.

import { APP_NAME } from './app.ts';

export const EXAMPLE_ID = 'K7Q4-9MTX';

export const text = {
  noScript: `${APP_NAME} a besoin de JavaScript pour chiffrer tes messages.`,
  back: 'Retour',
  copy: 'Copier',
  copied: 'Copié',
  showPassword: { label: 'Afficher', name: 'Afficher le mot de passe' },
  hidePassword: { label: 'Masquer', name: 'Masquer le mot de passe' },
  unsaved:
    "Cet appareil n'a plus de place. Libères-en, sinon l'app oubliera ton compte en se fermant.",

  welcome: {
    title: 'Parle à tes proches, et à eux seuls',
    intro:
      'Seule la personne à qui tu écris peut lire tes messages. Même celle qui gère le serveur ne peut pas les ouvrir.',
    signUp: 'Créer un compte',
    login: "J'ai déjà un compte",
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
  },

  recover: {
    titleForgotten: 'Choisir un nouveau mot de passe',
    titleChange: 'Changer de mot de passe',
    intro: 'Il te faut le code de secours noté à la création du compte. Il restera valable après.',
    id: 'Ton ID',
    code: 'Ton code de secours',
    codeHint: '24 caractères, par groupes de 4.',
    password: 'Nouveau mot de passe',
    passwordHint: '10 caractères au moins. Quelques mots à la suite suffisent.',
    submit: 'Changer mon mot de passe',
    busy: 'Changement en cours…',
    done: 'Ton mot de passe est changé.',
  },

  home: {
    id: 'Ton ID',
    idUse: 'Avec ton mot de passe, il te connecte sur un autre appareil.',
    devices: 'Tes appareils',
    current: 'Cet appareil',
    unknownDevice: 'Appareil inconnu',
    unverified: "Tu n'as pas ajouté cet appareil. Déconnecte-le et change ton mot de passe.",
    disconnect: 'Déconnecter',
    retry: 'Réessayer',
    changePassword: 'Changer de mot de passe',
    logout: 'Se déconnecter',
    logoutTitle: 'Se déconnecter de cet appareil ?',
    logoutReminder: (id: string) =>
      `Pour revenir, il te faudra ton ID, ${id}, et ton mot de passe.`,
    stay: 'Rester connecté',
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

export type ErrorScreen = 'login' | 'recover' | 'other';

/** La phrase à montrer pour une erreur du noyau. */
export function messageFor(code: string, screen: ErrorScreen): string {
  if (code === 'invalid_credentials' && screen === 'recover') {
    return 'ID ou code de secours incorrect.';
  }
  return errors[code] ?? "Quelque chose n'a pas marché. Recharge la page et réessaie.";
}

const MINUTE = 60;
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
