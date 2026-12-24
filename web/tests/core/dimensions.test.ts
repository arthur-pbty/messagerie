import { expect, test } from 'vitest';
import { isDrawable, isPreview } from '../../src/lib/dimensions.ts';

async function drawn(width: number, height: number, type: string): Promise<Uint8Array<ArrayBuffer>> {
  const canvas = new OffscreenCanvas(width, height);
  canvas.getContext('2d')!.fillRect(0, 0, width, height);
  const blob = await canvas.convertToBlob({ type });
  expect(blob.type).toBe(type);
  return new Uint8Array(await blob.arrayBuffer());
}

const GIF = 'R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';
const gif = (width: number, height: number, inside = 1) => {
  const bytes = Uint8Array.from(atob(GIF), (letter) => letter.charCodeAt(0));
  const view = new DataView(bytes.buffer);
  view.setUint16(6, width, true);
  view.setUint16(8, height, true);
  // La taille de la première image, après l'écran, les couleurs et une extension.
  view.setUint16(13 + 6 + 8 + 5, inside, true);
  view.setUint16(13 + 6 + 8 + 7, inside, true);
  return bytes;
};

test('ordinary pictures are drawn, whatever their format', async () => {
  for (const type of ['image/jpeg', 'image/png', 'image/webp']) {
    for (const [width, height] of [[1, 1], [300, 200], [2_560, 1_920]] as const) {
      expect(await isDrawable(new Blob([await drawn(width, height, type)])), type).toBe(true);
    }
  }
  expect(await isDrawable(new Blob([gif(320, 240)]))).toBe(true);
});

test('a small file that would fill the memory is never drawn', async () => {
  for (const type of ['image/jpeg', 'image/png', 'image/webp']) {
    const huge = await drawn(8_000, 8_000, type);
    expect(huge.length, type).toBeLessThan(2_000_000);
    expect(await isDrawable(new Blob([huge])), type).toBe(false);
  }
  expect(await isDrawable(new Blob([gif(60_000, 60_000)]))).toBe(false);
  expect(await isDrawable(new Blob([gif(1, 1, 60_000)])), 'une image plus grande que son écran').toBe(false);
  for (const text of ['', '<svg xmlns="http://www.w3.org/2000/svg" width="1"/>', 'GIF8', '\xff\xd8']) {
    expect(await isDrawable(new Blob([text])), text).toBe(false);
  }
});

test('a preview is a tiny JPEG and nothing else', async () => {
  expect(isPreview(await drawn(24, 18, 'image/jpeg'))).toBe(true);
  expect(isPreview(await drawn(24, 18, 'image/webp'))).toBe(false);
  expect(isPreview(await drawn(500, 500, 'image/jpeg'))).toBe(false);
  expect(isPreview(new Uint8Array())).toBe(false);
});
