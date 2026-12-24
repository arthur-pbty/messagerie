//! La vraie taille d'une image, lue avant que le navigateur ne la dessine : une app
//! trafiquée peut en annoncer une autre, et remplir la mémoire avec un petit fichier.

type Format = 'jpeg' | 'png' | 'gif' | 'webp';
type Size = { format: Format; width: number; height: number };

/** Nos photos font 2 560 pixels au plus. */
const MOST_PIXELS = 24_000_000;
const LONGEST_SIDE = 16_000;
const LARGEST_PREVIEW_SIDE = 64;
/** La taille est toujours au début. */
const HEADER_BYTES = 1024 * 1024;

export async function isDrawable(image: Blob): Promise<boolean> {
  const size = sizeOf(new Uint8Array(await image.slice(0, HEADER_BYTES).arrayBuffer()));
  if (!size) return false;
  const { width, height } = size;
  return Math.max(width, height) <= LONGEST_SIDE && width * height <= MOST_PIXELS;
}

export function isPreview(bytes: Uint8Array): boolean {
  const size = sizeOf(bytes);
  return size?.format === 'jpeg' && Math.max(size.width, size.height) <= LARGEST_PREVIEW_SIDE;
}

/** `null` si ce n'est pas une image connue, ou si elle est abîmée. */
function sizeOf(bytes: Uint8Array): Size | null {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const starts = (text: string, at = 0) =>
    [...text].every((letter, i) => bytes[at + i] === letter.charCodeAt(0));
  try {
    const size = starts('\xff\xd8')
      ? jpeg(view)
      : starts('\x89PNG\r\n\x1a\n') && starts('IHDR', 12)
        ? ({ format: 'png', width: view.getUint32(16), height: view.getUint32(20) } as const)
        : starts('GIF8')
          ? gif(view)
          : starts('RIFF') && starts('WEBP', 8)
            ? webp(view, starts)
            : null;
    return size && size.width > 0 && size.height > 0 ? size : null;
  } catch (error) {
    // Le fichier s'arrête avant sa taille.
    if (error instanceof RangeError) return null;
    throw error;
  }
}

function jpeg(view: DataView): Size | null {
  for (let at = 2; ; ) {
    if (view.getUint8(at) !== 0xff) return null;
    const marker = view.getUint8(at + 1);
    // Du remplissage.
    if (marker === 0xff) {
      at++;
      continue;
    }
    // SOF0 à SOF15, sans les tables (DHT, JPG, DAC) qui sont au milieu.
    if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) {
      return { format: 'jpeg', height: view.getUint16(at + 5), width: view.getUint16(at + 7) };
    }
    // L'image commence, ou finit, sans avoir dit sa taille.
    if (marker === 0xda || marker === 0xd9) return null;
    at += 2 + view.getUint16(at + 2);
  }
}

/** Une image plus grande que son écran l'agrandit. */
function gif(view: DataView): Size | null {
  const colors = (flags: number) => (flags & 0x80 ? 3 << ((flags & 7) + 1) : 0);
  let [width, height] = [view.getUint16(6, true), view.getUint16(8, true)];
  for (let at = 13 + colors(view.getUint8(10)); ; ) {
    const block = view.getUint8(at);
    if (block === 0x2c) {
      width = Math.max(width, view.getUint16(at + 1, true) + view.getUint16(at + 5, true));
      height = Math.max(height, view.getUint16(at + 3, true) + view.getUint16(at + 7, true));
      return { format: 'gif', width, height };
    }
    if (block !== 0x21) return null;
    at += 2;
    for (let length; (length = view.getUint8(at++)); ) at += length;
  }
}

function webp(view: DataView, starts: (text: string, at: number) => boolean): Size | null {
  const format = 'webp';
  if (starts('VP8X', 12)) {
    const side = (at: number) => 1 + view.getUint16(at, true) + (view.getUint8(at + 2) << 16);
    return { format, width: side(24), height: side(27) };
  }
  if (starts('VP8L', 12)) {
    const bits = view.getUint32(21, true);
    return { format, width: 1 + (bits & 0x3fff), height: 1 + ((bits >>> 14) & 0x3fff) };
  }
  if (starts('VP8 ', 12)) {
    const side = (at: number) => view.getUint16(at, true) & 0x3fff;
    return { format, width: side(26), height: side(28) };
  }
  return null;
}
