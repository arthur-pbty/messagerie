//! Prépare une photo ou une vidéo avant de l'envoyer.

import type { Details, Prepared } from '../core/types.ts';
import { isPreview } from './dimensions.ts';

const LARGEST_SIDE = 2_560;
const QUALITY = 0.85;
/** Quelques couleurs floues, le temps que l'image arrive. */
const PREVIEW_SIDE = 24;
const PREVIEW_QUALITY = 0.6;
/** Certains téléphones ne montrent rien d'une vidéo avant qu'on la lance. */
const LONGEST_FILM_MILLISECONDS = 5_000;
const LONGEST_IMAGE_MILLISECONDS = 1_000;

type Source = ImageBitmap | HTMLVideoElement;
type Size = { width: number; height: number };

/**
 * Une photo redessinée : allégée, à l'endroit, et sans ce que l'appareil y a noté,
 * comme le lieu. Un GIF reste tel quel, pour rester animé. `null` si ce navigateur ne
 * sait pas la lire. Marche aussi dans un Worker.
 */
export async function photo(file: File): Promise<Prepared | null> {
  if (file.type && !file.type.startsWith('image/')) return null;
  const image = await createImageBitmap(file).catch(() => null);
  if (!image) return null;
  try {
    if (await isGif(file)) {
      const { width, height } = image;
      const details: Details = {
        kind: 'image',
        type: 'image/gif',
        width,
        height,
        preview: await previewOf(image, image),
      };
      return { blob: file, name: file.name, details };
    }
    const size = fitted(image, LARGEST_SIDE);
    const blob = await draw(image, size, QUALITY);
    const preview = await previewOf(image, image);
    return {
      blob,
      name: 'photo.jpg',
      details: { kind: 'image', type: 'image/jpeg', ...size, preview },
    };
  } finally {
    image.close();
  }
}

/** Une vidéo telle quelle, avec sa première image pour aperçu. `null` si ce navigateur ne sait pas la lire. */
export async function film(file: File): Promise<Prepared | null> {
  if (!file.type.startsWith('video/')) return null;
  const video = document.createElement('video');
  video.muted = true;
  video.playsInline = true;
  video.preload = 'auto';
  const visible = firstImage(video);
  video.src = URL.createObjectURL(file);
  try {
    await new Promise<void>((resolve, reject) => {
      video.onloadeddata = () => resolve();
      video.onerror = reject;
      setTimeout(reject, LONGEST_FILM_MILLISECONDS);
    });
    const size = { width: video.videoWidth, height: video.videoHeight };
    if (!size.width || !size.height) return null;
    await visible;
    const details: Details = { kind: 'video', ...size, preview: await previewOf(video, size) };
    return { blob: file, name: file.name, details };
  } catch {
    return null;
  } finally {
    URL.revokeObjectURL(video.src);
    video.removeAttribute('src');
    video.load();
  }
}

/**
 * `loadeddata` arrive parfois juste avant l'image : l'aperçu serait blanc. À demander avant de
 * charger la vidéo. Dans un onglet caché, l'image peut ne jamais être annoncée.
 */
function firstImage(video: HTMLVideoElement): Promise<void> {
  return new Promise((resolve) => {
    video.requestVideoFrameCallback?.(() => resolve());
    video.addEventListener('loadeddata', () => setTimeout(resolve, LONGEST_IMAGE_MILLISECONDS));
  });
}

/** L'image d'un aperçu, à mettre dans `src`. Vide si elle est piégée ou abîmée. */
export function previewUrl(preview: string): string {
  const base64 = preview.replaceAll('-', '+').replaceAll('_', '/');
  const bytes = Uint8Array.from(atob(base64), (letter) => letter.charCodeAt(0));
  return isPreview(bytes) ? `data:image/jpeg;base64,${base64}` : '';
}

/** Le type annoncé peut mentir. */
async function isGif(file: File): Promise<boolean> {
  return (await file.slice(0, 4).text()) === 'GIF8';
}

function fitted({ width, height }: Size, side: number): Size {
  const scale = Math.min(1, side / Math.max(width, height));
  const scaled = (length: number) => Math.max(1, Math.round(length * scale));
  return { width: scaled(width), height: scaled(height) };
}

async function draw(source: Source, { width, height }: Size, quality: number): Promise<Blob> {
  const canvas = new OffscreenCanvas(width, height);
  const context = canvas.getContext('2d')!;
  // Un JPEG n'est jamais transparent : sans fond, il serait noir.
  context.fillStyle = '#ffffff';
  context.fillRect(0, 0, width, height);
  context.imageSmoothingQuality = 'high';
  context.drawImage(source, 0, 0, width, height);
  return canvas.convertToBlob({ type: 'image/jpeg', quality });
}

async function previewOf(source: Source, size: Size): Promise<string> {
  const small = await draw(source, fitted(size, PREVIEW_SIDE), PREVIEW_QUALITY);
  const bytes = new Uint8Array(await small.arrayBuffer());
  const text = btoa(String.fromCharCode(...bytes));
  return text.replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
}
