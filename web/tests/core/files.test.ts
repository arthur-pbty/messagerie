import { expect, test } from 'vitest';
import type { Attachment, Message, Prepared, Watched } from '../../src/core/types.ts';
import { CoreError } from '../../src/core/types.ts';
import { Files, Shelved } from '../../src/lib/files.svelte.ts';
import { Outbox } from '../../src/lib/outbox.svelte.ts';

const MIB = 1024 * 1024;

const attachment = (id: string, size = 10): Attachment => ({
  id,
  key: 'k',
  size,
  name: `${id}.bin`,
  kind: 'file',
});

/** De quoi télécharger, en notant ce qui est demandé. */
function shelf() {
  const asked: string[] = [];
  const signals: AbortSignal[] = [];
  const files = new Files(async ({ id, size }: Attachment, { signal }: Watched) => {
    asked.push(id);
    signals.push(signal!);
    await new Promise((resolve) => setTimeout(resolve, 5));
    signal!.throwIfAborted();
    return new Blob([new Uint8Array(size)]);
  });
  return { asked, files, signals };
}

test('a file is downloaded once, and the oldest are forgotten', async () => {
  const { asked, files } = shelf();
  const [one, same] = await Promise.all([files.url(attachment('a')), files.url(attachment('a'))]);
  expect(one).toMatch(/^blob:/);
  expect(same).toBe(one);
  expect(asked).toEqual(['a']);

  for (const id of ['b', 'c']) await files.url(attachment(id, 90 * MIB));
  expect(await files.url(attachment('a'))).toBe(one);
  await files.url(attachment('d', 90 * MIB));
  // « b » était la plus ancienne à avoir servi.
  await files.url(attachment('a'));
  await files.url(attachment('c', 90 * MIB));
  expect(asked).toEqual(['a', 'b', 'c', 'd']);
  await files.url(attachment('b', 90 * MIB));
  expect(asked).toHaveLength(5);

  files.keep(attachment('sent'), new Blob(['envoyé']));
  expect(await (await fetch(await files.url(attachment('sent')))).text()).toBe('envoyé');
  // Même chez nous, une page web choisie ne garde pas son type.
  const trap = files.keep(attachment('trap'), new Blob(['<p>'], { type: 'text/html' }));
  expect((await (await fetch(trap)).blob()).type).toBe('application/octet-stream');
  files.forget('sent');
  await files.url(attachment('sent'));
  expect(asked.at(-1)).toBe('sent');
});

test('a picture that would fill the memory is never given to the screen', async () => {
  const picture = async (side: number) => {
    const canvas = new OffscreenCanvas(side, side);
    canvas.getContext('2d')!.fillRect(0, 0, side, side);
    return canvas.convertToBlob({ type: 'image/png' });
  };
  const file: Attachment = {
    ...attachment('a'),
    ...{ kind: 'image', type: 'image/png', width: 800, height: 600, preview: '' },
  };
  for (const [side, trapped] of [[100, false], [8_000, true]] as const) {
    const blob = await picture(side);
    const shelved = new Shelved(new Files(async () => blob), file);
    await shelved.load();
    expect([shelved.trapped, shelved.url !== '']).toEqual([trapped, !trapped]);
  }
});

test('a download stops when nobody waits for it any more', async () => {
  const { asked, files, signals } = shelf();
  const [first, second] = [new AbortController(), new AbortController()];
  const leaving = files.url(attachment('a'), { signal: first.signal });
  const staying = files.url(attachment('a'), { signal: second.signal });
  first.abort();
  await expect(leaving).rejects.toThrow('aborted');
  expect(signals[0]!.aborted).toBe(false);
  expect(await staying).toMatch(/^blob:/);

  const alone = files.url(attachment('b'), { signal: first.signal });
  await expect(alone).rejects.toThrow('aborted');
  const cancel = new AbortController();
  const cancelled = files.url(attachment('c'), { signal: cancel.signal });
  cancel.abort();
  await expect(cancelled).rejects.toThrow('aborted');
  expect(signals.at(-1)!.aborted).toBe(true);
  expect(await files.url(attachment('c'))).toMatch(/^blob:/);
  expect(asked).toEqual(['a', 'c', 'c']);
});

const prepared = (name: string): Prepared => ({
  blob: new Blob([name]),
  name,
  details: { kind: 'file' },
});

const wait = (milliseconds: number) => new Promise((resolve) => setTimeout(resolve, milliseconds));

/** Une boîte d'envoi dont chaque fichier met le temps que dit son nom, en millisecondes. */
function outbox(refused: Set<string> = new Set()) {
  const sent: string[] = [];
  const uploaded: string[] = [];
  const box = new Outbox({
    files: new Files(() => Promise.reject(new Error('rien à télécharger'))),
    async upload(_: string, { name }: Prepared, { signal }: Watched) {
      await wait(Number(name));
      signal!.throwIfAborted();
      if (refused.has(name)) throw new CoreError('storage_full');
      uploaded.push(name);
      return attachment(name);
    },
    keepUnsent: async () => {},
    async send(_, { text, file }) {
      sent.push(file ? `${file.id} ${text}`.trim() : text);
      return { id: `sent-${sent.length}`, text } as Message;
    },
  });
  return { box, refused, sent, uploaded };
}

test('posts leave in order, whatever time each file takes', async () => {
  const { box, sent, uploaded } = outbox();
  const heard: string[] = [];
  const stop = box.listen('zoé', (key, { id }) => heard.push(`${key} ${id}`));
  box.add('zoé', [
    { text: '', file: prepared('60') },
    { text: '', file: prepared('20') },
    { text: 'fin' },
  ]);
  const keys = box.items.map(({ shown }) => shown.key);
  expect(new Set(keys).size).toBe(3);
  box.add('max', [{ text: '', file: prepared('1') }]);
  await expect.poll(() => box.items).toEqual([]);
  expect(uploaded).toEqual(['1', '20', '60']);
  expect(sent).toEqual(['1', '60', '20', 'fin']);
  expect(heard).toEqual(keys.map((key, index) => `${key} sent-${index + 2}`));
  stop();
});

test('a refused file waits for an answer, and the rest leaves', async () => {
  const { box, refused, sent } = outbox(new Set(['10']));
  box.add('zoé', [
    { text: '', file: prepared('10') },
    { text: '', file: prepared('5') },
    { text: '', file: prepared('20') },
    { text: 'fin' },
  ]);
  box.cancel(box.items[2]!);
  await expect.poll(() => sent).toEqual(['5', 'fin']);
  expect(box.items).toHaveLength(1);
  expect(box.items[0]!.failure).toBe('storage_full');
  refused.clear();
  box.retry(box.items[0]!);
  expect(box.items[0]!.failure).toBe('');
  await expect.poll(() => box.items).toEqual([]);
  expect(sent).toEqual(['5', 'fin', '10']);
});

test('signing out stops every upload', async () => {
  const { box, sent } = outbox();
  box.add('zoé', [{ text: '', file: prepared('20') }, { text: 'fin' }]);
  box.clear();
  expect(box.items).toEqual([]);
  await wait(60);
  expect(sent).toEqual([]);
});
