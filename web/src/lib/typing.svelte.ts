//! « Écrit… », dans les deux sens.

import type { News } from '../core/types.ts';

/** Le temps qu'on le montre sans nouveau signe de l'ami. */
const SHOWN_MILLISECONDS = 6_000;
/** Moins que ce temps : tant qu'on écrit, l'ami le voit sans interruption. */
const TOLD_EVERY_MILLISECONDS = 4_000;

export class Typing {
  /** Les discussions où l'ami est en train d'écrire. */
  friends = $state.raw<ReadonlySet<string>>(new Set());

  readonly #ends = new Map<string, ReturnType<typeof setTimeout>>();
  #telling = false;
  readonly #told = new Map<string, number>();

  /** `tell` peut échouer : ce n'est pas grave. */
  constructor(private readonly tell: (id: string) => Promise<void>) {}

  heard({ signals, messages }: Pick<News, 'signals' | 'messages'>): void {
    for (const { conversation, fromMe, signal } of signals) {
      if (signal.kind === 'typing' && !fromMe) this.#show(conversation);
    }
    // Ce qu'il écrivait est arrivé.
    for (const { conversation, message } of messages) {
      if (!message.fromMe) this.#hide(conversation);
    }
  }

  /** À appeler à chaque touche. */
  wrote(id: string): void {
    // Le réseau traîne : inutile d'en empiler.
    if (this.#telling) return;
    const now = performance.now();
    if (now - (this.#told.get(id) ?? -Infinity) < TOLD_EVERY_MILLISECONDS) return;
    this.#told.set(id, now);
    this.#telling = true;
    this.tell(id)
      .catch(() => {})
      .finally(() => (this.#telling = false));
  }

  /** Le message est parti : la suite est un nouveau message. */
  sent(id: string): void {
    this.#told.delete(id);
  }

  #show(id: string): void {
    clearTimeout(this.#ends.get(id));
    this.#ends.set(
      id,
      setTimeout(() => this.#hide(id), SHOWN_MILLISECONDS),
    );
    this.friends = new Set(this.friends).add(id);
  }

  #hide(id: string): void {
    clearTimeout(this.#ends.get(id));
    if (!this.#ends.delete(id)) return;
    this.friends = new Set([...this.friends].filter((other) => other !== id));
  }
}
