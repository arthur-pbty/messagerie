import { afterEach, expect, test } from 'vitest';
import { commands } from 'vitest/browser';
import type { Client } from '../../src/core/types.ts';
import init, { Core } from '../../src/core/pkg/messagerie_wasm.js';
import { openTab, resetBrowser, type Tab } from './tab.ts';

const PASSWORD = 'trois chats dorment';
const SERVER = '**/v1/**';
const ONE_DEVICE = '**/v1/devices/*';
const EXTRACTABLE_KEY = 'clé extractible';

afterEach(resetBrowser);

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
  expect(await client.login(id, PASSWORD)).toEqual({ id, name: 'Léa', unconfirmedCode: null });
  expect(await client.devices()).toHaveLength(2);
  const recovered = await client.recover(id, unconfirmedCode!, 'quatre chiens courent');
  expect(recovered).toEqual({ id, name: 'Léa', unconfirmedCode: null });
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
  const elsewhere = new Core();
  await elsewhere.login(id, PASSWORD, 'Un autre appareil');
  const [, lost] = JSON.parse(await elsewhere.devices());
  await elsewhere.disconnect(lost.id);

  await expect(client.devices()).rejects.toMatchObject({ code: 'session_revoked' });
  expect(await client.account()).toBeNull();
  expect(await everythingStored()).toBe('');
  tab.close();
  expect(await (await ready(await openTab())).account()).toBeNull();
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
