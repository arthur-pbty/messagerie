//! Ce que les écrans voient du noyau.

export type Account = {
  id: string;
  name: string;
  /** Présent tant que la personne n'a pas confirmé l'avoir noté. */
  unconfirmedCode: string | null;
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
  recover(id: string, code: string, newPassword: string): Promise<Account>;
  devices(): Promise<Device[]>;
  disconnect(id: string): Promise<void>;
  logout(): Promise<void>;
  /** Appelé quand un autre onglet prend la main. */
  onStopped(callback: () => void): void;
}

export type Opened =
  | { status: 'ready'; client: Client }
  | { status: 'elsewhere'; takeOver(): Promise<Client> };
