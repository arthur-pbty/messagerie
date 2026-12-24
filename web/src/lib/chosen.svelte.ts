//! Les fichiers choisis, pas encore envoyés.

import type { Prepared } from '../core/types.ts';
import { previewUrl } from './pictures.ts';

export const MOST_AT_ONCE = 10;
export const LARGEST_FILE = 100 * 1024 * 1024;

let picked = 0;

export class Chosen {
  readonly key = picked++;
  readonly name: string;
  readonly ready: Promise<Prepared>;
  size = $state(0);
  /** L'adresse d'une image à montrer. Vide pour un simple fichier. */
  thumbnail = $state('');
  #url = '';

  constructor(file: File, prepare: (file: File) => Promise<Prepared>) {
    this.name = file.name;
    this.size = file.size;
    this.ready = prepare(file).then((prepared) => {
      const { blob, details } = prepared;
      this.size = blob.size;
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
