//! Ce qui attend l'envoi d'un fichier. Si la page se ferme, il est perdu, et l'app le
//! dit la fois suivante.

import {
  CoreError,
  type Attachment,
  type Draft,
  type Message,
  type Prepared,
  type Unsent,
  type Watched,
} from '../core/types.ts';
import type { Files } from './files.svelte.ts';

/** `at` : quand il doit partir, en secondes depuis 1970. */
export type Post = { text: string; file?: Prepared; replyTo?: string; at?: number };

type Host = {
  files: Files;
  upload(id: string, file: Prepared, watched: Watched): Promise<Attachment>;
  send(id: string, draft: Draft): Promise<Message>;
  keepUnsent(unsent: Unsent[]): Promise<void>;
};
type Listener = (key: string, message: Message) => void;

let posted = 0;

export class Outgoing {
  /** De 0 à 1. */
  progress = $state(0);
  /** Le code de l'erreur. Il ne repartira que si la personne le demande. */
  failure = $state('');
  readonly cancel = new AbortController();
  /** Déjà sur le serveur : un nouvel essai ne le renvoie pas. */
  uploaded: Attachment | undefined;
  /** Comme il apparaît dans la discussion. */
  readonly shown: Message & { key: string; outgoing: Outgoing };

  constructor(
    readonly conversation: string,
    readonly post: Post,
  ) {
    const { text, file, replyTo } = post;
    const key = `posted-${posted++}`;
    this.shown = {
      id: key,
      key,
      seq: null,
      fromMe: true,
      at: null,
      kind: file ? 'file' : 'text',
      text: text.trim(),
      call: null,
      timer: null,
      lasts: null,
      file: file ? { id: key, key: '', size: file.blob.size, name: file.name, ...file.details } : null,
      edited: false,
      replyTo: replyTo ?? null,
      reactions: [],
      state: 'pending',
      outgoing: this,
    };
  }
}

export class Outbox {
  /** Dans l'ordre où ils partiront. */
  items = $state.raw<Outgoing[]>([]);
  /** Ceux d'une page fermée trop tôt, tant que la personne ne les a pas vus. */
  lost = $state.raw<Unsent[]>([]);
  readonly #listeners = new Map<string, Set<Listener>>();

  constructor(private readonly host: Host) {}

  /** Les fichiers montent ensemble, mais les messages partent dans l'ordre. */
  add(conversation: string, posts: Post[]): void {
    const added = posts.map((post) => new Outgoing(conversation, post));
    this.items = [...this.items, ...added];
    this.#note();
    let before = Promise.resolve();
    for (const item of added) before = this.#deliver(item, before);
  }

  retry(item: Outgoing): void {
    item.failure = '';
    void this.#deliver(item, Promise.resolve());
  }

  cancel(item: Outgoing): void {
    item.cancel.abort();
    this.#remove(item);
  }

  /** Le compte quitte cet appareil. */
  clear(): void {
    for (const { cancel } of this.items) cancel.abort();
    this.items = [];
    // Effacés de l'appareil avec le compte.
    this.lost = [];
  }

  takeLost(conversation: string): Unsent[] {
    const lost = this.lost.filter((one) => one.conversation === conversation);
    if (lost.length) {
      this.lost = this.lost.filter((one) => one.conversation !== conversation);
      this.#note();
    }
    return lost;
  }

  /** Pour le dire si la page se ferme avant la fin. */
  #note(): void {
    const items = this.items.map(({ conversation, post: { text, file } }) => ({
      conversation,
      text,
      ...(file && { file: { kind: file.details.kind, name: file.name } }),
    }));
    // Un appareil plein ne doit pas empêcher d'envoyer.
    this.host.keepUnsent([...this.lost, ...items]).catch((error) => console.error(error));
  }

  /** Dit quand un message est devenu un vrai message. Rend de quoi arrêter. */
  listen(conversation: string, listener: Listener): () => void {
    const listeners = this.#listeners.get(conversation) ?? new Set();
    this.#listeners.set(conversation, listeners.add(listener));
    return () => void listeners.delete(listener);
  }

  async #deliver(item: Outgoing, before: Promise<void>): Promise<void> {
    const { conversation, post, cancel } = item;
    const { text, file, replyTo, at } = post;
    try {
      const uploading = file && (item.uploaded ?? this.#upload(item, file));
      // Son échec se lit plus bas, après ceux d'avant.
      if (uploading instanceof Promise) uploading.catch(() => {});
      await before;
      const uploaded = await uploading;
      cancel.signal.throwIfAborted();
      const draft: Draft = {
        text,
        ...(uploaded && { file: uploaded }),
        ...(replyTo !== undefined && { replyTo }),
        ...(at !== undefined && { at }),
      };
      const message = await this.host.send(conversation, draft);
      if (file && uploaded) this.host.files.keep(uploaded, file.blob);
      // Un message programmé quitte la discussion : il a sa place dans une liste à part.
      if (at === undefined) {
        for (const listener of this.#listeners.get(conversation) ?? []) {
          listener(item.shown.key, message);
        }
      }
      this.#remove(item);
    } catch (error) {
      if (cancel.signal.aborted) return;
      if (!(error instanceof CoreError)) console.error(error);
      item.failure = error instanceof CoreError ? error.code : 'unavailable';
    }
  }

  async #upload(item: Outgoing, file: Prepared): Promise<Attachment> {
    item.progress = 0;
    const { signal } = item.cancel;
    const onProgress = (done: number) => (item.progress = done);
    item.uploaded = await this.host.upload(item.conversation, file, { signal, onProgress });
    return item.uploaded;
  }

  #remove(item: Outgoing): void {
    this.items = this.items.filter((one) => one !== item);
    this.#note();
  }
}
