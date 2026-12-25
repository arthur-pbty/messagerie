//! Ce que les écrans voient du noyau.

export type Account = {
  id: string;
  name: string;
  /** Présent tant que la personne n'a pas confirmé l'avoir noté. */
  unconfirmedCode: string | null;
  /** Un changement de code a été coupé : aucun code ne marche à coup sûr. */
  recoveryInDoubt: boolean;
  /** L'appareil refuse d'enregistrer : l'app oubliera ce compte en se fermant. */
  unsaved: boolean;
};

export type Device = {
  id: string;
  /** `null` si le nom est illisible. */
  name: string | null;
  /** Secondes depuis 1970. */
  lastSeenAt: number;
  current: boolean;
  /** `false` si rien ne prouve que le compte a lui-même ajouté cet appareil. */
  verified: boolean;
};

/** Un fichier déjà envoyé, avec la clé pour l'ouvrir. `size` est en octets. */
export type Attachment = { id: string; key: string; size: number; name: string } & Details;

/** Un fichier choisi, prêt à être envoyé. */
export type Prepared = { blob: Blob; name: string; details: Details };

/** Un envoi que la fermeture de la page arrêterait. */
export type Unsent = {
  conversation: string;
  text: string;
  /** Absent pour un texte seul. */
  file?: { kind: Details['kind']; name: string };
};

/** Pour suivre un transfert, ou l'arrêter. `onProgress` va de 0 à 1. */
export type Watched = { signal?: AbortSignal; onProgress?: (done: number) => void };

/** Comment montrer un fichier. */
export type Details =
  | { kind: 'image'; type: ImageType; width: number; height: number; preview: string }
  | { kind: 'video'; width: number; height: number; preview: string }
  /** `bars` : la hauteur de chaque barre du dessin, de 0 à 255. */
  | { kind: 'voice'; seconds: number; bars: number[] }
  | { kind: 'file' };

export type ImageType = 'image/jpeg' | 'image/png' | 'image/gif' | 'image/webp';

export type Reaction = { fromMe: boolean; emoji: string };

export type Message = {
  id: string;
  /** Sa place dans la discussion. `null` tant que le serveur ne l'a pas reçu. */
  seq: number | null;
  fromMe: boolean;
  /** Secondes depuis 1970, à l'heure du serveur. */
  at: number | null;
  /** `deleted` : pour tous. `unknown` : écrit par une app plus récente. */
  kind: 'text' | 'file' | 'call' | 'timer' | 'deleted' | 'unknown' | 'unreadable';
  /** Pour un fichier, une légende, souvent vide. */
  text: string;
  /** Présent si `kind` vaut `file`. */
  file: Attachment | null;
  /** Présent si `kind` vaut `call`. L'auteur du message est celui qui a appelé. */
  call: CallEnd | null;
  /** Si `kind` vaut `timer` : le temps que durent les suivants. `null` : ils restent. */
  timer: number | null;
  /**
   * Éphémère : le temps qu'il dure, en secondes. Il part de l'envoi pour son auteur, de
   * la lecture pour l'autre. Le serveur l'efface.
   */
  lasts: number | null;
  edited: boolean;
  /** Le message auquel il répond. Il n'existe peut-être plus. */
  replyTo: string | null;
  /** Une par personne au plus, l'ami d'abord. */
  reactions: Reaction[];
  /**
   * `refused` : plus amis, ou trop de messages programmés. `lost` : son fichier n'est
   * plus sur le serveur. `scheduled` : partira à `at`. `missed` : n'est pas parti,
   * faute d'être encore amis à l'heure dite.
   */
  state: 'sent' | 'pending' | 'refused' | 'lost' | 'scheduled' | 'missed';
};

/** Ce que quelqu'un vient de faire à un message. `emoji: null` retire sa réaction. */
export type Change = { message: string; fromMe: boolean } & (
  | { kind: 'reaction'; emoji: string | null }
  | { kind: 'edited'; text: string }
  | { kind: 'deleted' }
);

/** `seconds` vaut 0 si personne n'a répondu. */
export type CallEnd = {
  video: boolean;
  outcome: 'missed' | 'declined' | 'answered';
  seconds: number;
};

/** L'appel que cet appareil a lancé, au cas où la page se fermerait. En secondes. */
export type KeptCall = {
  conversation: string;
  call: string;
  video: boolean;
  /** `null` : personne n'a encore répondu. */
  answeredAt: number | null;
  /** La dernière fois que l'appel allait bien. */
  lastSeen: number;
};

/** Ce que deux apps se disent pour s'appeler. `sdp` décrit leur liaison. */
export type CallSignal =
  /** `at` : l'heure de l'appel, en secondes depuis 1970. */
  | { kind: 'ring'; video: boolean; sdp: string; at: number }
  | { kind: 'accept'; sdp: string }
  /** De l'appelant : c'est cet appareil qui a répondu le premier. */
  | { kind: 'taken'; device: string }
  | { kind: 'decline' }
  | { kind: 'busy' }
  | { kind: 'end' }
  /** Pas un appel : cette personne est en train d'écrire. */
  | { kind: 'typing' }
  /** Le réseau a changé : la liaison est à refaire. */
  | { kind: 'restart'; sdp: string }
  | { kind: 'restarted'; sdp: string };

/** Un signal reçu. Le noyau a vérifié qui l'a envoyé. */
export type Heard = {
  conversation: string;
  /** Le numéro de l'appel, que portera aussi sa ligne dans la discussion. */
  call: string;
  /** D'un autre de nos appareils. */
  fromMe: boolean;
  device: string;
  signal: CallSignal;
};

/** Un message à écrire. `at` : quand il doit partir, en secondes depuis 1970. */
export type Draft = { text: string; file?: Attachment; replyTo?: string; at?: number };

export type Conversation = {
  id: string;
  /** L'ID du compte de l'ami. */
  friend: string;
  status: 'friends' | 'removed' | 'deleted';
  /** Le nom que l'ami s'est donné. */
  name: string;
  nickname: string | null;
  unread: number;
  /** Nos messages programmés, avec ceux qui ne partiront pas. */
  scheduled: number;
  /** Le temps que dureront les prochains messages, en secondes. `null` : ils restent. */
  lasts: number | null;
  /** L'ami a lu jusqu'à ce `seq`. `null` si l'un des deux ne le montre pas. */
  friendRead: number | null;
  /** Jamais un message programmé. */
  last: Message | null;
  verificationCode: string;
};

/** Les mêmes sur tous nos appareils. */
export type Settings = {
  /** Montrer quand on lit et quand on écrit, et le voir des autres. */
  presence: boolean;
  /** Le temps que nos messages sont gardés, en secondes. `null` : toujours. */
  keep: number | null;
};

/** Un lien reçu, à accepter ou à refuser. */
export type Invited = { secret: string; id: string; name: string };

/** Tout ce qui a changé, que la page l'ait demandé ou non. */
export type News = {
  /** `null` aussi quand cet appareil a été déconnecté depuis un autre. */
  account: Account | null;
  /** Toutes, dans l'ordre où les montrer. */
  conversations: Conversation[];
  /** Reçus, envoyés ou refusés. Un message déjà montré est à remplacer. */
  messages: { conversation: string; message: Message }[];
  /** À appliquer ensuite aux messages déjà montrés. */
  changes: { conversation: string; change: Change }[];
  /** Les discussions à relire avec `messages`. */
  reload: string[];
  /** Dans l'ordre. */
  signals: Heard[];
  /** `false` : le serveur ne répond plus. L'app réessaie toute seule. */
  online: boolean;
};

/**
 * `code` vient du noyau (voir `Error::code` en Rust), ou vaut :
 * - `unavailable` : l'app n'a pas pu démarrer, ou s'est arrêtée net ;
 * - `stopped` : un autre onglet a pris la main.
 */
export class CoreError extends Error {
  constructor(readonly code: string) {
    super(code);
  }
}

export interface Client {
  account(): Promise<Account | null>;
  register(name: string, password: string): Promise<Account>;
  /** Efface le code de secours de l'appareil, une fois noté. */
  confirmCode(): Promise<Account>;
  login(id: string, password: string): Promise<Account>;
  /** Montre un QR code qu'un téléphone déjà connecté peut lire. Il remplace le précédent. */
  arrive(): Promise<{ squares: boolean[][]; expiresIn: number }>;
  /** `null` tant qu'aucun téléphone n'a fait entrer cet appareil. */
  collect(): Promise<Account | null>;
  recover(id: string, code: string, newPassword: string): Promise<Account>;
  devices(): Promise<Device[]>;
  disconnect(id: string): Promise<void>;
  logout(): Promise<void>;
  deleteAccount(password: string): Promise<void>;
  /** Le nouveau code est dans `unconfirmedCode`. */
  renewRecoveryCode(password: string): Promise<Account>;

  invite(): Promise<{ secret: string; expiresIn: number }>;
  /** `true` pour un carré noir. À entourer de quatre carrés blancs. */
  qr(text: string): Promise<boolean[][]>;
  /** `conversation` si cette personne est déjà une amie. */
  openInvitation(secret: string): Promise<Invited | { conversation: string }>;
  pendingInvitation(): Promise<Invited | null>;
  forgetInvitation(): Promise<void>;
  /** Rend l'ID de la discussion. */
  acceptInvitation(): Promise<string>;
  setNickname(id: string, nickname: string | null): Promise<void>;
  removeFriend(id: string): Promise<void>;

  /**
   * Répond dès que le message est enregistré ici. Il part ensuite tout seul, tout de
   * suite ou à son heure, même si l'app est fermée.
   */
  send(id: string, draft: Draft): Promise<Message>;
  /**
   * Remplace la réaction précédente, ou la retire. Comme `edit` et `deleteForAll`,
   * répond dès que c'est enregistré ici : c'est à la page de le montrer.
   */
  react(id: string, message: string, emoji: string | null): Promise<void>;
  /** `replyTo` : ce à quoi ce message répondait déjà. */
  edit(id: string, message: string, text: string, replyTo: string | null): Promise<void>;
  deleteForAll(id: string, message: string): Promise<void>;
  /** L'efface de tous nos appareils. Demande le réseau. */
  deleteForMe(id: string, message: string): Promise<void>;
  /** Dans l'ordre. Manquent ceux que nous n'avons plus. */
  find(id: string, messages: string[]): Promise<Message[]>;
  /** La dernière page, ou celle qui précède `before`, un `seq`. */
  messages(id: string, before?: number): Promise<{ messages: Message[]; more: boolean }>;
  markRead(id: string): Promise<void>;

  /** Allège une photo et en retire le lieu, sauf `asIs`. Le reste ne change pas. */
  prepare(file: File, asIs?: boolean): Promise<Prepared>;
  /** Les envois en cours, pour le dire si la page se ferme avant la fin. */
  keepUnsent(unsent: Unsent[]): Promise<void>;
  /** Ceux que la dernière page n'a pas finis. */
  unsent(): Promise<Unsent[]>;
  /**
   * Rend de quoi joindre ce fichier à un message. Une coupure n'arrête rien :
   * l'envoi reprend quand le réseau revient. Arrêté par `signal`, rejette avec sa
   * raison.
   */
  upload(id: string, file: Prepared, watched: Watched): Promise<Attachment>;
  download(file: Attachment, watched: Watched): Promise<Blob>;
  /** La place que prennent nos fichiers sur le serveur, en octets. */
  storageUse(): Promise<{ used: number; limit: number }>;
  /** De quoi s'abonner aux notifications. `null` si ce serveur ne prévient pas. */
  pushKey(): Promise<string | null>;
  /** Réveille cet appareil à cette adresse, à la place de la précédente. */
  subscribe(endpoint: string, auth: string): Promise<void>;
  unsubscribe(): Promise<void>;
  /**
   * Nos messages programmés, par heure. À redemander quand leur nombre change, ou que
   * la discussion est à relire.
   */
  scheduled(id: string): Promise<Message[]>;
  /** Parmi eux, ceux que le serveur n'a pas. Répond sans réseau. */
  scheduledHere(id: string): Promise<Message[]>;
  /**
   * Remplace un message programmé. Sans `at`, il part tout de suite. `message_gone`
   * s'il est déjà parti, ou annulé depuis un autre appareil.
   */
  reschedule(id: string, message: string, draft: Draft): Promise<void>;
  /** `message_gone` s'il est déjà parti. */
  unschedule(id: string, message: string): Promise<void>;

  /** Le dit à tous les appareils des deux comptes, sauf celui-ci. */
  signal(id: string, call: string, signal: CallSignal): Promise<void>;
  /** Dit à l'ami que nous écrivons. Vaut quelques secondes. */
  typing(id: string): Promise<void>;
  /** Le temps que dureront les prochains messages, des deux côtés. Sans réseau. */
  setTimer(id: string, lasts: number | null): Promise<void>;
  settings(): Promise<Settings>;
  /** Garder moins longtemps efface tout de suite. */
  changeSettings(change: Partial<Settings>): Promise<void>;
  /** Par où passer si les deux appareils ne se joignent pas directement. */
  relay(): Promise<RTCIceServer[]>;
  /** Écrit la ligne d'un appel que nous avons passé. La redire ne la double pas. */
  logCall(id: string, call: string, ended: CallEnd): Promise<void>;
  /** Si la page se ferme avant `null`, la ligne sera écrite à l'ouverture suivante. */
  keepCall(kept: KeptCall | null): Promise<void>;

  /** Efface un message qui ne partira pas. */
  discard(id: string, message: string): Promise<void>;

  /** Ce qui est arrivé avant cet appel est rendu aussitôt. */
  onNews(callback: (news: News) => void): void;
  /** Appelé quand un autre onglet prend la main. */
  onStopped(callback: () => void): void;
}

export type Opened =
  | { status: 'ready'; client: Client }
  | { status: 'elsewhere'; takeOver(): Promise<Client> };
