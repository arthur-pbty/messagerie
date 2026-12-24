//! Les messages d'une discussion ouverte.

import type { Message, News } from '../core/types.ts';
import { codeOf, type Session } from './session.svelte.ts';

export type Shown = Message & {
  /** Reste la même quand le message part, pour garder le même élément à l'écran. */
  key: string;
  /** Fermer la page maintenant le perdrait. */
  unsaved?: true;
};

export class Thread {
  /** Dans l'ordre, ceux qui attendent en dernier. */
  messages = $state.raw<Shown[]>([]);
  /** Il en reste de plus anciens. */
  more = $state(false);
  /** Le code de l'erreur, si la discussion n'a pas pu être lue. */
  failure = $state('');
  /** De vieux messages arrivent : rien à annoncer. */
  loading = $state(true);

  #known = new Map<string, Shown>();
  /** Écrits à l'instant, pas encore enregistrés par le noyau. */
  #sending: Shown[] = [];
  #written = 0;

  constructor(
    private readonly session: Session,
    private readonly id: string,
  ) {}

  async load(): Promise<void> {
    await this.#read(async () => {
      const page = await this.session.messages(this.id);
      this.#known.clear();
      return page;
    });
  }

  async older(): Promise<void> {
    const first = this.messages[0]?.seq;
    if (this.loading || !first) return;
    await this.#read(() => this.session.messages(this.id, first));
  }

  async #read(ask: () => ReturnType<Session['messages']>): Promise<void> {
    this.loading = true;
    this.failure = '';
    try {
      const { messages, more } = await ask();
      this.#receive(messages);
      this.more = more;
    } catch (error) {
      this.failure = codeOf(error);
    } finally {
      this.loading = false;
    }
  }

  heard({ messages, reload }: News): void {
    const mine = messages.filter(({ conversation }) => conversation === this.id);
    if (mine.length) this.#receive(mine.map(({ message }) => message));
    if (reload.includes(this.id)) void this.load();
  }

  /** Montre le message tout de suite, même si le noyau est occupé. */
  async send(text: string): Promise<void> {
    const key = `written-${this.#written++}`;
    const written = { seq: null, fromMe: true, at: null, kind: 'text', state: 'pending' } as const;
    this.#sending.push({ ...written, id: key, key, text: text.trim(), unsaved: true });
    this.#show();
    try {
      const message = await this.session.send(this.id, text);
      this.#known.set(message.id, { ...message, key });
    } finally {
      this.#sending = this.#sending.filter((one) => one.key !== key);
      this.#show();
    }
  }

  async discard(message: Message): Promise<void> {
    await this.session.discard(this.id, message.id);
    this.#known.delete(message.id);
    this.#show();
  }

  #receive(messages: Message[]): void {
    for (const message of messages) {
      const key = this.#known.get(message.id)?.key ?? message.id;
      this.#known.set(message.id, { ...message, key });
    }
    this.#show();
  }

  #show(): void {
    const place = ({ seq }: Message) => seq ?? Number.MAX_SAFE_INTEGER;
    const known = [...this.#known.values()].sort((a, b) => place(a) - place(b));
    this.messages = [...known, ...this.#sending];
  }
}
