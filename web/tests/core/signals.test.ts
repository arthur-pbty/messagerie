//! Les signaux d'appel, d'une page à l'autre, et la ligne qu'un appel laisse.

import { afterEach, expect, test } from 'vitest';
import { commands } from 'vitest/browser';
import type { Core } from '../../src/core/pkg/messagerie_wasm.js';
import type { CallEnd, Heard, Message } from '../../src/core/types.ts';
import { SOON, friends } from './people.ts';
import { openTab, ready, resetBrowser } from './tab.ts';

const HISTORY = '**/v1/conversations/*/messages*';
/** Seulement la page que Léa demande : ses amis envoient à la même adresse. */
const OLDER = '**/v1/conversations/*/messages?before=*';
const RING = { kind: 'ring', video: true, sdp: 'v=0', at: 5 } as const;

afterEach(resetBrowser);

const newCall = () =>
  btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(16))))
    .replaceAll('+', '-')
    .replaceAll('/', '_')
    .replaceAll('=', '');

async function heardBy(core: Core): Promise<Heard[]> {
  while (JSON.parse(await core.sync()).more);
  return JSON.parse(await core.signals());
}

async function callsSeenBy(core: Core, id: string): Promise<(CallEnd | null)[]> {
  while (JSON.parse(await core.sync()).more);
  const { messages } = JSON.parse(await core.messages(id, undefined)) as { messages: Message[] };
  return messages.filter(({ kind }) => kind === 'call').map(({ call }) => call);
}

test('a signal goes from one page to the other', async () => {
  const { client, screen, zoe, id } = await friends(await openTab());
  const call = newCall();
  await client.signal(id, call, RING);
  const [ring, ...others] = await heardBy(zoe);
  expect(ring).toMatchObject({ conversation: id, call, fromMe: false, signal: RING });
  expect(others).toEqual([]);
  expect(await heardBy(zoe)).toEqual([]);

  // Bien moins que les 25 secondes d'une attente.
  const start = performance.now();
  await zoe.signal(id, call, JSON.stringify({ kind: 'accept', sdp: 'v=1' }));
  await expect.poll(() => screen.signals.length, { ...SOON, interval: 20 }).toBe(1);
  expect(performance.now() - start).toBeLessThan(1_000);
  expect(screen.signals[0]).toMatchObject({ call, signal: { kind: 'accept', sdp: 'v=1' } });
  expect(await client.relay()).toEqual([]);
});

test('a long request does not hold back a signal', async () => {
  const { client, screen, zoe, id } = await friends(await openTab());
  await commands.hold(HISTORY);
  try {
    const history = client.messages(id);
    history.catch(() => {});
    await commands.isHeld(HISTORY);
    await client.signal(id, newCall(), RING);
    expect(await heardBy(zoe)).toHaveLength(1);
    await zoe.signal(id, newCall(), JSON.stringify({ kind: 'decline' }));
    await expect.poll(() => screen.signals.length, SOON).toBe(1);
  } finally {
    await commands.unblock(HISTORY);
  }
});

/** Un message le fait sortir de son attente : il doit s'y remettre malgré la longue demande. */
test('a signal is heard even just after a message, behind a long request', async () => {
  const { client, screen, zoe, id } = await friends(await openTab());
  await commands.hold(OLDER);
  try {
    client.messages(id, 1).catch(() => {});
    await commands.isHeld(OLDER);
    await zoe.compose(id, JSON.stringify({ text: 'je t’appelle' }));
    await heardBy(zoe);
    await zoe.signal(id, newCall(), JSON.stringify(RING));
    await expect.poll(() => screen.signals.length, SOON).toBe(1);
    await expect.poll(() => screen.received, SOON).toContain('je t’appelle');
  } finally {
    await commands.unblock(OLDER);
  }
});

test('a finished call leaves one line', async () => {
  const { client, zoe, id } = await friends(await openTab());
  const ended: CallEnd = { video: true, outcome: 'answered', seconds: 65 };
  const call = newCall();
  await client.logCall(id, call, ended);
  await client.logCall(id, call, ended);
  await expect.poll(() => callsSeenBy(zoe, id), SOON).toEqual([ended]);
  const { messages } = await client.messages(id);
  expect(messages.map(({ kind, call }) => [kind, call])).toEqual([
    ['text', null],
    ['call', ended],
  ]);
});

test('a call cut by closing the page is still logged', async () => {
  const tab = await openTab();
  const { client, zoe, id } = await friends(tab);
  const kept = { conversation: id, call: newCall(), video: false, answeredAt: 1_000, lastSeen: 1_090 };
  await client.keepCall(kept);
  tab.close();

  const second = await openTab();
  const again = await ready(second);
  const answered: CallEnd = { video: false, outcome: 'answered', seconds: 90 };
  await expect.poll(() => callsSeenBy(zoe, id), SOON).toEqual([answered]);
  await again.keepCall({ ...kept, call: newCall(), answeredAt: null });
  second.close();

  const third = await openTab();
  const missed: CallEnd = { video: false, outcome: 'missed', seconds: 0 };
  const last = await ready(third);
  await expect.poll(() => callsSeenBy(zoe, id), SOON).toEqual([answered, missed]);
  await last.keepCall({ ...kept, call: newCall() });
  await last.keepCall(null);
  third.close();

  const fourth = await ready(await openTab());
  await fourth.send(id, { text: 'fini' });
  await expect.poll(async () => (await callsSeenBy(zoe, id)).length, SOON).toBe(2);
});
