//! Prévenir cet appareil quand l'app est fermée.

import type { Client } from '../core/types.ts';

/** `silent` : ce serveur ou ce navigateur ne sait pas le faire. `install` : un iPhone,
 * où l'app doit d'abord être sur l'écran d'accueil. */
type State = 'silent' | 'install' | 'blocked' | 'off' | 'on';

/** Ce que la personne a répondu, sur cet appareil. */
const ANSWER = 'notifications';
const WORKER = '/push-worker.js';

export class Notify {
  state = $state<State>('silent');
  /** Elle a déjà dit oui, ou « Plus tard ». */
  answered = $state(localStorage.getItem(ANSWER) !== null);

  /** Demandée d'avance : Safari n'accepte de demander l'autorisation qu'aussitôt après
   * un clic. */
  #key: Uint8Array<ArrayBuffer> | undefined;
  readonly #ask: <T>(request: (client: Client) => Promise<T>) => Promise<T>;

  constructor(ask: <T>(request: (client: Client) => Promise<T>) => Promise<T>) {
    this.#ask = ask;
  }

  /** À l'ouverture. Le serveur a pu perdre notre abonnement, ou le navigateur le changer. */
  async open(): Promise<void> {
    const key = await this.#ask((client) => client.pushKey());
    if (!key) return void (this.state = 'silent');
    if (!('PushManager' in window && 'Notification' in window && 'serviceWorker' in navigator)) {
      return void (this.state = needsInstalling() ? 'install' : 'silent');
    }
    this.#key = decode(key);
    if (Notification.permission === 'denied') return void (this.state = 'blocked');
    const wanted = localStorage.getItem(ANSWER) === 'oui' && Notification.permission === 'granted';
    this.state = wanted ? 'on' : 'off';
    if (wanted) await this.#subscribe();
  }

  /** Juste après un clic. */
  async turnOn(): Promise<void> {
    const permission = await Notification.requestPermission();
    if (permission !== 'granted') {
      if (permission === 'denied') this.state = 'blocked';
      return;
    }
    await this.#subscribe();
    this.#answer('oui');
    this.state = 'on';
  }

  async turnOff(): Promise<void> {
    await this.#ask((client) => client.unsubscribe());
    this.#answer('non');
    this.state = 'off';
    await this.#drop();
  }

  later(): void {
    this.#answer('non');
  }

  /** Le compte n'est plus sur cet appareil : le serveur l'a déjà oublié. */
  async forget(): Promise<void> {
    localStorage.removeItem(ANSWER);
    this.answered = false;
    this.state = 'silent';
    await this.#drop();
  }

  /** L'app est sous les yeux : il n'y a plus rien à annoncer. */
  async seen(): Promise<void> {
    const registration = await navigator.serviceWorker?.getRegistration();
    for (const shown of (await registration?.getNotifications()) ?? []) shown.close();
  }

  #answer(answer: 'oui' | 'non'): void {
    localStorage.setItem(ANSWER, answer);
    this.answered = true;
  }

  async #subscribe(): Promise<void> {
    const applicationServerKey = this.#key!;
    await navigator.serviceWorker.register(WORKER);
    const { pushManager } = await navigator.serviceWorker.ready;
    let subscription = await pushManager.getSubscription();
    // Pris avec la clé d'un autre serveur : il ne marchera plus.
    if (subscription && !same(subscription.options.applicationServerKey, applicationServerKey)) {
      await subscription.unsubscribe();
      subscription = null;
    }
    subscription ??= await pushManager.subscribe({ userVisibleOnly: true, applicationServerKey });
    const { endpoint, keys } = subscription.toJSON();
    await this.#ask((client) => client.subscribe(endpoint!, keys!.auth!));
  }

  async #drop(): Promise<void> {
    const registration = await navigator.serviceWorker?.getRegistration();
    const subscription = await registration?.pushManager?.getSubscription();
    await subscription?.unsubscribe();
  }
}

/** Un iPhone ou un iPad, dans Safari plutôt que sur l'écran d'accueil. */
function needsInstalling(): boolean {
  const { userAgent, maxTouchPoints } = navigator;
  const apple = /iPhone|iPad/.test(userAgent) || (/Macintosh/.test(userAgent) && maxTouchPoints > 1);
  return apple && !matchMedia('(display-mode: standalone)').matches;
}

function same(one: ArrayBuffer | null, other: Uint8Array): boolean {
  const bytes = new Uint8Array(one ?? []);
  return bytes.length === other.length && bytes.every((byte, place) => byte === other[place]);
}

/** Du base64url. */
function decode(key: string): Uint8Array<ArrayBuffer> {
  const text = atob(key.replaceAll('-', '+').replaceAll('_', '/'));
  return Uint8Array.from(text, (letter) => letter.charCodeAt(0));
}
