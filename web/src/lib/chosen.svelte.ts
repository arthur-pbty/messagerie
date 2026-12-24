//! Les fichiers choisis, pas encore envoyés.

import type { Prepared } from '../core/types.ts';
import { previewUrl } from './pictures.ts';

export const MOST_AT_ONCE = 10;
export const LARGEST_FILE = 100 * 1024 * 1024;

/** Certains navigateurs ne donnent pas de type aux photos qu'ils ne connaissent pas. */
const PHOTO = /\.(avif|bmp|dng|gif|hei[cf]|jpe?g|jxl|png|tiff?|webp)$/i;

let picked = 0;

export class Chosen {
  readonly key = picked++;
  readonly name: string;
  readonly ready: Promise<Prepared>;
  /** Une photo que ce navigateur ne sait pas lire : elle garderait son lieu. */
  unreadable = false;
  size = $state(0);
  /** L'adresse d'une image à montrer. Vide pour un simple fichier. */
  thumbnail = $state('');
  #url = '';

  constructor(file: File, prepare: (file: File, asIs: boolean) => Promise<Prepared>, asIs = false) {
    this.name = file.name;
    this.size = file.size;
    this.ready = prepare(file, asIs).then((prepared) => {
      const { blob, details } = prepared;
      this.size = blob.size;
      const photo = file.type ? /^image\/(?!svg)/.test(file.type) : PHOTO.test(file.name);
      this.unreadable = !asIs && photo && details.kind === 'file';
      if (details.kind === 'image') this.#url = this.thumbnail = URL.createObjectURL(blob);
      if (details.kind === 'video') this.thumbnail = previewUrl(details.preview);
      return prepared;
    });
  }

  /** À appeler quand il n'est plus à l'écran. */
  forget(): void {
    if (this.#url) URL.revokeObjectURL(this.#url);
  }
}

/** Les fichiers déposés ou collés, sans les dossiers, qui ne se lisent pas. */
export function filesOf(data: DataTransfer | null): File[] {
  return [...(data?.items ?? [])].flatMap((item) => {
    if (item.kind !== 'file' || item.webkitGetAsEntry?.()?.isDirectory) return [];
    return item.getAsFile() ?? [];
  });
}
