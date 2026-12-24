//! Envoyer et recevoir des fichiers dans le Worker, sans retenir le reste.

import type { Files } from './pkg/messagerie_wasm.js';
import type { Attachment, Details } from './types.ts';

/** La taille des morceaux que le noyau attend. */
const CHUNK_BYTES = 1024 * 1024;
/**
 * Dans chaque sens. Un navigateur n'ouvre que six connexions à la fois : il en faut
 * une pour écrire, et une pour attendre les nouveautés.
 */
const AT_ONCE = 2;
const LONGEST_CHUNK_MILLISECONDS = 60_000;
/** Le serveur redémarre peut-être. Ensuite, il est vraiment en panne. */
const SERVER_RETRIES = 4;

export type Watch = { signal: AbortSignal; onProgress(done: number): void };

/** Ce que le Worker fournit. */
export type Host = {
  /** De quoi faire un transfert. `undefined` sans compte. */
  files(limit: () => AbortSignal): Promise<Files | undefined>;
  /** Rend la main quand il est temps de réessayer. */
  comeback(failures: number, signal: AbortSignal): Promise<void>;
};

export class Transfers {
  readonly #sending = new Lane();
  readonly #receiving = new Lane();

  constructor(private readonly host: Host) {}

  upload(
    { signal, onProgress }: Watch,
    id: string,
    blob: Blob,
    name: string,
    details: Details,
  ): Promise<Attachment> {
    return this.#sending.run(signal, async () => {
      const { size } = blob;
      const sending = await this.#insist(signal, async () =>
        (await this.#open(signal)).send(id, size),
      );
      let sent = 0;
      do {
        const bytes = await read(blob, sent);
        await this.#insist(signal, (again) => (again ? sending.resend() : sending.push(bytes)));
        sent += bytes.length;
        onProgress(size ? sent / size : 1);
      } while (sent < size);
      return JSON.parse(sending.finish(name, JSON.stringify(details)));
    });
  }

  download({ signal, onProgress }: Watch, file: Attachment): Promise<Blob> {
    return this.#receiving.run(signal, async () => {
      const receiving = (await this.#open(signal)).receive(JSON.stringify(file));
      const parts: Blob[] = [];
      let received = 0;
      for (;;) {
        const bytes = await this.#insist(signal, () => receiving.next());
        if (!bytes) break;
        // Un `Blob` par morceau : le navigateur peut les ranger sur le disque.
        parts.push(new Blob([bytes as Uint8Array<ArrayBuffer>]));
        received += bytes.length;
        onProgress(file.size ? received / file.size : 1);
      }
      return new Blob(parts, { type: typeOf(file, await parts[0]?.slice(0, 8).arrayBuffer()) });
    });
  }

  async #open(signal: AbortSignal): Promise<Files> {
    const limit = () =>
      AbortSignal.any([signal, AbortSignal.timeout(LONGEST_CHUNK_MILLISECONDS)]);
    const files = await this.host.files(limit);
    if (!files) throw 'session_revoked';
    return files;
  }

  /** Recommence tant que le réseau manque. */
  async #insist<T>(signal: AbortSignal, work: (again: boolean) => Promise<T>): Promise<T> {
    for (let failures = 0; ; failures++) {
      signal.throwIfAborted();
      try {
        return await work(failures > 0);
      } catch (error) {
        signal.throwIfAborted();
        const temporary =
          error === 'network' || (error === 'server' && failures < SERVER_RETRIES);
        if (!temporary) throw error;
        await this.host.comeback(failures, signal);
      }
    }
  }
}

/**
 * Rien ne doit pouvoir s'ouvrir comme une page. Certains navigateurs ne lisent un son
 * ou une vidéo que s'ils en connaissent le format.
 */
function typeOf(file: Attachment, head: ArrayBuffer | undefined): string {
  if (file.kind === 'image') return file.type;
  if (file.kind !== 'file' && head) {
    const start = new Uint8Array(head);
    const medium = file.kind === 'voice' ? 'audio' : 'video';
    if (String.fromCharCode(...start.slice(4)) === 'ftyp') return `${medium}/mp4`;
    if (String.fromCharCode(...start.slice(0, 4)) === '\x1a\x45\xdf\xa3') return `${medium}/webm`;
  }
  return 'application/octet-stream';
}

async function read(blob: Blob, start: number): Promise<Uint8Array> {
  try {
    return new Uint8Array(await blob.slice(start, start + CHUNK_BYTES).arrayBuffer());
  } catch {
    // Changé, déplacé ou effacé depuis qu'il a été choisi.
    throw 'invalid_file';
  }
}

/** Quelques transferts à la fois. Les autres attendent leur tour. */
class Lane {
  #free = AT_ONCE;
  readonly #waiting: (() => void)[] = [];

  async run<T>(signal: AbortSignal, work: () => Promise<T>): Promise<T> {
    if (this.#free) this.#free--;
    else await new Promise<void>((resolve) => this.#waiting.push(resolve));
    try {
      signal.throwIfAborted();
      return await work();
    } finally {
      const next = this.#waiting.shift();
      if (next) next();
      else this.#free++;
    }
  }
}
