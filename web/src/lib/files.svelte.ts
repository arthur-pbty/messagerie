//! Les fichiers reçus, gardés en mémoire tant que l'app est ouverte.

import type { Attachment as Attach } from 'svelte/attachments';
import { isDrawable } from './dimensions.ts';
import { CoreError, type Attachment, type Watched } from '../core/types.ts';

/** Au-delà, les plus anciens à avoir servi sont oubliés. */
const LARGEST_SHELF = 200 * 1024 * 1024;

type Kept = { url: string; size: number; drawable: Promise<boolean> };
type Arriving = {
  url: Promise<string>;
  cancel: AbortController;
  waiting: number;
  watching: Set<(done: number) => void>;
};

export class Files {
  /** Le dernier à avoir servi est à la fin. */
  readonly #kept = new Map<string, Kept>();
  readonly #arriving = new Map<string, Arriving>();

  constructor(
    private readonly download: (file: Attachment, watched: Watched) => Promise<Blob>,
  ) {}

  /** Une adresse pour ce fichier, téléchargé s'il le faut. */
  async url(file: Attachment, { signal, onProgress }: Watched = {}): Promise<string> {
    signal?.throwIfAborted();
    const kept = this.#kept.get(file.id);
    if (kept) {
      this.#kept.delete(file.id);
      this.#kept.set(file.id, kept);
      return kept.url;
    }
    const arriving = this.#arriving.get(file.id) ?? this.#fetch(file);
    arriving.waiting++;
    if (onProgress) arriving.watching.add(onProgress);
    let leave!: () => void;
    const left = new Promise<never>((_, reject) => {
      leave = () => reject(signal!.reason);
      signal?.addEventListener('abort', leave);
    });
    try {
      return await Promise.race([arriving.url, left]);
    } finally {
      signal?.removeEventListener('abort', leave);
      if (onProgress) arriving.watching.delete(onProgress);
      // Plus personne n'attend : la place est pour les autres.
      if (!--arriving.waiting) {
        arriving.cancel.abort();
        if (this.#arriving.get(file.id) === arriving) this.#arriving.delete(file.id);
      }
    }
  }

  #fetch(file: Attachment): Arriving {
    const cancel = new AbortController();
    const watching: Arriving['watching'] = new Set();
    const watched: Watched = {
      signal: cancel.signal,
      onProgress: (done) => watching.forEach((watch) => watch(done)),
    };
    const url = this.download(file, watched).then((blob) => {
      cancel.signal.throwIfAborted();
      return this.keep(file, blob);
    });
    url.catch(() => {});
    const arriving = { url, cancel, waiting: 0, watching };
    this.#arriving.set(file.id, arriving);
    return arriving;
  }

  /** Celui-ci est déjà là : nous venons de l'envoyer. */
  keep({ id }: Attachment, blob: Blob): string {
    this.forget(id);
    // Une adresse `blob:` ne doit jamais pouvoir s'ouvrir comme une page.
    const harmless = /^(audio|image|video)\/(?!svg)/.test(blob.type);
    const kept = harmless ? blob : blob.slice(0, blob.size, 'application/octet-stream');
    const url = URL.createObjectURL(kept);
    this.#kept.set(id, { url, size: blob.size, drawable: isDrawable(blob).catch(() => false) });
    let total = 0;
    for (const { size } of this.#kept.values()) total += size;
    for (const [oldest, { size }] of this.#kept) {
      if (total <= LARGEST_SHELF || oldest === id) break;
      this.forget(oldest);
      total -= size;
    }
    return url;
  }

  /** `false` : cette image remplirait la mémoire, ou n'en est pas une. */
  async drawable({ id }: Attachment): Promise<boolean> {
    return (await this.#kept.get(id)?.drawable) ?? false;
  }

  forget(id: string): void {
    const kept = this.#kept.get(id);
    if (kept) URL.revokeObjectURL(kept.url);
    this.#kept.delete(id);
  }

  clear(): void {
    for (const { cancel } of this.#arriving.values()) cancel.abort();
    for (const id of [...this.#kept.keys()]) this.forget(id);
  }

  /** L'enregistre dans les téléchargements. */
  async save(file: Attachment, watched?: Watched): Promise<void> {
    const link = document.createElement('a');
    link.href = await this.url(file, watched);
    link.download = file.name;
    link.click();
  }
}

/** Rien n'est téléchargé pour un message qu'on ne regarde pas. */
export const whenSeen =
  (shelved: Shelved): Attach =>
  (element) => {
    const observer = new IntersectionObserver((seen) => {
      if (!seen.some(({ isIntersecting }) => isIntersecting)) return;
      observer.disconnect();
      void shelved.load();
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
      shelved.cancel();
    };
  };

/** Un fichier qu'un message montre : à demander, en route, ou là. */
export class Shelved {
  url = $state('');
  /** De 0 à 1. `null` : rien n'est en route. */
  progress = $state<number | null>(null);
  /** Le code de l'erreur. */
  failure = $state('');
  /** Une image à ne pas montrer. */
  trapped = $state(false);
  #cancel: AbortController | undefined;

  constructor(
    private readonly files: Files,
    private readonly file: Attachment,
  ) {}

  load = (): Promise<void> =>
    this.#follow(async (watched) => {
      const url = await this.files.url(this.file, watched);
      if (this.file.kind === 'image' && !(await this.files.drawable(this.file))) this.trapped = true;
      else this.url = url;
    });

  save = (): Promise<void> => this.#follow((watched) => this.files.save(this.file, watched));

  cancel = (): void => this.#cancel?.abort();

  async #follow(work: (watched: Watched) => Promise<void>): Promise<void> {
    if (this.progress !== null) return;
    const { signal } = (this.#cancel = new AbortController());
    this.progress = 0;
    this.failure = '';
    try {
      await work({ signal, onProgress: (done) => (this.progress = done) });
    } catch (error) {
      if (signal.aborted) return;
      if (!(error instanceof CoreError)) console.error(error);
      this.failure = error instanceof CoreError ? error.code : 'unavailable';
    } finally {
      this.progress = null;
    }
  }
}
