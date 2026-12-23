import { expect, test } from 'vitest';
import type { Message, News } from '../../src/core/types.ts';
import type { Session } from '../../src/lib/session.svelte.ts';
import { Thread } from '../../src/lib/thread.svelte.ts';

const received = (seq: number): Message => ({
  id: `id-${seq}`,
  seq,
  fromMe: false,
  at: 1_000 + seq,
  kind: 'text',
  text: `message ${seq}`,
  state: 'sent',
});

const news = (change: Partial<News>): News => ({
  account: null,
  conversations: [],
  online: true,
  messages: [],
  reload: [],
  ...change,
});

/** Le serveur, réduit aux messages qu'il garde. */
function session(kept: Message[]): Session {
  const messages = () => Promise.resolve({ messages: [...kept], more: false });
  return { messages } as unknown as Session;
}

const shown = (thread: Thread) => thread.messages.map(({ seq }) => seq);

test('a conversation re-entered is read again from the server', async () => {
  const kept = [received(1), received(2)];
  const thread = new Thread(session(kept), 'zoé');
  await thread.load();
  expect(shown(thread)).toEqual([1, 2]);

  // Des messages sont passés pendant que cet appareil n'était plus dans la discussion.
  kept.splice(0, 2, received(7), received(8));
  thread.heard(news({ reload: ['max'] }));
  await Promise.resolve();
  expect(shown(thread)).toEqual([1, 2]);
  thread.heard(news({ reload: ['zoé'] }));
  await expect.poll(() => shown(thread)).toEqual([7, 8]);
});

test('messages stay in order, whatever order they arrive in', async () => {
  const thread = new Thread(session([received(3)]), 'zoé');
  await thread.load();
  const heard = [5, 4, 5].map((seq) => ({ conversation: 'zoé', message: received(seq) }));
  thread.heard(news({ messages: [...heard, { conversation: 'max', message: received(6) }] }));
  expect(shown(thread)).toEqual([3, 4, 5]);
});
