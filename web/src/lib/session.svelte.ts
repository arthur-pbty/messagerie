//! L'état de l'app, commun à tous les écrans.

import { openClient } from '../core/client.ts';
import { CoreError, type Account, type Client, type Opened } from '../core/types.ts';
import { text, messageFor } from './messages.ts';

export type Route = '' | '#inscription' | '#connexion' | '#recuperation';

export class Session {
  stage = $state<'opening' | 'ready' | 'elsewhere' | 'unavailable'>('opening');
  account = $state.raw<Account | null>(null);
  route = $state(location.hash);
  /** À dire une fois, en haut du nouvel écran. */
  notice = $state('');
  /** Le compte est en train d'être créé ou ouvert. */
  busy = $state(false);

  #client: Client | undefined;
  #waiting: Opened | undefined;

  async open(): Promise<void> {
    await this.#start(async () => {
      this.#waiting = await openClient();
      return this.#waiting.status === 'ready' ? this.#waiting.client : undefined;
    });
  }

  /** Reprend la main sur l'autre onglet. */
  async useHere(): Promise<void> {
    await this.#start(async () => {
      const opened = this.#waiting ?? (await openClient());
      return opened.status === 'ready' ? opened.client : await opened.takeOver();
    });
  }

  async #start(open: () => Promise<Client | undefined>): Promise<void> {
    this.stage = 'opening';
    try {
      const client = await open();
      if (!client) {
        this.stage = 'elsewhere';
        return;
      }
      client.onStopped(() => {
        this.#waiting = undefined;
        this.stage = 'elsewhere';
      });
      this.account = await client.account();
      this.#client = client;
      this.stage = 'ready';
    } catch (error) {
      console.error(error);
      this.stage = 'unavailable';
    }
  }

  async register(name: string, password: string): Promise<Account> {
    return this.#ask((client) => client.register(name, password));
  }

  async login(id: string, password: string): Promise<void> {
    this.enter(await this.#ask((client) => client.login(id, password)));
  }

  async recover(id: string, code: string, newPassword: string): Promise<void> {
    this.enter(await this.#ask((client) => client.recover(id, code, newPassword)));
    this.notice = text.recover.done;
  }

  async confirmCode(): Promise<void> {
    this.account = await this.#ask((client) => client.confirmCode());
  }

  devices = () => this.#ask((client) => client.devices());
  disconnect = (id: string) => this.#ask((client) => client.disconnect(id));

  async logout(): Promise<void> {
    await this.#ask((client) => client.logout());
    this.account = null;
    this.#go('');
  }

  enter(account: Account): void {
    this.account = account;
    this.#go('');
  }

  /** La personne a suivi un lien, ou utilisé le bouton Précédent. */
  navigated(): void {
    this.route = location.hash;
    this.notice = '';
  }

  /** Remplace l'écran, sans qu'on puisse y revenir avec le bouton Précédent. */
  #go(route: Route): void {
    history.replaceState(null, '', route || location.pathname);
    this.route = route;
    this.notice = '';
  }

  async #ask<T>(request: (client: Client) => Promise<T>): Promise<T> {
    try {
      const answer = await request(this.#client!);
      // Chaque demande retente aussi l'enregistrement.
      if (this.account?.unsaved) this.account = await this.#client!.account();
      return answer;
    } catch (error) {
      if (error instanceof CoreError && error.code === 'session_revoked') {
        this.account = null;
        this.#go('#connexion');
        this.notice = messageFor(error.code, 'other');
      }
      throw error;
    }
  }
}

/** Le code d'une erreur du noyau. Toute autre erreur est un bug de l'interface. */
export function codeOf(error: unknown): string {
  if (error instanceof CoreError) return error.code;
  console.error(error);
  return 'unavailable';
}
