//! Le noyau, à l'écart de la page : ses calculs ne la bloquent pas.

import init, { Core, qr } from './pkg/messagerie_wasm.js';
import { DeviceStorage } from './storage.ts';
import type { Account, Client, Device, Draft, Message, News } from './types.ts';

const NAME = 'messagerie';
/** Le temps laissé à l'autre onglet pour finir ce qu'il fait. */
const TAKE_OVER_MILLISECONDS = 5_000;
/** Le serveur répond toujours au bout de 25 secondes : ensuite, il est perdu. */
const LONGEST_WAIT_MILLISECONDS = 30_000;
/** Le temps laissé à chaque autre demande. */
const LONGEST_REQUEST_MILLISECONDS = 30_000;
/** Une demande plus longue ne retient plus ce qui se fait sans réseau. */
const PATIENCE_MILLISECONDS = 300;
/** Après chaque échec, de plus en plus tard. */
const RETRY_SECONDS = [1, 2, 5, 10, 30];

const tabs = new BroadcastChannel(NAME);
let core: Core;

const methods = {
  /** `false` si un autre onglet tient déjà le compte. */
  async open(takeOver: boolean): Promise<boolean> {
    if (takeOver) {
      tabs.postMessage('stop');
      const signal = AbortSignal.timeout(TAKE_OVER_MILLISECONDS);
      // Un onglet figé en arrière-plan ne répond pas : on se passe de lui.
      await claim({ signal }).catch(() => claim({ steal: true }));
    } else if (!(await claim({ ifAvailable: true }))) {
      return false;
    }
    const [storage] = await Promise.all([DeviceStorage.open(), init()]);
    core = await Core.open(storage, limit);
    void follow();
    return true;
  },

  /** Reprend tout de suite, au lieu d'attendre une nouveauté ou le prochain essai. */
  hurry: (): void => pause.abort(),

  account: (): Account | null => JSON.parse(core.account()),

  async register(name: string, password: string, deviceName: string): Promise<Account> {
    await core.register(name, password, deviceName);
    pause.abort();
    return connected();
  },

  async confirmCode(): Promise<Account> {
    await core.confirmCode();
    return connected();
  },

  async login(id: string, password: string, deviceName: string): Promise<Account> {
    await core.login(id, password, deviceName);
    pause.abort();
    return connected();
  },

  async recover(
    id: string,
    code: string,
    newPassword: string,
    deviceName: string,
  ): Promise<Account> {
    await core.recover(id, code, newPassword, deviceName);
    pause.abort();
    return connected();
  },

  devices: async (): Promise<Device[]> => JSON.parse(await core.devices()),
  disconnect: (id: string): Promise<void> => core.disconnect(id),
  logout: (): Promise<void> => core.logout(),
  deleteAccount: (password: string): Promise<void> => core.deleteAccount(password),

  async renewRecoveryCode(password: string): Promise<Account> {
    await core.renewRecoveryCode(password);
    return connected();
  },

  invite: async (): Answered<'invite'> => JSON.parse(await core.invite()),
  qr: (text: string): boolean[][] => JSON.parse(qr(text)),
  openInvitation: async (secret: string): Answered<'openInvitation'> =>
    JSON.parse(await core.openInvitation(secret)),
  pendingInvitation: async (): Answered<'pendingInvitation'> =>
    JSON.parse(core.pendingInvitation()),
  forgetInvitation: (): Promise<void> => core.forgetInvitation(),
  acceptInvitation: (): Promise<string> => core.acceptInvitation(),
  setNickname: (id: string, nickname: string | null): Promise<void> =>
    core.setNickname(id, nickname),
  removeFriend: (id: string): Promise<void> => core.removeFriend(id),

  async send(id: string, draft: Draft): Promise<Message> {
    const message = await core.compose(id, JSON.stringify(draft));
    pause.abort();
    return JSON.parse(message);
  },

  async react(id: string, message: string, emoji: string | null): Promise<void> {
    await core.react(id, message, emoji);
    pause.abort();
  },

  async edit(id: string, message: string, text: string, replyTo: string | null): Promise<void> {
    await core.edit(id, message, text, replyTo);
    pause.abort();
  },

  async deleteForAll(id: string, message: string): Promise<void> {
    await core.deleteForAll(id, message);
    pause.abort();
  },

  async deleteForMe(id: string, message: string): Promise<void> {
    await core.deleteForMe(id, message);
    // Le serveur ne réveille que nos autres appareils : la liste est à relire ici.
    pause.abort();
  },

  find: async (id: string, messages: string[]): Answered<'find'> =>
    JSON.parse(await core.find(id, messages)),

  messages: async (id: string, before?: number): Answered<'messages'> =>
    JSON.parse(await core.messages(id, before)),
  markRead: (id: string): Promise<void> => core.markRead(id),
  discard: (id: string, message: string): Promise<void> => core.discard(id, message),
};

/**
 * Celles-ci se passent du réseau, et n'ont pas à l'attendre : un message pas
 * encore enregistré est perdu si la page se ferme.
 */
const LOCAL: ReadonlySet<keyof Methods> = new Set([
  'account',
  'confirmCode',
  'deleteForAll',
  'discard',
  'edit',
  'forgetInvitation',
  'hurry',
  'pendingInvitation',
  'qr',
  'react',
  'send',
]);

/** Coupées puis refaites après les autres, celles-ci donnent le même résultat. */
const REPEATABLE: ReadonlySet<keyof Methods> = new Set([
  'deleteForMe',
  'devices',
  'find',
  'markRead',
  'messages',
  'setNickname',
]);

type Answered<M extends keyof Client> = ReturnType<Client[M]>;
export type Methods = typeof methods;
export type Call = { id: number; method: keyof Methods; args: unknown[] };
export type Answer =
  | { id: number; result?: unknown; error?: string }
  | { news: News }
  | 'stopped';

self.onmessage = ({ data }: MessageEvent<Call>) => {
  if (LOCAL.has(data.method)) pass(data);
  else void alone(() => answer(data));
};

let queue: Promise<unknown> = Promise.resolve();

/** Le noyau ne supporte qu'un appel à la fois. */
function alone<T>(work: () => T | Promise<T>): Promise<T> {
  const done = queue.then(work);
  queue = done.catch(() => {});
  return done;
}

async function answer(call: Call): Promise<void> {
  const { id, method, args } = call;
  const run = async () => (methods[method] as (...args: unknown[]) => unknown)(...args);
  let answered: Answer;
  try {
    const result = await (REPEATABLE.has(method) ? unlessCut(run) : run());
    if (result === CUT) {
      void alone(() => answer(call));
      return;
    }
    answered = { id, result };
  } catch (error) {
    // Le noyau lance des codes. Le reste est un bug, ou un navigateur trop ancien.
    if (typeof error !== 'string') console.error(error);
    answered = { id, error: typeof error === 'string' ? error : 'unavailable' };
    // L'attente en cours ne sait peut-être pas encore que le réseau est tombé.
    if (error === 'network') pause.abort();
  }
  // D'abord ce qui a changé : l'écran est à jour quand la réponse arrive.
  if (core) publish();
  post(answered);
}

const CUT = Symbol('coupé');
/** Ce qui attend derrière le réseau depuis trop longtemps. */
const impatient = new Set<Call>();
/** La dernière demande du noyau au serveur : il n'en fait qu'une à la fois. */
let request = new AbortController();
/** Le travail en cours peut être coupé. */
let cuttable = false;

/** Répond sans attendre le réseau, quitte à couper ce qui s'en sert. */
function pass(call: Call): void {
  const patience = setTimeout(() => {
    impatient.add(call);
    cut();
  }, PATIENCE_MILLISECONDS);
  void alone(() => {
    clearTimeout(patience);
    impatient.delete(call);
    return answer(call);
  });
}

function cut(): void {
  if (cuttable && impatient.size) request.abort(CUT);
}

/** Pour le noyau, avant chaque demande au serveur. */
function limit(): AbortSignal {
  const current = (request = new AbortController());
  setTimeout(() => current.abort(), LONGEST_REQUEST_MILLISECONDS);
  // Le noyau travaillait entre deux demandes quand il fallait le couper.
  cut();
  return current.signal;
}

/** Rend `CUT` si ce travail a été coupé : il est à refaire, après les autres. */
async function unlessCut<T>(work: () => Promise<T>): Promise<T | typeof CUT> {
  cuttable = true;
  try {
    return await work();
  } catch (error) {
    if (error === 'network' && request.signal.reason === CUT) return CUT;
    throw error;
  } finally {
    cuttable = false;
  }
}

function post(answer: Answer): void {
  self.postMessage(answer);
}

let online = true;
let published = '';

type Told = Pick<News, 'messages' | 'changes' | 'reload'>;
const NOTHING: Told = { messages: [], changes: [], reload: [] };

/** Dit à la page ce qui a changé depuis la dernière fois. */
function publish({ messages, changes, reload }: Told = NOTHING): void {
  const state = `{"account":${core.account()},"conversations":${core.conversations()}}`;
  const told = messages.length || changes.length || reload.length;
  if (`${online}${state}` === published && !told) return;
  published = `${online}${state}`;
  post({ news: { ...JSON.parse(state), messages, changes, reload, online } });
}

/** L'attente en cours : d'une nouveauté, d'un compte, ou du prochain essai. */
let pause = new AbortController();

/** Reçoit et envoie, tant que l'app est ouverte. */
async function follow(): Promise<void> {
  for (let failures = 0; ; ) {
    // Avant de commencer : un message écrit pendant l'échange ne doit pas
    // attendre la nouveauté suivante.
    const { signal } = (pause = new AbortController());
    try {
      while (await alone(step));
      failures = 0;
      await news(signal);
    } catch (error) {
      if (signal.aborted) continue;
      if (typeof error !== 'string') console.error(error);
      await alone(() => {
        online = false;
        publish();
      });
      await elapsed(RETRY_SECONDS[failures] ?? RETRY_SECONDS.at(-1)!, signal);
      failures++;
    }
  }
}

/** Rend `true` s'il en reste. */
async function step(): Promise<boolean> {
  if (!methods.account()) return false;
  const synced = await unlessCut(() => core.sync());
  if (synced === CUT) return true;
  const { more, ...update } = JSON.parse(synced);
  online = true;
  publish(update);
  return more;
}

async function news(signal: AbortSignal): Promise<void> {
  const waiter = await alone(() => core.waiter(signal));
  if (!waiter) return aborted(signal);
  const lost = setTimeout(() => pause.abort(), LONGEST_WAIT_MILLISECONDS);
  await waiter.wait().finally(() => clearTimeout(lost));
}

function aborted(signal: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    if (signal.aborted) resolve();
    signal.addEventListener('abort', () => resolve());
  });
}

function elapsed(seconds: number, signal: AbortSignal): Promise<void> {
  const time = new Promise<void>((resolve) => setTimeout(resolve, 1_000 * seconds));
  return Promise.race([time, aborted(signal)]);
}

function connected(): Account {
  const account = methods.account();
  if (!account) throw new Error('aucun compte sur cet appareil');
  return account;
}

/**
 * Un seul onglet tient le compte à la fois : à deux, chacun effacerait ce que
 * l'autre vient d'enregistrer.
 */
function claim(options: LockOptions): Promise<boolean> {
  return new Promise((resolve, reject) => {
    let held = false;
    const holding = navigator.locks.request(NAME, options, async (lock) => {
      held = lock !== null;
      resolve(held);
      if (!held) return;
      await new Promise((asked) => (tabs.onmessage = asked));
      await queue;
      stop();
    });
    holding.catch((error) => {
      reject(error);
      if (held) stop();
    });
  });
}

/** La place est prise : plus rien ne doit être enregistré d'ici. */
function stop(): void {
  post('stopped');
  self.close();
}
