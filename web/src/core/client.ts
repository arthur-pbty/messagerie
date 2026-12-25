//! Le noyau vu de la page : chaque demande part au Worker, qui y répond.

import { deviceName } from '../lib/device-name.ts';
import { film } from '../lib/pictures.ts';
import {
  CoreError,
  type Account,
  type Client,
  type News,
  type Opened,
  type Watched,
} from './types.ts';
import type { Answer, Aside, Asides, Call, Cancel, Methods } from './worker.ts';

/** Rejette avec `unavailable` si l'app ne peut pas démarrer dans ce navigateur. */
export async function openClient(): Promise<Opened> {
  const connection = new Connection();
  if (await connection.open(false)) return { status: 'ready', client: client(connection) };
  return {
    status: 'elsewhere',
    async takeOver() {
      await connection.open(true);
      return client(connection);
    },
  };
}

function client(connection: Connection): Client {
  const device = deviceName(navigator.userAgent, navigator.maxTouchPoints);
  // Le réseau ou la personne revient : inutile d'attendre le prochain essai.
  const hurry = () => connection.call('hurry').catch(() => {});
  window.addEventListener('online', hurry);
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') void hurry();
  });
  return {
    account: () => connection.call('account'),
    register: (name, password) => keep(connection.call('register', name, password, device)),
    confirmCode: () => connection.call('confirmCode'),
    login: (id, password) => keep(connection.call('login', id, password, device)),
    arrive: () => connection.call('arrive', device),
    collect: () => keep(connection.call('collect')),
    recover: (id, code, password) => keep(connection.call('recover', id, code, password, device)),
    devices: () => connection.call('devices'),
    disconnect: (id) => connection.call('disconnect', id),
    logout: () => connection.call('logout'),
    deleteAccount: (password) => connection.call('deleteAccount', password),
    renewRecoveryCode: (password) => connection.call('renewRecoveryCode', password),
    invite: () => connection.call('invite'),
    qr: (text) => connection.call('qr', text),
    openInvitation: (secret) => connection.call('openInvitation', secret),
    pendingInvitation: () => connection.call('pendingInvitation'),
    forgetInvitation: () => connection.call('forgetInvitation'),
    acceptInvitation: () => connection.call('acceptInvitation'),
    setNickname: (id, nickname) => connection.call('setNickname', id, nickname),
    removeFriend: (id) => connection.call('removeFriend', id),
    send: (id, draft) => connection.call('send', id, draft),
    react: (id, message, emoji) => connection.call('react', id, message, emoji),
    edit: (id, message, text, replyTo) => connection.call('edit', id, message, text, replyTo),
    deleteForAll: (id, message) => connection.call('deleteForAll', id, message),
    deleteForMe: (id, message) => connection.call('deleteForMe', id, message),
    find: (id, messages) => connection.call('find', id, messages),
    messages: (id, before) => connection.call('messages', id, before),
    markRead: (id) => connection.call('markRead', id),
    discard: (id, message) => connection.call('discard', id, message),
    scheduled: (id) => connection.call('scheduled', id),
    scheduledHere: (id) => connection.call('scheduledHere', id),
    reschedule: (id, message, draft) => connection.call('reschedule', id, message, draft),
    unschedule: (id, message) => connection.call('unschedule', id, message),
    keepUnsent: (unsent) => connection.call('keepUnsent', unsent),
    unsent: () => connection.call('unsent'),
    prepare: async (file, asIs = false) =>
      (asIs ? null : await connection.aside('photo', {}, file).catch(() => null)) ??
      (await film(file)) ?? { blob: file, name: file.name, details: { kind: 'file' } },
    upload: (id, { blob, name, details }, watched) =>
      connection.aside('upload', watched, id, blob, name, details),
    download: (file, watched) => connection.aside('download', watched, file),
    signal: (id, call, signal) => connection.call('signal', id, call, signal),
    typing: (id) => connection.call('typing', id),
    setTimer: (id, lasts) => connection.call('setTimer', id, lasts),
    settings: () => connection.call('settings'),
    changeSettings: (change) => connection.call('changeSettings', change),
    relay: () => connection.call('relay'),
    logCall: (id, call, ended) => connection.call('logCall', id, call, ended),
    keepCall: (kept) => connection.call('keepCall', kept),
    storageUse: () => connection.call('storageUse'),
    pushKey: () => connection.call('pushKey'),
    subscribe: (endpoint, auth) => connection.call('subscribe', endpoint, auth),
    unsubscribe: () => connection.call('unsubscribe'),
    onNews: (callback) => connection.onNews(callback),
    onStopped: (callback) => connection.onStopped(callback),
  };
}

/**
 * Sans cette demande, le navigateur peut effacer nos données quand il manque de
 * place. Il est libre de refuser.
 */
async function keep<A extends Account | null>(connecting: Promise<A>): Promise<A> {
  const account = await connecting;
  if (account) navigator.storage.persist().catch(() => {});
  return account;
}

type Result<M extends keyof Methods> = Awaited<ReturnType<Methods[M]>>;
type Pending = {
  resolve(result: unknown): void;
  reject(error: CoreError): void;
  onProgress?: Watched['onProgress'];
};
type Rest<T> = T extends (watch: never, ...rest: infer R) => unknown ? R : never;

class Connection {
  private readonly worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
  private readonly pending = new Map<number, Pending>();
  private calls = 0;
  /** Pourquoi le Worker ne répondra plus. */
  private ended: 'stopped' | 'unavailable' | undefined;
  private whenStopped = () => {};
  private whenNews: ((news: News) => void) | undefined;
  private readonly unheard: News[] = [];

  constructor() {
    this.worker.onmessage = ({ data }: MessageEvent<Answer>) => this.receive(data);
    // Sans cela, une demande en cours pendant une panne attendrait pour toujours.
    this.worker.onerror = () => this.end('unavailable');
  }

  async open(takeOver: boolean): Promise<boolean> {
    try {
      return await this.call('open', takeOver);
    } catch (error) {
      // Libère la place : l'app peut être rouverte ici, ou dans un autre onglet.
      this.end('unavailable');
      throw error;
    }
  }

  call<M extends keyof Methods>(method: M, ...args: Parameters<Methods[M]>): Promise<Result<M>> {
    return this.ask((id): Call => ({ id, method, args }));
  }

  /** Pour ce qui peut durer, être suivi et arrêté. */
  async aside<A extends keyof Asides>(
    aside: A,
    { signal, onProgress }: Watched,
    ...args: Rest<Asides[A]>
  ): Promise<Awaited<ReturnType<Asides[A]>>> {
    signal?.throwIfAborted();
    let cancel: Cancel | undefined;
    const stop = () => this.worker.postMessage(cancel);
    signal?.addEventListener('abort', stop);
    try {
      const message = (id: number): Aside => {
        cancel = { cancel: id };
        return { id, aside, args };
      };
      return await this.ask<Awaited<ReturnType<Asides[A]>>>(message, onProgress);
    } catch (error) {
      signal?.throwIfAborted();
      throw error;
    } finally {
      signal?.removeEventListener('abort', stop);
    }
  }

  private ask<T>(message: (id: number) => Call | Aside, onProgress?: Pending['onProgress']) {
    return new Promise<T>((resolve, reject) => {
      if (this.ended) {
        reject(new CoreError(this.ended));
        return;
      }
      const id = this.calls++;
      this.pending.set(id, { resolve: resolve as Pending['resolve'], reject, onProgress });
      this.worker.postMessage(message(id));
    });
  }

  onStopped(callback: () => void): void {
    this.whenStopped = callback;
    if (this.ended === 'stopped') callback();
  }

  onNews(callback: (news: News) => void): void {
    this.whenNews = callback;
    for (const news of this.unheard.splice(0)) callback(news);
  }

  private receive(answer: Answer): void {
    if (answer === 'stopped') {
      this.end('stopped');
      this.whenStopped();
      return;
    }
    if ('news' in answer) {
      if (this.whenNews) this.whenNews(answer.news);
      else this.unheard.push(answer.news);
      return;
    }
    const pending = this.pending.get(answer.id);
    if ('progress' in answer) {
      pending?.onProgress?.(answer.progress);
      return;
    }
    this.pending.delete(answer.id);
    if (answer.error) pending?.reject(new CoreError(answer.error));
    else pending?.resolve(answer.result);
  }

  private end(reason: 'stopped' | 'unavailable'): void {
    this.ended ??= reason;
    this.worker.terminate();
    for (const { reject } of this.pending.values()) reject(new CoreError(this.ended));
    this.pending.clear();
  }
}
