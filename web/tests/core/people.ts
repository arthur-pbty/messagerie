//! Les personnes des tests : Léa dans un onglet, et ses amis sans page.

import { expect } from 'vitest';
import init, { Core } from '../../src/core/pkg/messagerie_wasm.js';
import type { DeviceStorage } from '../../src/core/storage.ts';
import type { Client, Conversation, Message, News } from '../../src/core/types.ts';
import { ready, type Tab } from './tab.ts';

export const PASSWORD = 'trois chats dorment';
/** Bien moins que les 25 secondes d'une attente, même sur un ordinateur occupé. */
export const SOON = { timeout: 5_000 };

/** Le noyau seul, sans page : une autre personne, sur son propre appareil. */
export async function person(name: string): Promise<Core> {
  await init();
  const core = await Core.open(memory(), limit);
  await core.register(name, PASSWORD, 'Téléphone');
  return core;
}

export const limit = () => AbortSignal.timeout(30_000);

export function memory(): DeviceStorage {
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
export async function texts(core: Core, conversation: string): Promise<string[]> {
  while (JSON.parse(await core.sync()).more);
  const { messages } = JSON.parse(await core.messages(conversation)) as { messages: Message[] };
  return messages.map(({ text }) => text);
}

export async function write(core: Core, conversation: string, text: string): Promise<void> {
  await core.compose(conversation, JSON.stringify({ text }));
  await texts(core, conversation);
}

/** Ce qu'un écran saurait, sans jamais rien demander. */
export class Screen {
  news: News | undefined;
  readonly received: string[] = [];
  readonly changes: News['changes'] = [];
  readonly signals: News['signals'] = [];

  constructor(client: Client) {
    client.onNews((news) => {
      this.news = news;
      this.received.push(...news.messages.map(({ message }) => message.text));
      this.changes.push(...news.changes);
      this.signals.push(...news.signals);
    });
  }

  get friend(): Conversation | undefined {
    return this.news?.conversations[0];
  }
}

type Friends = { client: Client; screen: Screen; zoe: Core; id: string };

/** Léa, dans cet onglet, et Zoé sont amies et se sont déjà écrit. */
export async function friends(tab: Tab, name = 'Zoé'): Promise<Friends> {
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
