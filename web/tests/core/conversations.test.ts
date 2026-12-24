import { afterEach, expect, test } from 'vitest';
import { commands } from 'vitest/browser';
import type { Client, Conversation, Message, News } from '../../src/core/types.ts';
import init, { Core } from '../../src/core/pkg/messagerie_wasm.js';
import type { DeviceStorage } from '../../src/core/storage.ts';
import { contains, everythingStored } from './stored.ts';
import { openTab, ready, resetBrowser, waiting, type Tab } from './tab.ts';

const PASSWORD = 'trois chats dorment';
const SERVER = '**/v1/**';
/** Bien moins que les 25 secondes d'une attente, même sur un ordinateur occupé. */
const SOON = { timeout: 5_000 };
const READING = '**/v1/conversations/*/messages';
const RENEWING = '**/v1/account/recovery';
const OPENING = '**/v1/invitations/*';

afterEach(async () => {
  for (const pattern of [SERVER, READING, RENEWING, OPENING]) await commands.unblock(pattern);
  await resetBrowser();
});

const seconds = (count: number) => new Promise((resolve) => setTimeout(resolve, 1_000 * count));

/** Bien moins que les 30 secondes laissées à une demande qui ne répond pas. */
function atOnce<T>(answer: Promise<T>): Promise<T> {
  const late = seconds(3).then(() => Promise.reject(new Error('toujours rien')));
  return Promise.race([answer, late]);
}

/** Le noyau seul, sans page : une autre personne, sur son propre appareil. */
async function person(name: string): Promise<Core> {
  await init();
  const core = await Core.open(memory(), limit);
  await core.register(name, PASSWORD, 'Téléphone');
  return core;
}

const limit = () => AbortSignal.timeout(30_000);

function memory(): DeviceStorage {
  const records = new Map<string, Uint8Array>();
  const write = async (changes: Map<string, Uint8Array | undefined>) => {
    for (const [name, value] of changes) {
      // Le noyau efface ce qu'il a donné, une fois l'écriture finie.
      value ? records.set(name, value.slice()) : records.delete(name);
    }
  };
  const read = async (name: string) => records.get(name)?.slice();
  const replace = async (changes: Map<string, Uint8Array | undefined>) => {
    records.clear();
    await write(changes);
  };
  return { read, write, replace } as unknown as DeviceStorage;
}

/** Tout ce qu'une personne a reçu, une fois qu'il n'y a plus rien à faire. */
async function texts(core: Core, conversation: string): Promise<string[]> {
  while (JSON.parse(await core.sync()).more);
  const { messages } = JSON.parse(await core.messages(conversation)) as { messages: Message[] };
  return messages.map(({ text }) => text);
}

async function write(core: Core, conversation: string, text: string): Promise<void> {
  await core.compose(conversation, JSON.stringify({ text }));
  await texts(core, conversation);
}

/** Ce qu'un écran saurait, sans jamais rien demander. */
class Screen {
  news: News | undefined;
  readonly received: string[] = [];
  readonly changes: News['changes'] = [];

  constructor(client: Client) {
    client.onNews((news) => {
      this.news = news;
      this.received.push(...news.messages.map(({ message }) => message.text));
      this.changes.push(...news.changes);
    });
  }

  get friend(): Conversation | undefined {
    return this.news?.conversations[0];
  }
}

type Friends = { client: Client; screen: Screen; zoe: Core; id: string };

/** Léa, dans cet onglet, et Zoé sont amies et se sont déjà écrit. */
async function friends(tab: Tab, name = 'Zoé'): Promise<Friends> {
  const client = await ready(tab);
  const screen = new Screen(client);
  await client.register('Léa', PASSWORD);
  const zoe = await person(name);
  const { secret } = await client.invite();
  await zoe.openInvitation(secret);
  const id = await zoe.acceptInvitation();
  await expect.poll(() => screen.friend?.name, SOON).toBe(name);
  await client.send(id, { text: 'bonjour' });
  await expect.poll(() => texts(zoe, id), SOON).toEqual(['bonjour']);
  await expect.poll(() => screen.friend?.last?.state, SOON).toBe('sent');
  return { client, screen, zoe, id };
}

/** Le réseau est coupé : le prochain essai n'est ensuite que dans 5 secondes. */
async function threeFailures(): Promise<void> {
  await expect.poll(() => commands.blocked(), { timeout: 10_000 }).toBeGreaterThanOrEqual(3);
}

test('a message arrives without asking', async () => {
  const { client, screen, zoe, id } = await friends(await openTab());
  expect(screen.friend).toMatchObject({ id, status: 'friends', nickname: null, unread: 0 });
  expect(screen.friend?.verificationCode).toMatch(/^\d{5}( \d{5}){11}$/);

  await write(zoe, id, 'coucou');
  await expect.poll(() => screen.received, SOON).toContain('coucou');
  expect(screen.friend).toMatchObject({ unread: 1, last: { text: 'coucou', fromMe: false } });
  await client.markRead(id);
  expect(screen.friend?.unread).toBe(0);

  const { messages, more } = await client.messages(id);
  expect(messages.map(({ text, fromMe }) => [text, fromMe])).toEqual([
    ['bonjour', true],
    ['coucou', false],
  ]);
  expect(messages[1]).toMatchObject({ kind: 'text', state: 'sent' });
  expect(messages[1]!.at).toBeGreaterThan(1_700_000_000);
  expect(more).toBe(false);
  expect((await client.messages(id, messages[1]!.seq!)).messages).toEqual([messages[0]]);
});

test('a message written offline leaves when the network is back', async () => {
  const tab = await openTab();
  const { client, screen, zoe, id } = await friends(tab);
  await commands.block(SERVER);
  const message = await client.send(id, { text: 'dans le tunnel' });
  expect(message).toMatchObject({ text: 'dans le tunnel', state: 'pending', seq: null, at: null });
  expect(screen.friend?.last).toEqual(message);
  await expect.poll(() => screen.news?.online, SOON).toBe(false);

  await threeFailures();
  await commands.unblock(SERVER);
  tab.window.dispatchEvent(new Event('online'));
  await expect.poll(() => screen.friend?.last?.state, { timeout: 3_000 }).toBe('sent');
  expect(screen.news?.online).toBe(true);
  expect(await texts(zoe, id)).toEqual(['bonjour', 'dans le tunnel']);
});

test('a message is saved while the network hangs', async () => {
  const tab = await openTab();
  const { client, screen, zoe, id } = await friends(tab);
  await commands.hold(SERVER);
  await client.send(id, { text: 'un' });
  await commands.isHeld(SERVER);
  // L'envoi du premier attend une réponse qui ne viendra pas.
  const second = await atOnce(client.send(id, { text: 'deux' }));
  expect(second).toMatchObject({ text: 'deux', state: 'pending' });
  // Couper cet envoi pour enregistrer n'est pas une panne.
  await atOnce(client.account());
  expect(screen.news?.online).toBe(true);
  tab.close();

  await commands.unblock(SERVER);
  const after = new Screen(await ready(await openTab()));
  await expect.poll(() => after.friend?.last, { timeout: 15_000 }).toMatchObject({
    text: 'deux',
    state: 'sent',
  });
  expect(await texts(zoe, id)).toEqual(['bonjour', 'un', 'deux']);
});

test('writing does not wait for a reading that hangs, and the reading goes on', async () => {
  const { client, id } = await friends(await openTab());
  await commands.hold(READING);
  const reading = client.messages(id);
  await commands.isHeld(READING);
  await commands.repair(READING);
  await atOnce(client.send(id, { text: 'deux' }));
  const { messages } = await atOnce(reading);
  expect(messages.map(({ text }) => text)).toEqual(['bonjour', 'deux']);
});

test('what cannot be done twice is never interrupted', async () => {
  const { client, id } = await friends(await openTab());
  await commands.hold(RENEWING);
  await commands.hold(READING);
  const renewing = client.renewRecoveryCode(PASSWORD);
  await commands.isHeld(RENEWING);
  const reading = client.messages(id);
  const sending = client.send(id, { text: 'deux' });
  await expect(atOnce(sending)).rejects.toThrow('toujours rien');

  // Le message attend depuis longtemps : la lecture, elle, le laisse passer.
  await commands.release(RENEWING);
  expect((await atOnce(renewing)).unconfirmedCode).not.toBeNull();
  await atOnce(sending);
  await commands.release(READING);
  expect((await atOnce(reading)).messages).toHaveLength(2);
});

test('a link refused while it opens stays refused', async () => {
  const { secret } = JSON.parse(await (await person('Zoé')).invite());
  const client = await ready(await openTab());
  await client.register('Léa', PASSWORD);
  await commands.hold(OPENING);
  const opening = client.openInvitation(secret);
  await commands.isHeld(OPENING);
  const refusing = client.forgetInvitation();
  await seconds(1);
  await commands.release(OPENING);
  await Promise.all([opening, refusing]);
  expect(await client.pendingInvitation()).toBeNull();
});

test('the network coming back replaces a request that hangs', async () => {
  const tab = await openTab();
  const { client, screen, zoe, id } = await friends(tab);
  await commands.hold(SERVER);
  await client.send(id, { text: 'dans le tunnel' });
  await commands.isHeld(SERVER);
  await commands.repair(SERVER);
  tab.window.dispatchEvent(new Event('online'));
  await expect.poll(() => screen.friend?.last?.state, SOON).toBe('sent');
  expect(await texts(zoe, id)).toEqual(['bonjour', 'dans le tunnel']);
});

test('a request that hangs is given up after 30 seconds', async () => {
  const { client, screen, id } = await friends(await openTab());
  await commands.hold(SERVER);
  await client.send(id, { text: 'un' });
  await commands.isHeld(SERVER);
  await expect.poll(() => screen.news?.online, { timeout: 35_000 }).toBe(false);
});

test('the account opens while the network hangs', async () => {
  const tab = await openTab();
  const { id } = await (await ready(tab)).register('Léa', PASSWORD);
  tab.close();
  await commands.hold(SERVER);
  const reopened = await ready(await openTab());
  expect((await atOnce(reopened.account()))?.id).toBe(id);
  expect(await atOnce(reopened.pendingInvitation())).toBeNull();
});

test('conversations survive a reload', async () => {
  const tab = await openTab();
  const { client, screen, zoe, id } = await friends(tab);
  await client.setNickname(id, 'Ma sœur');
  expect(screen.friend).toMatchObject({ name: 'Zoé', nickname: 'Ma sœur' });
  await write(zoe, id, 'coucou');
  await expect.poll(() => screen.received, SOON).toContain('coucou');
  tab.close();

  const reopened = await ready(await openTab());
  // La liste arrive avant que l'écran ne s'y intéresse : il l'a quand même.
  await expect.poll(() => reopened.messages(id).catch(() => null), SOON).not.toBeNull();
  expect(new Screen(reopened).friend).toEqual(screen.friend);
  const { messages } = await reopened.messages(id);
  expect(messages.map(({ text }) => text)).toEqual(['bonjour', 'coucou']);
  await reopened.send(id, { text: 'me revoilà' });
  await expect.poll(() => texts(zoe, id), SOON).toContain('me revoilà');
});

test('another tab takes over with the waiting messages', async () => {
  const { client, screen, zoe, id } = await friends(await openTab());
  await commands.block(SERVER);
  await client.send(id, { text: 'un' });
  await client.send(id, { text: 'deux' });
  await expect.poll(() => screen.news?.online, SOON).toBe(false);

  const second = await (await waiting(await openTab()))();
  await expect(client.send(id, { text: 'trop tard' })).rejects.toMatchObject({ code: 'stopped' });
  await commands.unblock(SERVER);
  const after = new Screen(second);
  await expect.poll(() => after.friend?.last, { timeout: 15_000 }).toMatchObject({
    text: 'deux',
    state: 'sent',
  });
  expect(await texts(zoe, id)).toEqual(['bonjour', 'un', 'deux']);
});

test('nothing readable is stored', async () => {
  const { client, screen, id } = await friends(await openTab(), 'Théophile');
  const max = await person('Maximilien');
  const { secret } = JSON.parse(await max.invite());
  expect(await client.openInvitation(secret)).toMatchObject({ secret, name: 'Maximilien' });
  await client.setNickname(id, 'Mon frère');
  await commands.block(SERVER);
  await client.send(id, { text: 'rendez-vous au phare' });
  await expect.poll(() => screen.news?.online, SOON).toBe(false);

  const stored = await everythingStored();
  expect(stored.length).toBeGreaterThan(1_000);
  const secrets = ['bonjour', 'Théophile', 'Mon frère', 'Maximilien', 'rendez-vous', secret];
  for (const text of [...secrets, id, screen.friend!.friend]) {
    expect(contains(stored, text), text).toBe(false);
  }
});

test('a revoked session stops everything', async () => {
  const { client, screen, id } = await friends(await openTab());
  const account = await client.account();
  const elsewhere = await Core.open(memory(), limit);
  await elsewhere.login(account!.id, PASSWORD, 'Un autre appareil');
  const [, lost] = JSON.parse(await elsewhere.devices());
  await elsewhere.disconnect(lost.id);

  await expect.poll(() => screen.news?.account, SOON).toBeNull();
  expect(screen.news?.conversations).toEqual([]);
  expect(contains(await everythingStored(), id)).toBe(false);
  await commands.requested();
  await seconds(3);
  expect(await commands.requested()).toEqual([]);

  // Se reconnecter relance tout.
  await client.login(account!.id, PASSWORD);
  await expect.poll(() => screen.friend?.name, SOON).toBe('Zoé');
  const { messages } = await client.messages(id);
  expect(messages.map(({ text }) => text)).toEqual(['bonjour']);
});

test('the browser is asked to keep the data', async () => {
  const tab = await openTab();
  let asked = 0;
  tab.window.navigator.storage.persist = async () => ++asked > 0;
  const client = await ready(tab);
  const { id } = await client.register('Léa', PASSWORD);
  expect(asked).toBe(1);
  await client.logout();
  await client.login(id, PASSWORD);
  expect(asked).toBe(2);
});

test('a link opened before signing up is kept', async () => {
  const zoe = await person('Zoé');
  const { secret, expiresIn } = JSON.parse(await zoe.invite());
  expect(expiresIn).toBe(600);
  const tab = await openTab();
  const client = await ready(tab);
  expect(await client.pendingInvitation()).toBeNull();
  const invited = await client.openInvitation(secret);
  expect(invited).toEqual({ secret, id: JSON.parse(zoe.account()).id, name: 'Zoé' });
  tab.close();

  const reopened = await ready(await openTab());
  const screen = new Screen(reopened);
  expect(await reopened.pendingInvitation()).toEqual(invited);
  await reopened.register('Léa', PASSWORD);
  const id = await reopened.acceptInvitation();
  expect(screen.friend).toMatchObject({ id, name: 'Zoé', last: null });
  expect(await reopened.pendingInvitation()).toBeNull();

  const other = JSON.parse(await zoe.invite());
  expect(await reopened.openInvitation(other.secret)).toEqual({ conversation: id });
  await expect(reopened.openInvitation(secret)).rejects.toMatchObject({
    code: 'expired_invitation',
  });
  const max = await person('Max');
  await reopened.openInvitation(JSON.parse(await max.invite()).secret);
  await reopened.forgetInvitation();
  expect(await reopened.pendingInvitation()).toBeNull();
  const picture = await reopened.qr(`https://exemple.fr/#ami/${secret}`);
  expect(picture.length).toBeGreaterThan(20);
  expect(picture.every((row) => row.length === picture.length)).toBe(true);
});

test('a removed friend keeps the conversation, without writing', async () => {
  const { client, screen, zoe, id } = await friends(await openTab());
  await zoe.removeFriend(id);
  await expect.poll(() => screen.friend?.status, SOON).toBe('removed');
  await expect(client.send(id, { text: 'reviens' })).rejects.toMatchObject({ code: 'not_friends' });
  expect((await client.messages(id)).messages).toHaveLength(1);
  await client.removeFriend(id);
  expect(screen.news?.conversations).toEqual([]);
});

test('a refused message can be discarded', async () => {
  const { client, screen, zoe, id } = await friends(await openTab());
  await commands.block(SERVER);
  const { id: message } = await client.send(id, { text: 'tu viens ?' });
  await threeFailures();
  await commands.unblock(SERVER);
  await zoe.removeFriend(id);
  await expect.poll(() => screen.friend?.last?.state, { timeout: 15_000 }).toBe('refused');
  await client.discard(id, message);
  expect(screen.friend?.last).toMatchObject({ text: 'bonjour', state: 'sent' });
});

test('reactions, edits and deletions go through', async () => {
  const { client, screen, zoe, id } = await friends(await openTab());
  const { messages } = await client.messages(id);
  const first = messages[0]!.id;
  const reply = await client.send(id, { text: 'et toi ?', replyTo: first });
  expect(reply.replyTo).toBe(first);
  await client.react(id, first, '👍');
  await client.edit(id, reply.id, 'et vous ?', first);
  expect(screen.friend?.last).toMatchObject({ text: 'et vous ?', edited: true });
  await expect.poll(() => texts(zoe, id), SOON).toEqual(['bonjour', 'et vous ?']);

  await zoe.react(id, reply.id, '🎉');
  await texts(zoe, id);
  const reaction = { message: reply.id, fromMe: false, kind: 'reaction', emoji: '🎉' };
  await expect
    .poll(() => screen.changes, SOON)
    .toContainEqual({ conversation: id, change: reaction });
  expect(await client.find(id, [first, reply.id, first])).toMatchObject([
    { text: 'bonjour', reactions: [{ fromMe: true, emoji: '👍' }] },
    { edited: true, replyTo: first, reactions: [{ fromMe: false, emoji: '🎉' }] },
  ]);

  await client.deleteForAll(id, first);
  await expect.poll(() => texts(zoe, id), SOON).toEqual(['', 'et vous ?']);
  await client.deleteForMe(id, reply.id);
  await expect.poll(() => screen.friend?.last?.kind, SOON).toBe('deleted');
  expect((await client.messages(id)).messages).toHaveLength(1);
  expect(await texts(zoe, id)).toHaveLength(2);
  await expect(client.react(id, first, 'bof')).rejects.toMatchObject({ code: 'invalid_message' });
});

test('reacting does not wait for the network', async () => {
  const { client, id } = await friends(await openTab());
  const { messages } = await client.messages(id);
  await commands.hold(SERVER);
  await client.send(id, { text: 'un' });
  await commands.isHeld(SERVER);
  await atOnce(client.react(id, messages[0]!.id, '👍'));
  await atOnce(client.edit(id, messages[0]!.id, 'bonsoir', null));
  await atOnce(client.deleteForAll(id, messages[0]!.id));
});

test('the account can change its code, then disappear', async () => {
  const { client, screen, zoe } = await friends(await openTab());
  const { unconfirmedCode } = await client.confirmCode();
  expect(unconfirmedCode).toBeNull();
  await expect(client.renewRecoveryCode('un autre mot de passe')).rejects.toMatchObject({
    code: 'invalid_credentials',
  });
  const renewed = await client.renewRecoveryCode(PASSWORD);
  expect(renewed.unconfirmedCode).toMatch(/^[0-9A-Z]{4}(-[0-9A-Z]{4}){5}$/);
  expect(screen.news?.account).toEqual(renewed);

  await client.deleteAccount(PASSWORD);
  expect(await client.account()).toBeNull();
  expect(screen.news).toMatchObject({ account: null, conversations: [] });
  await zoe.sync();
  expect(JSON.parse(zoe.conversations())[0].status).toBe('deleted');
});
