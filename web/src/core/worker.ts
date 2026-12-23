//! Le noyau, à l'écart de la page : ses calculs ne la bloquent pas.

import init, { Core } from './pkg/messagerie_wasm.js';
import { DeviceStorage } from './storage.ts';
import type { Account, Device } from './types.ts';

const NAME = 'messagerie';
/** Le temps laissé à l'autre onglet pour finir ce qu'il fait. */
const TAKE_OVER_MILLISECONDS = 5_000;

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
    core = await Core.open(storage);
    return true;
  },

  account: (): Account | null => JSON.parse(core.account()),

  async register(name: string, password: string, deviceName: string): Promise<Account> {
    await core.register(name, password, deviceName);
    return connected();
  },

  async confirmCode(): Promise<Account> {
    await core.confirmCode();
    return connected();
  },

  async login(id: string, password: string, deviceName: string): Promise<Account> {
    await core.login(id, password, deviceName);
    return connected();
  },

  async recover(
    id: string,
    code: string,
    newPassword: string,
    deviceName: string,
  ): Promise<Account> {
    await core.recover(id, code, newPassword, deviceName);
    return connected();
  },

  devices: async (): Promise<Device[]> => JSON.parse(await core.devices()),
  disconnect: (id: string): Promise<void> => core.disconnect(id),
  logout: (): Promise<void> => core.logout(),
};

export type Methods = typeof methods;
export type Call = { id: number; method: keyof Methods; args: unknown[] };
export type Answer = { id: number; result?: unknown; error?: string } | 'stopped';

// Le noyau ne supporte qu'un appel à la fois.
let queue = Promise.resolve();
self.onmessage = ({ data }: MessageEvent<Call>) => {
  queue = queue.then(() => answer(data));
};

async function answer({ id, method, args }: Call): Promise<void> {
  try {
    const run = methods[method] as (...args: unknown[]) => unknown;
    send({ id, result: await run(...args) });
  } catch (error) {
    // Le noyau lance des codes. Le reste est un bug, ou un navigateur trop ancien.
    if (typeof error !== 'string') console.error(error);
    send({ id, error: typeof error === 'string' ? error : 'unavailable' });
  }
}

function send(answer: Answer): void {
  self.postMessage(answer);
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
  send('stopped');
  self.close();
}
