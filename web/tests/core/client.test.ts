import { afterEach, expect, test, vi } from 'vitest';
import { commands } from 'vitest/browser';
import type { Client } from '../../src/core/types.ts';
import init, { Core } from '../../src/core/pkg/messagerie_wasm.js';
import { DeviceStorage } from '../../src/core/storage.ts';
import { openTab, resetBrowser, type Tab } from './tab.ts';

const PASSWORD = 'trois chats dorment';
const SERVER = '**/v1/**';
const ONE_DEVICE = '**/v1/devices/*';
const EXTRACTABLE_KEY = 'clé extractible';

afterEach(async () => {
  vi.restoreAllMocks();
  await resetBrowser();
});

async function ready(tab: Tab): Promise<Client> {
  const opened = await tab.openClient();
  if (opened.status !== 'ready') throw new Error("l'app est ouverte dans un autre onglet");
  return opened.client;
}

async function waiting(tab: Tab): Promise<() => Promise<Client>> {
  const opened = await tab.openClient();
  if (opened.status !== 'elsewhere') throw new Error('aucun autre onglet ne tient le compte');
  return opened.takeOver;
}

test('account survives a reload', async () => {
  const tab = await openTab();
  const client = await ready(tab);
  expect(await client.account()).toBeNull();
  const account = await client.register('Léa', PASSWORD);
  expect(account.name).toBe('Léa');
  expect(account.id).toMatch(/^[0-9A-Z]{4}(-[0-9A-Z]{4})+$/);
  tab.close();

  const reopened = await ready(await openTab());
  expect(await reopened.account()).toEqual(account);
  expect(await reopened.devices()).toHaveLength(1);
});

test('code stays until confirmed', async () => {
  const tab = await openTab();
  const { unconfirmedCode } = await (await ready(tab)).register('Léa', PASSWORD);
  expect(unconfirmedCode).toMatch(/^[0-9A-Z]{4}(-[0-9A-Z]{4}){5}$/);
  tab.close();

  const second = await openTab();
  const client = await ready(second);
  expect((await client.account())?.unconfirmedCode).toBe(unconfirmedCode);
  expect((await client.confirmCode()).unconfirmedCode).toBeNull();
  second.close();

  const reopened = await ready(await openTab());
  expect((await reopened.account())?.unconfirmedCode).toBeNull();
});

test('the same account opens on another device, then changes its password', async () => {
  const first = await openTab();
  const { id, unconfirmedCode } = await (await ready(first)).register('Léa', PASSWORD);
  first.close();
  await resetBrowser();

  const client = await ready(await openTab());
  const connected = { id, name: 'Léa', unconfirmedCode: null, unsaved: false };
  expect(await client.login(id, PASSWORD)).toEqual(connected);
  expect(await client.devices()).toHaveLength(2);
  const recovered = await client.recover(id, unconfirmedCode!, 'quatre chiens courent');
  expect(recovered).toEqual(connected);
  await client.logout();
  expect(await client.account()).toBeNull();
  await expect(client.login(id, PASSWORD)).rejects.toMatchObject({ code: 'invalid_credentials' });
});

test('closing the page at the end of a password change keeps this device', async () => {
  const tab = await openTab();
  const client = await ready(tab);
  const { id, unconfirmedCode } = await client.register('Léa', PASSWORD);
  await commands.hold(ONE_DEVICE);
  try {
    client.recover(id, unconfirmedCode!, 'quatre chiens courent').catch(() => {});
    await commands.isHeld(ONE_DEVICE);
    tab.close();
  } finally {
    await commands.unblock(ONE_DEVICE);
  }
  expect(await (await ready(await openTab())).devices()).toHaveLength(1);
});

test('stored state is unreadable', async () => {
  const client = await ready(await openTab());
  const { id, unconfirmedCode } = await client.register('Théophile', PASSWORD);

  const stored = await everythingStored();
  expect(stored.length).toBeGreaterThan(100);
  expect(stored).not.toContain(EXTRACTABLE_KEY);
  const secrets = ['Théophile', id, unconfirmedCode!, PASSWORD, 'token'];
  for (const secret of secrets.flatMap((text) => [text, text.replaceAll('-', '')])) {
    expect(stored.includes(latin1(new TextEncoder().encode(secret)))).toBe(false);
  }
});

test('revoked session clears this device', async () => {
  const tab = await openTab();
  const client = await ready(tab);
  const { id } = await client.register('Léa', PASSWORD);

  await init();
  const elsewhere = await Core.open(nowhere);
  await elsewhere.login(id, PASSWORD, 'Un autre appareil');
  const [, lost] = JSON.parse(await elsewhere.devices());
  await elsewhere.disconnect(lost.id);

  await expect(client.devices()).rejects.toMatchObject({ code: 'session_revoked' });
  expect(await client.account()).toBeNull();
  expect(await storedNames()).toEqual(['owner']);
  tab.close();
  expect(await (await ready(await openTab())).account()).toBeNull();
});

test('a full disk is reported', async () => {
  const client = await ready(await openTab());
  const owner = await stored('owner');
  // Une écriture refusée, quelle qu'en soit la raison, arrive au même endroit.
  await store('owner', 'un autre onglet');
  expect((await client.register('Léa', PASSWORD)).unsaved).toBe(true);
  expect(await storedNames()).toEqual(['owner']);

  await store('owner', owner);
  await client.devices();
  expect((await client.account())?.unsaved).toBe(false);
  expect(await storedNames()).toContain('state');
});

test('a frozen tab cannot write over the new one', async () => {
  const frozen = await DeviceStorage.open();
  await frozen.write(new Map([['state', bytes('avant')]]));
  const current = await DeviceStorage.open();
  await current.write(new Map([['state', bytes('après')]]));

  await expect(frozen.write(new Map([['state', bytes('trop tard')]]))).rejects.toThrow();
  await expect(frozen.replace(new Map())).rejects.toThrow();
  expect(await current.read('state')).toEqual(bytes('après'));
});

test('a full device still opens, then saves once there is room', async () => {
  await (await DeviceStorage.open()).write(new Map([['state', bytes('avant')]]));
  // `add` échoue sur ce qui existe déjà : toute la transaction est annulée.
  const full = vi.spyOn(IDBObjectStore.prototype, 'put').mockImplementation(function (
    this: IDBObjectStore,
    value,
    key,
  ) {
    return this.add(value, key);
  });
  const storage = await DeviceStorage.open();
  expect(await storage.read('state')).toEqual(bytes('avant'));
  await expect(storage.write(new Map([['state', bytes('perdu')]]))).rejects.toThrow();

  full.mockRestore();
  await storage.write(new Map([['state', bytes('après')]]));
  expect(await storage.read('state')).toEqual(bytes('après'));
});

test('a swapped record is refused', async () => {
  const storage = await DeviceStorage.open();
  await storage.write(new Map([['a', bytes('un')], ['b', bytes('deux')]]));
  const [a, b] = [await stored('a'), await stored('b')];
  await store('a', b);
  await store('b', a);
  expect([await storage.read('a'), await storage.read('b')]).toEqual([undefined, undefined]);
  await store('a', a);
  expect(await storage.read('a')).toEqual(bytes('un'));
});

test('replacing leaves nothing behind, not even the key', async () => {
  const storage = await DeviceStorage.open();
  await storage.write(new Map([['a', bytes('un')], ['b', bytes('deux')]]));
  const old = await stored('a');
  await storage.replace(new Map([['c', bytes('trois')]]));
  expect(await storedNames()).toEqual(['c', 'key', 'owner']);
  await store('a', old);
  expect(await storage.read('a')).toBeUndefined();
  expect(await storage.read('c')).toEqual(bytes('trois'));

  await storage.write(new Map([['c', undefined]]));
  expect(await storage.read('c')).toBeUndefined();
});

test('network failure keeps this device', async () => {
  const client = await ready(await openTab());
  const account = await client.register('Léa', PASSWORD);
  await commands.block(SERVER);
  try {
    await expect(client.devices()).rejects.toMatchObject({ code: 'network' });
    expect(await client.account()).toEqual(account);
  } finally {
    await commands.unblock(SERVER);
  }
  expect(await client.devices()).toHaveLength(1);
});

test('simultaneous calls are queued', async () => {
  const client = await ready(await openTab());
  await client.register('Léa', PASSWORD);
  const answers = await Promise.all(Array.from({ length: 5 }, () => client.devices()));
  expect(answers.map((devices) => devices.length)).toEqual([1, 1, 1, 1, 1]);
});

test('second tab waits, then takes over', async () => {
  const first = await ready(await openTab());
  const account = await first.register('Léa', PASSWORD);
  const stopped = new Promise<void>((resolve) => first.onStopped(resolve));

  const takeOver = await waiting(await openTab());
  expect(await first.devices()).toHaveLength(1);
  const second = await takeOver();
  await stopped;
  expect(await second.account()).toEqual(account);
  expect(await second.devices()).toHaveLength(1);
  await expect(first.account()).rejects.toMatchObject({ code: 'stopped' });
});

test('taking over waits for what the first tab is doing', async () => {
  const first = await ready(await openTab());
  const takeOver = await waiting(await openTab());
  const registering = first.register('Léa', PASSWORD);
  const second = await takeOver();
  expect(await second.account()).toEqual(await registering);
});

test('a frozen tab can be taken over', { timeout: 20_000 }, async () => {
  let wakeUp!: () => void;
  const frozen = new Promise<void>((resolve) => (wakeUp = resolve));
  const lock = navigator.locks.request('messagerie', () => frozen);
  const stolen = expect(lock).rejects.toMatchObject({ name: 'AbortError' });
  const client = await (await waiting(await openTab()))();
  expect(await client.account()).toBeNull();
  await stolen;
  wakeUp();
});

test.each(['**/*.wasm', '**/worker.ts*'])('a failed start is reported: %s', async (missing) => {
  const tab = await openTab();
  await commands.block(missing);
  try {
    await expect(tab.openClient()).rejects.toMatchObject({ code: 'unavailable' });
  } finally {
    await commands.unblock(missing);
  }
  expect(await (await ready(await openTab())).account()).toBeNull();
});

/** Tout ce que le navigateur garde sur le disque, mis bout à bout. */
async function everythingStored(): Promise<string> {
  let stored = '';
  for (const { name } of await indexedDB.databases()) {
    const database = await result(indexedDB.open(name!));
    for (const store of database.objectStoreNames) {
      const values = await result(database.transaction(store).objectStore(store).getAll());
      stored += values.map(flatten).join('');
    }
    database.close();
  }
  return stored + JSON.stringify(Object.entries(localStorage)).slice(2, -2);
}

/** Un appareil qui n'enregistre rien. */
const nowhere = {
  read: async () => undefined,
  write: async () => {},
  replace: async () => {},
} as unknown as DeviceStorage;

const bytes = (text: string) => new TextEncoder().encode(text);

async function deviceStore(mode: IDBTransactionMode): Promise<IDBObjectStore> {
  const database = await result(indexedDB.open('messagerie'));
  const store = database.transaction('device', mode).objectStore('device');
  store.transaction.oncomplete = () => database.close();
  return store;
}

const storedNames = async () => result((await deviceStore('readonly')).getAllKeys());
const stored = async (name: string) => result((await deviceStore('readonly')).get(name));
const store = async (name: string, value: unknown) =>
  result((await deviceStore('readwrite')).put(value, name));

function flatten(value: unknown): string {
  if (value instanceof CryptoKey) return value.extractable ? EXTRACTABLE_KEY : '';
  if (value instanceof ArrayBuffer) return latin1(new Uint8Array(value));
  if (ArrayBuffer.isView(value)) return latin1(new Uint8Array(value.buffer));
  if (typeof value === 'object' && value) return Object.values(value).map(flatten).join('');
  return latin1(new TextEncoder().encode(String(value)));
}

function latin1(bytes: Uint8Array): string {
  return Array.from(bytes, (byte) => String.fromCharCode(byte)).join('');
}

function result<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}
