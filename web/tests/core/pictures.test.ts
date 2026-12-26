import { afterEach, beforeEach, expect, test } from 'vitest';
import type { Client, Prepared } from '../../src/core/types.ts';
import { openTab, ready, resetBrowser } from './tab.ts';

let client: Client;
beforeEach(async () => {
  client = await ready(await openTab());
});
afterEach(resetBrowser);

type Draw = (context: OffscreenCanvasRenderingContext2D) => void;

async function drawn(width: number, height: number, draw: Draw, type: string): Promise<Blob> {
  const canvas = new OffscreenCanvas(width, height);
  draw(canvas.getContext('2d')!);
  return canvas.convertToBlob({ type });
}

/** À gauche en rouge, à droite en bleu. */
const twoHalves: Draw = (context) => {
  const { width, height } = context.canvas;
  context.fillStyle = '#ff0000';
  context.fillRect(0, 0, width / 2, height);
  context.fillStyle = '#0000ff';
  context.fillRect(width / 2, 0, width / 2, height);
};

/** Comme un téléphone tenu debout : à tourner d'un quart de tour, et prise quelque part. */
function withPlace(jpeg: Uint8Array): Uint8Array<ArrayBuffer> {
  const place = new TextEncoder().encode('43.2965 N, 5.3698 E\0');
  const exif = new DataView(new ArrayBuffer(8 + 2 + 2 * 12 + 4 + place.length));
  const entry = (at: number, tag: number, type: number, count: number, value: number) => {
    exif.setUint16(at, tag);
    exif.setUint16(at + 2, type);
    exif.setUint32(at + 4, count);
    if (type === 3) exif.setUint16(at + 8, value);
    else exif.setUint32(at + 8, value);
  };
  exif.setUint32(0, 0x4d4d002a);
  exif.setUint32(4, 8);
  exif.setUint16(8, 2);
  entry(10, 0x010e, 2, place.length, 38);
  entry(22, 0x0112, 3, 1, 6);
  new Uint8Array(exif.buffer).set(place, 38);

  const length = 2 + 6 + exif.byteLength;
  const header = [0xff, 0xe1, length >> 8, length & 0xff, ...new TextEncoder().encode('Exif\0\0')];
  const parts = [jpeg.slice(0, 2), Uint8Array.from(header), new Uint8Array(exif.buffer), jpeg.slice(2)];
  const whole = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
  let at = 0;
  for (const part of parts) {
    whole.set(part, at);
    at += part.length;
  }
  return whole;
}

const textOf = async (blob: Blob) => new TextDecoder('latin1').decode(await blob.arrayBuffer());

async function colorAt(blob: Blob, x: number, y: number): Promise<number[]> {
  const image = await createImageBitmap(blob);
  const context = new OffscreenCanvas(image.width, image.height).getContext('2d')!;
  context.drawImage(image, 0, 0);
  return [...context.getImageData(x, y, 1, 1).data.slice(0, 3)];
}

const isRed = ([red, , blue]: number[]) => red! > 200 && blue! < 60;
const isBlue = ([red, , blue]: number[]) => red! < 60 && blue! > 200;

const file = (content: BlobPart, name: string, type = '') => new File([content], name, { type });

function preview({ details }: Prepared): Uint8Array<ArrayBuffer> {
  if (!('preview' in details)) throw new Error("pas d'aperçu");
  const text = atob(details.preview.replaceAll('-', '+').replaceAll('_', '/'));
  return Uint8Array.from(text, (letter) => letter.charCodeAt(0));
}

test('a photo loses its place and stands upright', async () => {
  const jpeg = await drawn(4_000, 3_000, twoHalves, 'image/jpeg');
  const taken = withPlace(new Uint8Array(await jpeg.arrayBuffer()));
  expect(await textOf(new Blob([taken]))).toContain('43.2965');

  const photo = await client.prepare(file(taken, 'IMG_20261224_Marseille.jpg', 'image/jpeg'));
  expect(photo.name).toBe('photo.jpg');
  expect(photo.details).toMatchObject({
    kind: 'image',
    type: 'image/jpeg',
    width: 1_920,
    height: 2_560,
  });
  expect(photo.blob.type).toBe('image/jpeg');
  const content = await textOf(photo.blob);
  expect(content).not.toContain('43.2965');
  expect(content).not.toContain('Exif');
  const image = await createImageBitmap(photo.blob);
  expect([image.width, image.height]).toEqual([1_920, 2_560]);
  expect(await colorAt(photo.blob, 960, 200)).toSatisfy(isRed);
  expect(await colorAt(photo.blob, 960, 2_400)).toSatisfy(isBlue);

  const small = await createImageBitmap(new Blob([preview(photo)]));
  expect([small.width, small.height]).toEqual([18, 24]);
  expect(preview(photo).length).toBeLessThan(2_000);
});

test('a small photo is not enlarged, a GIF is untouched, a broken photo is a file', async () => {
  const png = await drawn(30, 20, (context) => context.fillRect(0, 0, 5, 5), 'image/png');
  const small = await client.prepare(file(png, 'logo.png', 'image/png'));
  expect(small.details).toMatchObject({ kind: 'image', type: 'image/jpeg', width: 30, height: 20 });
  // La transparence devient du blanc, et non du noir.
  expect(Math.min(...(await colorAt(small.blob, 25, 15)))).toBeGreaterThan(245);

  // 1 × 1 pixel, et un type qui ment.
  const dot = Uint8Array.from(
    atob('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7'),
    (letter) => letter.charCodeAt(0),
  );
  const original = file(dot, 'chat.gif', 'image/png');
  const gif = await client.prepare(original);
  expect(gif).toMatchObject({ name: 'chat.gif', details: { kind: 'image', type: 'image/gif' } });
  expect(await textOf(gif.blob)).toBe(await textOf(original));

  for (const [content, name, type] of [
    ['pas une image', 'photo.jpg', 'image/jpeg'],
    ['<script>alert(1)</script>', 'photo.jpg', 'image/jpeg'],
    ['', 'vide.png', 'image/png'],
    ['pas une vidéo', 'film.mp4', 'video/mp4'],
    ['bonjour', 'lettre.txt', 'text/plain'],
    ['sans type', 'lettre', ''],
  ] as const) {
    const kept = file(content, name, type);
    const prepared = await client.prepare(kept);
    expect(prepared).toMatchObject({ name, details: { kind: 'file' } });
    expect(await prepared.blob.text()).toBe(content);
  }
});

test('a photo sent as a file is left alone', async () => {
  const jpeg = await drawn(300, 200, twoHalves, 'image/jpeg');
  const original = file(withPlace(new Uint8Array(await jpeg.arrayBuffer())), 'scan.jpg', 'image/jpeg');
  const kept = await client.prepare(original, true);
  expect(kept).toMatchObject({ name: 'scan.jpg', details: { kind: 'file' } });
  expect(await textOf(kept.blob)).toBe(await textOf(original));
});

test('a video keeps its content and shows its first image', async () => {
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [320, 240];
  const context = canvas.getContext('2d')!;
  const paint = () => {
    context.fillStyle = '#ff0000';
    context.fillRect(0, 0, 320, 240);
  };
  // Avant de filmer : la première image serait sinon vide.
  paint();
  const recorder = new MediaRecorder(canvas.captureStream(30), { mimeType: 'video/webm' });
  const parts: Blob[] = [];
  recorder.ondataavailable = ({ data }) => void parts.push(data);
  const stopped = new Promise((resolve) => (recorder.onstop = resolve));
  recorder.start();
  for (let frame = 0; frame < 20; frame++) {
    paint();
    await new Promise(requestAnimationFrame);
  }
  recorder.stop();
  await stopped;

  const film = file(new Blob(parts), 'film.webm', 'video/webm');
  const prepared = await client.prepare(film);
  expect(prepared).toMatchObject({
    name: 'film.webm',
    details: { kind: 'video', width: 320, height: 240 },
  });
  expect(prepared.blob.size).toBe(film.size);
  // Un aperçu sur cent était blanc.
  for (let time = 0; time < 100; time++) {
    const again = await client.prepare(film);
    expect(await colorAt(new Blob([preview(again)]), 12, 9)).toSatisfy(isRed);
  }
});
