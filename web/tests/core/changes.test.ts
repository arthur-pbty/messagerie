import { expect, test } from 'vitest';
import type { Attachment, Change, Message, News } from '../../src/core/types.ts';
import type { Session } from '../../src/lib/session.svelte.ts';
import { Thread } from '../../src/lib/thread.svelte.ts';

const said = (seq: number, more: Partial<Message> = {}): Message => ({
  id: `id-${seq}`,
  seq,
  fromMe: false,
  at: 1_000 + seq,
  kind: 'text',
  text: `message ${seq}`,
  file: null,
  call: null,
  timer: null,
  lasts: null,
  edited: false,
  replyTo: null,
  reactions: [],
  state: 'sent',
  ...more,
});

const heard = (thread: Thread, ...changes: Change[]) =>
  thread.heard({
    account: null,
    conversations: [],
    messages: [],
    changes: changes.map((change) => ({ conversation: 'zoé', change })),
    reload: [],
    signals: [],
    online: true,
  } satisfies News);

/** Le noyau : il garde ces messages, et répond quand on le lui dit. */
class Kept {
  asked: unknown[][] = [];
  /** Les fichiers à ne plus garder en mémoire. */
  readonly forgotten: string[] = [];
  #settle: (() => void)[] = [];

  constructor(readonly messages: Message[]) {}

  session(page = this.messages.length): Session {
    const act = (...asked: unknown[]) => {
      this.asked.push(asked);
      return new Promise<void>((resolve, reject) => {
        this.#settle.push(() => (this.failing ? reject(new Error('plein')) : resolve()));
      });
    };
    return {
      messages: async (_: string, before = Infinity) => {
        const older = this.messages.filter(({ seq }) => seq! < before);
        return { messages: older.slice(-page), more: older.length > page };
      },
      find: async (_: string, ids: string[]) => {
        this.asked.push(['find', ...ids]);
        return this.messages.filter(({ id }) => ids.includes(id));
      },
      react: act,
      edit: act,
      deleteForAll: act,
      deleteForMe: act,
      outbox: { items: [] },
      files: { forget: (id: string) => this.forgotten.push(id) },
    } as unknown as Session;
  }

  failing = false;
  settle(): void {
    for (const settle of this.#settle.splice(0)) settle();
  }
}

async function open(...messages: Message[]) {
  const kept = new Kept(messages);
  const thread = new Thread(kept.session(), 'zoé');
  await thread.load();
  return { kept, thread };
}

test('a deleted photo leaves nothing on screen', async () => {
  const file: Attachment = { id: 'f', key: 'k', size: 10, name: 'a.pdf', kind: 'file' };
  const { kept, thread } = await open(said(1, { kind: 'file', text: 'ma légende', file }));
  heard(thread, { message: 'id-1', fromMe: false, kind: 'deleted' });
  expect(thread.messages).toMatchObject([{ kind: 'deleted', text: '', file: null }]);
  expect(kept.forgotten).toEqual(['f']);
});

test('changes heard are shown at once', async () => {
  const { thread } = await open(said(1), said(2, { fromMe: true }));
  heard(
    thread,
    { message: 'id-1', fromMe: false, kind: 'edited', text: 'autre' },
    { message: 'id-1', fromMe: true, kind: 'reaction', emoji: '👍' },
    { message: 'id-1', fromMe: false, kind: 'reaction', emoji: '🎉' },
    { message: 'id-2', fromMe: true, kind: 'deleted' },
  );
  expect(thread.messages).toMatchObject([
    {
      text: 'autre',
      edited: true,
      reactions: [
        { fromMe: false, emoji: '🎉' },
        { fromMe: true, emoji: '👍' },
      ],
    },
    { kind: 'deleted', text: '', reactions: [] },
  ]);
  heard(thread, { message: 'id-1', fromMe: true, kind: 'reaction', emoji: null });
  expect(thread.messages[0]!.reactions).toEqual([{ fromMe: false, emoji: '🎉' }]);
  // Rien ne revient d'un message supprimé.
  heard(thread, { message: 'id-2', fromMe: true, kind: 'edited', text: 'me revoilà' });
  heard(thread, { message: 'id-2', fromMe: false, kind: 'reaction', emoji: '👍' });
  expect(thread.messages[1]).toMatchObject({ kind: 'deleted', text: '', reactions: [] });
});

test('a change by someone else is ignored', async () => {
  const { thread } = await open(said(1), said(2, { fromMe: true }));
  const before = thread.messages;
  heard(
    thread,
    { message: 'id-1', fromMe: true, kind: 'edited', text: 'faux' },
    { message: 'id-2', fromMe: false, kind: 'deleted' },
  );
  expect(thread.messages).toEqual(before);
});

test('a change to a message not loaded yet is harmless', async () => {
  const { thread } = await open(said(1));
  const before = thread.messages;
  heard(thread, { message: 'ailleurs', fromMe: false, kind: 'deleted' });
  expect(thread.messages).toEqual(before);
});

test('an action shows at once, and is undone if it cannot be saved', async () => {
  const { kept, thread } = await open(said(1, { fromMe: true }));
  const editing = thread.edit(thread.messages[0]!, ' autre ');
  const reacting = thread.react(thread.messages[0]!, '👍');
  const expected = { text: 'autre', edited: true, reactions: [{ fromMe: true, emoji: '👍' }] };
  expect(thread.messages).toMatchObject([expected]);
  expect(kept.asked).toEqual([
    ['zoé', 'id-1', ' autre ', null],
    ['zoé', 'id-1', '👍'],
  ]);
  // Relire entre-temps ne la fait pas disparaître.
  await thread.load();
  expect(thread.messages).toMatchObject([expected]);

  kept.settle();
  await Promise.all([editing, reacting]);
  expect(thread.messages).toMatchObject([expected]);

  kept.failing = true;
  const deleting = thread.deleteForAll(thread.messages[0]!);
  expect(thread.messages).toMatchObject([{ kind: 'deleted' }]);
  kept.settle();
  await expect(deleting).rejects.toThrow('plein');
  expect(thread.messages).toMatchObject([expected]);
});

test('a message erased for me goes away once it is done', async () => {
  const { kept, thread } = await open(said(1), said(2));
  const erasing = thread.deleteForMe(thread.messages[0]!);
  expect(thread.messages).toHaveLength(2);
  kept.settle();
  await erasing;
  expect(thread.messages).toMatchObject([{ id: 'id-2' }]);
});

test('a quoted message is found, wherever it is', async () => {
  const kept = new Kept([
    said(1, { fromMe: true }),
    said(2),
    said(3, { replyTo: 'id-1' }),
    said(4, { replyTo: 'id-3' }),
    said(5, { replyTo: 'perdu' }),
  ]);
  const thread = new Thread(kept.session(3), 'zoé');
  await thread.load();
  expect(thread.quoted('id-3')).toMatchObject({ text: 'message 3' });
  await expect.poll(() => thread.quoted('id-1')).toMatchObject({ text: 'message 1' });
  expect(thread.quoted('perdu')).toBeNull();
  // Une seule demande, pour tous ceux qui manquent.
  expect(kept.asked).toEqual([['find', 'id-1', 'perdu']]);

  heard(thread, { message: 'id-1', fromMe: true, kind: 'deleted' });
  expect(thread.quoted('id-1')).toMatchObject({ kind: 'deleted' });

  expect(await thread.reach('perdu')).toBe(false);
  expect(await thread.reach('id-1')).toBe(true);
  expect(thread.messages.map(({ seq }) => seq)).toEqual([1, 2, 3, 4, 5]);
});
