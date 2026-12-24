import { afterEach, expect, test } from 'vitest';
import { commands } from 'vitest/browser';
import type { Core } from '../../src/core/pkg/messagerie_wasm.js';
import type { Attachment, Details, Prepared } from '../../src/core/types.ts';
import { friends, SOON, texts } from './people.ts';
import { openTab, resetBrowser } from './tab.ts';

const MIB = 1024 * 1024;
const CHUNKS = '**/v1/files/**';
const SERVER = '**/v1/**';

afterEach(async () => {
  for (const pattern of [CHUNKS, SERVER]) await commands.unblock(pattern);
  await resetBrowser();
});

/** Des octets qui ne se répètent pas d'un morceau à l'autre. */
function bytes(size: number): Uint8Array<ArrayBuffer> {
  const words = new Uint32Array(Math.ceil(size / 4));
  for (let index = 0; index < words.length; index++) words[index] = index * 2_654_435_761;
  return new Uint8Array(words.buffer, 0, size);
}

const plain = (content: Uint8Array<ArrayBuffer>, name = 'a.bin'): Prepared => ({
  blob: new Blob([content]),
  name,
  details: { kind: 'file' },
});

async function same(blob: Blob, content: Uint8Array): Promise<boolean> {
  const read = new Uint8Array(await blob.arrayBuffer());
  return read.length === content.length && read.every((byte, index) => byte === content[index]);
}

/** Ce que l'ami, qui n'a pas de page, reçoit. */
async function received(core: Core, file: Attachment): Promise<Blob> {
  const receiving = core.files(() => AbortSignal.timeout(30_000))!.receive(JSON.stringify(file));
  const parts: BlobPart[] = [];
  for (let part; (part = await receiving.next()); ) parts.push(part.slice());
  return new Blob(parts);
}

const chunksSent = async () =>
  (await commands.requested()).filter((path) => path.startsWith('/v1/files/'));

test('a file goes there and back', async () => {
  const { client, screen, zoe, id } = await friends(await openTab());
  const content = bytes(3.5 * MIB);
  const steps: number[] = [];
  const onProgress = (done: number) => void steps.push(done);
  const file = await client.upload(id, plain(content, 'dossier/a.bin'), { onProgress });
  expect(file).toMatchObject({ kind: 'file', name: 'a.bin', size: content.length });
  expect(steps).toHaveLength(4);
  expect(steps).toEqual(steps.toSorted((a, b) => a - b));
  expect(steps.at(-1)).toBe(1);

  await client.send(id, { text: 'tiens', file });
  await expect.poll(() => screen.friend?.last?.state, SOON).toBe('sent');
  expect(screen.friend?.last).toMatchObject({ kind: 'file', text: 'tiens', file });
  expect(await texts(zoe, id)).toEqual(['bonjour', 'tiens']);
  expect(await same(await received(zoe, file), content)).toBe(true);

  steps.length = 0;
  const back = await client.download(file, { onProgress });
  expect(back.type).toBe('application/octet-stream');
  expect(await same(back, content)).toBe(true);
  expect(steps.at(-1)).toBe(1);

  const { used, limit } = await client.storageUse();
  expect(used).toBeGreaterThan(content.length);
  expect(limit).toBe(5 * 1024 * MIB);

  const empty = await client.upload(id, plain(bytes(0)), {});
  expect((await client.download(empty, {})).size).toBe(0);
});

test('a voice or a video says its format, never a web page', async () => {
  const { client, id } = await friends(await openTab());
  const mp4 = new TextEncoder().encode('\0\0\0\x18ftypmp42');
  const webm = Uint8Array.of(0x1a, 0x45, 0xdf, 0xa3, 1, 2);
  const page = new TextEncoder().encode('<script>alert(1)</script>');
  const voice: Details = { kind: 'voice', seconds: 1, bars: [1, 2] };
  const video: Details = { kind: 'video', width: 10, height: 10, preview: '' };
  const cases: [Uint8Array<ArrayBuffer>, Details, string][] = [
    [mp4, voice, 'audio/mp4'],
    [webm, voice, 'audio/webm'],
    [mp4, video, 'video/mp4'],
    [webm, video, 'video/webm'],
    [page, voice, 'application/octet-stream'],
    [mp4, { kind: 'file' }, 'application/octet-stream'],
  ];
  for (const [content, details, type] of cases) {
    const file = await client.upload(id, { blob: new Blob([content]), name: 'a', details }, {});
    expect((await client.download(file, {})).type).toBe(type);
  }
});

test('messages leave while a file is on its way', async () => {
  const { client, screen, zoe, id } = await friends(await openTab());
  await commands.hold(CHUNKS);
  const uploading = client.upload(id, plain(bytes(MIB)), {});
  await commands.isHeld(CHUNKS);
  await client.send(id, { text: 'pendant ce temps' });
  await expect.poll(() => screen.friend?.last, SOON).toMatchObject({
    text: 'pendant ce temps',
    state: 'sent',
  });
  await zoe.compose(id, JSON.stringify({ text: 'je vois' }));
  await texts(zoe, id);
  await expect.poll(() => screen.received, SOON).toContain('je vois');
  await commands.release(CHUNKS);
  expect(await uploading).toMatchObject({ size: MIB });
});

test('an upload survives a cut', async () => {
  const tab = await openTab();
  const { client, screen, zoe, id } = await friends(tab);
  const content = bytes(2.5 * MIB);
  const steps: number[] = [];
  await commands.hold(CHUNKS);
  const uploading = client.upload(id, plain(content), { onProgress: (done) => steps.push(done) });
  await commands.isHeld(CHUNKS);
  await commands.block(SERVER);
  await commands.release(CHUNKS);
  await expect.poll(() => screen.news?.online, SOON).toBe(false);
  await expect.poll(() => commands.blocked(), { timeout: 10_000 }).toBeGreaterThanOrEqual(3);
  expect(steps.at(-1)).toBeLessThan(1);

  await commands.unblock(SERVER);
  tab.window.dispatchEvent(new Event('online'));
  const file = await uploading;
  expect(steps.at(-1)).toBe(1);
  expect(await same(await received(zoe, file), content)).toBe(true);
});

test('a cancelled upload sends nothing more', async () => {
  const { client, id } = await friends(await openTab());
  await commands.hold(CHUNKS);
  const cancel = new AbortController();
  await commands.requested();
  const uploading = client.upload(id, plain(bytes(3 * MIB)), { signal: cancel.signal });
  await commands.isHeld(CHUNKS);
  cancel.abort();
  await expect(uploading).rejects.toThrow('aborted');
  await commands.release(CHUNKS);
  await commands.unblock(CHUNKS);
  // Un autre envoi passe, et le premier n'a rien envoyé de plus.
  const other = await client.upload(id, plain(bytes(10)), {});
  const paths = await chunksSent();
  expect(paths).toHaveLength(2);
  expect(paths.at(-1)).toBe(`/v1/files/${other.id}/0`);

  const never = client.upload(id, plain(bytes(10)), { signal: AbortSignal.abort() });
  await expect(never).rejects.toThrow('aborted');
  expect(await chunksSent()).toEqual([]);
});

test('two uploads at a time, and the others follow', async () => {
  const { client, id } = await friends(await openTab());
  await commands.hold(CHUNKS);
  await commands.requested();
  const uploads = [1, 2, 3, 4].map((size) => client.upload(id, plain(bytes(size)), {}));
  await commands.isHeld(CHUNKS);
  await new Promise((resolve) => setTimeout(resolve, 1_000));
  expect(await chunksSent()).toHaveLength(2);
  await commands.release(CHUNKS);
  expect((await Promise.all(uploads)).map(({ size }) => size)).toEqual([1, 2, 3, 4]);
});

test('a file that changed on disk is refused', async () => {
  const { client, id } = await friends(await openTab());
  const folder = await navigator.storage.getDirectory();
  const handle = await folder.getFileHandle('notes.txt', { create: true });
  const write = async (content: string) => {
    const writing = await handle.createWritable();
    await writing.write(content);
    await writing.close();
  };
  await write('avant');
  const blob = await handle.getFile();
  await write('après, en plus long');
  const uploading = client.upload(id, { blob, name: 'notes.txt', details: { kind: 'file' } }, {});
  await expect(uploading).rejects.toMatchObject({ code: 'invalid_file' });
  await folder.removeEntry('notes.txt');
});

test('too large, or gone: said at once', async () => {
  const { client, id } = await friends(await openTab());
  await commands.requested();
  const huge = new Blob(Array<Blob>(101).fill(new Blob([bytes(MIB)])));
  const uploading = client.upload(id, { blob: huge, name: 'film.mkv', details: { kind: 'file' } }, {});
  await expect(uploading).rejects.toMatchObject({ code: 'file_too_large' });
  expect(await chunksSent()).toEqual([]);

  const file = await client.upload(id, plain(bytes(10)), {});
  const lost = client.download({ ...file, id: 'AAECAwQFBgcICQoLDA0ODw' }, {});
  await expect(lost).rejects.toMatchObject({ code: 'file_gone' });
  const forged = client.download({ ...file, key: 'A'.repeat(43) }, {});
  await expect(forged).rejects.toMatchObject({ code: 'invalid_file' });
});
