//! Le noyau, à l'écart de la page : ses calculs ne la bloquent pas.

import init, { Core, qr, type Arrival } from './pkg/messagerie_wasm.js';
import { photo } from '../lib/pictures.ts';
import { DeviceStorage } from './storage.ts';
import { Transfers, type Watch } from './transfers.ts';
import type {
  Account,
  Attachment,
  CallEnd,
  CallSignal,
  Client,
  Details,
  Device,
  Draft,
  Heard,
  KeptCall,
  Message,
  News,
  Prepared,
  Settings,
  Unsent,
} from './types.ts';

const NAME = 'messagerie';
/** À côté de ce que le noyau garde. */
const UNSENT = 'unsent';
const CALL = 'call';
/** Le temps laissé à l'autre onglet pour finir ce qu'il fait. */
const TAKE_OVER_MILLISECONDS = 5_000;
/** Le serveur répond toujours au bout de 25 secondes : ensuite, il est perdu. */
const LONGEST_WAIT_MILLISECONDS = 30_000;
/** Le temps laissé à chaque autre demande. */
const LONGEST_REQUEST_MILLISECONDS = 30_000;
/** Une demande plus longue ne retient plus ce qui se fait sans réseau. */
const PATIENCE_MILLISECONDS = 300;
/** Ni l'écoute des nouveautés : pendant ce temps, un appel ne sonnerait pas. */
const LISTENER_PATIENCE_MILLISECONDS = 2_000;
/** Après chaque échec, de plus en plus tard. */
const RETRY_SECONDS = [1, 2, 5, 10, 30];

const tabs = new BroadcastChannel(NAME);
let core: Core;
let storage: DeviceStorage;
/** Cet appareil, tant qu'il attend qu'un téléphone le fasse entrer. */
let arrival: Arrival | undefined;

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
    [storage] = await Promise.all([DeviceStorage.open(), init()]);
    core = await Core.open(storage, limit);
    void follow();
    return true;
  },

  /** Reprend tout de suite, au lieu d'attendre une nouveauté ou le prochain essai. */
  hurry(): void {
    pause.abort();
    comeBack();
  },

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

  async arrive(deviceName: string): Answered<'arrive'> {
    arrival?.free();
    arrival = undefined;
    arrival = await core.arrive(deviceName);
    return JSON.parse(arrival.shown());
  },

  async collect(): Promise<Account | null> {
    if (!arrival || !(await core.collect(arrival))) return null;
    arrival.free();
    arrival = undefined;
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

  scheduled: async (id: string): Answered<'scheduled'> => JSON.parse(await core.scheduled(id)),
  scheduledHere: async (id: string): Answered<'scheduledHere'> =>
    JSON.parse(await core.scheduledHere(id)),

  async reschedule(id: string, message: string, draft: Draft): Promise<void> {
    await core.reschedule(id, message, JSON.stringify(draft));
    // Comme pour `deleteForMe`.
    pause.abort();
  },

  async unschedule(id: string, message: string): Promise<void> {
    await core.unschedule(id, message);
    pause.abort();
  },

  async keepUnsent(unsent: Unsent[]): Promise<void> {
    await keep(UNSENT, unsent.length ? unsent : null);
  },
  unsent: async (): Promise<Unsent[]> => (await kept(UNSENT)) ?? [],

  signal: (id: string, call: string, signal: CallSignal): Promise<void> =>
    core.signal(id, call, JSON.stringify(signal)),
  /** Sans importance : coupé dès qu'autre chose attend, et jamais refait. */
  async typing(id: string): Promise<void> {
    if (online) await unlessCut(() => core.typing(id));
  },
  async setTimer(id: string, lasts: number | null): Promise<void> {
    await core.setTimer(id, lasts);
    pause.abort();
  },
  settings: async (): Answered<'settings'> => JSON.parse(await core.settings()),
  async changeSettings({ presence, keep }: Partial<Settings>): Promise<void> {
    const forever = keep === null ? 0 : keep;
    await core.changeSettings(JSON.stringify({ presence, keep: forever }));
    // Comme pour `deleteForMe`.
    pause.abort();
  },
  relay: async (): Answered<'relay'> => JSON.parse(await core.relay()),
  async logCall(id: string, call: string, ended: CallEnd): Promise<void> {
    await core.logCall(id, call, JSON.stringify(ended));
    pause.abort();
  },
  keepCall: (call: KeptCall | null): Promise<void> => keep(CALL, call),

  find: async (id: string, messages: string[]): Answered<'find'> =>
    JSON.parse(await core.find(id, messages)),

  messages: async (id: string, before?: number): Answered<'messages'> =>
    JSON.parse(await core.messages(id, before)),
  markRead: (id: string): Promise<void> => core.markRead(id),
  discard: (id: string, message: string): Promise<void> => core.discard(id, message),
  storageUse: async (): Answered<'storageUse'> => JSON.parse(await core.storageUse()),
  pushKey: async (): Promise<string | null> => (await core.pushKey()) ?? null,
  subscribe: (endpoint: string, auth: string): Promise<void> => core.subscribe(endpoint, auth),
  unsubscribe: (): Promise<void> => core.unsubscribe(),
};

async function keep(name: string, value: object | null): Promise<void> {
  // Le compte vient de partir, et tout ce qu'il gardait avec lui.
  if (!methods.account()) return;
  const written = value ? new TextEncoder().encode(JSON.stringify(value)) : undefined;
  await storage.write(new Map([[name, written]]));
}

async function kept(name: string) {
  const written = await storage.read(name);
  return written && JSON.parse(new TextDecoder().decode(written));
}

const transfers = new Transfers({
  files: (limit) => soon(() => core.files(limit)),
  async comeback(failures, signal) {
    // L'attente en cours ne sait peut-être pas encore que le réseau est tombé.
    pause.abort();
    await elapsed(retryAfter(failures), AbortSignal.any([signal, back.signal]));
  },
});

/** Celles-ci se passent du noyau : le reste continue pendant ce temps. */
const asides = {
  photo: (_: Watch, file: File): Promise<Prepared | null> => photo(file),
  upload: (
    watch: Watch,
    id: string,
    blob: Blob,
    name: string,
    details: Details,
  ): Promise<Attachment> => transfers.upload(watch, id, blob, name, details),
  download: (watch: Watch, file: Attachment): Promise<Blob> => transfers.download(watch, file),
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
  'keepCall',
  'keepUnsent',
  'logCall',
  'pendingInvitation',
  'qr',
  'react',
  'scheduledHere',
  'send',
  'setTimer',
  'unsent',
]);

/** Celle-ci se sert du réseau, mais quelqu'un attend au bout. */
const URGENT: keyof Methods = 'signal';

/** Coupées puis refaites après les autres, celles-ci donnent le même résultat. */
const REPEATABLE: ReadonlySet<keyof Methods> = new Set([
  'changeSettings',
  'deleteForMe',
  'devices',
  'find',
  'markRead',
  'messages',
  'pushKey',
  'relay',
  'scheduled',
  'setNickname',
  'settings',
  'storageUse',
  'subscribe',
  'unsubscribe',
]);

type Answered<M extends keyof Client> = ReturnType<Client[M]>;
export type Methods = typeof methods;
export type Asides = typeof asides;
export type Call = { id: number; method: keyof Methods; args: unknown[] };
export type Aside = { id: number; aside: keyof Asides; args: unknown[] };
export type Cancel = { cancel: number };
export type Answer =
  | { id: number; result?: unknown; error?: string }
  | { id: number; progress: number }
  | { news: News }
  | 'stopped';

self.onmessage = ({ data }: MessageEvent<Call | Aside | Cancel>) => {
  if ('cancel' in data) running.get(data.cancel)?.abort();
  else if ('aside' in data) void aside(data);
  else if (LOCAL.has(data.method) || data.method === URGENT) void soon(() => answer(data));
  else void alone(() => answer(data));
};

/** Ce qui se fait à côté, et peut être arrêté. */
const running = new Map<number, AbortController>();

async function aside({ id, aside, args }: Aside): Promise<void> {
  const cancel = new AbortController();
  running.set(id, cancel);
  const watch: Watch = {
    signal: cancel.signal,
    onProgress: (progress) => post({ id, progress }),
  };
  try {
    const work = asides[aside] as (watch: Watch, ...args: unknown[]) => Promise<unknown>;
    post({ id, result: await work(watch, ...args) });
  } catch (error) {
    post({ id, error: cancel.signal.aborted ? 'cancelled' : codeOf(error) });
  } finally {
    running.delete(id);
  }
}

/** Le noyau lance des codes. Le reste est un bug, ou un navigateur trop ancien. */
function codeOf(error: unknown): string {
  if (typeof error === 'string') return error;
  console.error(error);
  return 'unavailable';
}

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
    answered = { id, error: codeOf(error) };
    // L'attente en cours ne sait peut-être pas encore que le réseau est tombé.
    if (error === 'network') pause.abort();
  }
  // D'abord ce qui a changé : l'écran est à jour quand la réponse arrive.
  if (core) publish();
  post(answered);
}

const CUT = Symbol('coupé');
/** Ce qui attend derrière le réseau depuis trop longtemps. */
const impatient = new Set<object>();
/** La dernière demande du noyau au serveur : il n'en fait qu'une à la fois. */
let request = new AbortController();
/** Le travail en cours peut être coupé. */
let cuttable = false;

/** Comme `alone`, sans attendre le réseau, quitte à couper ce qui s'en sert. */
function soon<T>(work: () => T | Promise<T>, longest = PATIENCE_MILLISECONDS): Promise<T> {
  const patience = setTimeout(() => {
    impatient.add(work);
    cut();
  }, longest);
  return alone(() => {
    clearTimeout(patience);
    impatient.delete(work);
    return work();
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

type Told = Pick<News, 'messages' | 'changes' | 'reload' | 'signals'>;
const NOTHING: Told = { messages: [], changes: [], reload: [], signals: [] };

/** Dit à la page ce qui a changé depuis la dernière fois. */
function publish(told: Told = NOTHING): void {
  const state = `{"account":${core.account()},"conversations":${core.conversations()}}`;
  const something = Object.values(told).some((list) => list.length);
  if (`${online}${state}` === published && !something) return;
  published = `${online}${state}`;
  post({ news: { ...JSON.parse(state), ...told, online } });
}

/** Interrompt les transferts qui attendent le retour du réseau. */
let back = new AbortController();

function comeBack(): void {
  back.abort();
  back = new AbortController();
}

const retryAfter = (failures: number): number =>
  RETRY_SECONDS[failures] ?? RETRY_SECONDS.at(-1)!;

/** L'attente en cours : d'une nouveauté, d'un compte, ou du prochain essai. */
let pause = new AbortController();

/** Reçoit et envoie, tant que l'app est ouverte. */
async function follow(): Promise<void> {
  let called = false;
  for (let failures = 0; ; ) {
    // Avant de commencer : un message écrit pendant l'échange ne doit pas
    // attendre la nouveauté suivante.
    const { signal } = (pause = new AbortController());
    try {
      // L'appel d'un ami n'attend pas derrière une longue demande.
      let more = await (called ? soon(step) : soon(step, LISTENER_PATIENCE_MILLISECONDS));
      if (called) await soon(hear);
      called = false;
      while (more) more = await soon(step, LISTENER_PATIENCE_MILLISECONDS);
      failures = 0;
      called = await news(signal);
    } catch (error) {
      called = false;
      if (signal.aborted) continue;
      if (typeof error !== 'string') console.error(error);
      await alone(() => {
        online = false;
        publish();
      });
      await elapsed(retryAfter(failures++), signal);
    }
  }
}

/** Rend `true` s'il en reste. */
async function step(): Promise<boolean> {
  if (!methods.account()) return false;
  const synced = await unlessCut(() => core.sync());
  if (synced === CUT) return true;
  const { more, ...update } = JSON.parse(synced);
  const logged = !settled && (await settle());
  settled = true;
  if (!online) comeBack();
  online = true;
  publish({ ...NOTHING, ...update });
  return more || logged;
}

/** L'appel que la dernière page n'a pas fini a sa ligne. */
let settled = false;

/** Rend `true` si cette ligne est à envoyer. */
async function settle(): Promise<boolean> {
  const call: KeptCall | undefined = await kept(CALL);
  if (!call) return false;
  const { conversation, call: id, video, answeredAt, lastSeen } = call;
  const ended: CallEnd =
    answeredAt === null
      ? { video, outcome: 'missed', seconds: 0 }
      : { video, outcome: 'answered', seconds: Math.max(0, Math.round(lastSeen - answeredAt)) };
  // Plus amis : il n'y a plus où l'écrire.
  const logged = await core.logCall(conversation, id, JSON.stringify(ended)).then(
    () => true,
    () => false,
  );
  await keep(CALL, null);
  return logged;
}

/** Ce que les appareils des amis viennent de dire. */
async function hear(): Promise<void> {
  const signals: Heard[] = JSON.parse(await core.signals());
  if (signals.length) publish({ ...NOTHING, signals });
}

/** Rend `true` si un signal d'appel attend. */
async function news(signal: AbortSignal): Promise<boolean> {
  const waiter = await soon(() => core.waiter(signal));
  if (!waiter) return aborted(signal).then(() => false);
  const lost = setTimeout(() => pause.abort(), LONGEST_WAIT_MILLISECONDS);
  return waiter.wait().finally(() => clearTimeout(lost));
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
