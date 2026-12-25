//! Les messages d'une discussion ouverte.

import type { Change, Draft, Message, News } from '../core/types.ts';
import { changed } from './changes.ts';
import type { Outgoing } from './outbox.svelte.ts';
import { codeOf, type Session } from './session.svelte.ts';

export type Shown = Message & {
  /** Reste la même quand le message part, pour garder le même élément à l'écran. */
  key: string;
  /** Fermer la page maintenant le perdrait. */
  unsaved?: true;
  /** Son fichier est en train de partir. */
  outgoing?: Outgoing;
};

/** Une relecture reprend tout ce qui était à l'écran, et jusqu'à autant de nouveaux. */
const PAGE = 50;

export class Thread {
  #settled = $state.raw<Shown[]>([]);
  /** Dans l'ordre, ceux qui attendent en dernier. */
  readonly messages: Shown[] = $derived.by(() => {
    const outgoing = this.session.outbox.items.filter(({ conversation }) => conversation === this.id);
    return [...this.#settled, ...outgoing.map(({ shown }) => shown)];
  });
  /** Il en reste de plus anciens. */
  more = $state(false);
  /** Le code de l'erreur, si la discussion n'a pas pu être lue. */
  failure = $state('');
  /** De vieux messages arrivent : rien à annoncer. */
  loading = $state(true);
  /** Le message auquel la personne est en train de répondre. */
  replyingTo = $state<string | null>(null);

  /** Ce que le noyau en sait. */
  readonly #known = new Map<string, Shown>();
  readonly #keys = new Map<string, string>();
  /** Écrits à l'instant, pas encore enregistrés par le noyau. */
  #sending: Shown[] = [];
  /** Décidés à l'instant, pas encore enregistrés par le noyau. */
  #acting: Change[] = [];
  #written = 0;

  readonly #shown = $derived(new Map(this.messages.map((message) => [message.id, message])));
  /** Cités, mais pas à l'écran. `null` : introuvable. */
  #quoted = $state.raw<ReadonlyMap<string, Message | null>>(new Map());
  readonly #wanted = new Set<string>();

  /** La lecture en cours, ou la dernière. */
  #reading = Promise.resolve();
  /** Ce qui est arrivé pendant cette lecture. */
  #meanwhile: Pick<News, 'messages' | 'changes'>[] = [];

  constructor(
    private readonly session: Session,
    private readonly id: string,
  ) {}

  /** Relit tout ce qui était à l'écran. */
  load(): Promise<void> {
    return this.#read(async () => {
      const { length } = this.messages;
      const oldest = this.messages[0]?.seq ?? Infinity;
      let page = await this.session.messages(this.id);
      const read = page.messages;
      while (page.more && read.length < length + PAGE && read[0]!.seq! > oldest) {
        page = await this.session.messages(this.id, read[0]!.seq!);
        read.unshift(...page.messages);
      }
      this.#known.clear();
      this.#quoted = new Map();
      return { messages: read, more: page.more };
    });
  }

  older(): Promise<void> {
    const first = this.messages[0]?.seq;
    if (this.loading || !first) return this.#reading;
    return this.#read(() => this.session.messages(this.id, first));
  }

  /** Lit les pages d'avant jusqu'à ce message. `false` s'il n'y est pas. */
  async reach(id: string): Promise<boolean> {
    await this.#reading;
    while (!this.#known.has(id)) {
      const first = this.messages[0]?.seq;
      if (!this.more) return false;
      await this.older();
      if (this.messages[0]?.seq === first) return false;
    }
    return true;
  }

  /** Une lecture à la fois : la seconde part de ce que la première a trouvé. */
  #read(ask: () => ReturnType<Session['messages']>): Promise<void> {
    return (this.#reading = this.#reading.then(async () => {
      this.loading = true;
      this.failure = '';
      this.#meanwhile = [];
      try {
        const { messages, more } = await ask();
        for (const message of messages) this.#keep(message);
        for (const news of this.#meanwhile) this.#learn(news);
        this.more = more;
        this.#show();
      } catch (error) {
        this.failure = codeOf(error);
      } finally {
        this.loading = false;
      }
    }));
  }

  heard(news: News): void {
    if (this.loading) this.#meanwhile.push(news);
    this.#learn(news);
    this.#show();
    if (news.reload.includes(this.id)) void this.load();
  }

  /** Un fichier est parti : son message prend la place de l'envoi. */
  sent(key: string, message: Message): void {
    this.#keys.set(message.id, key);
    const news = { messages: [{ conversation: this.id, message }], changes: [] };
    if (this.loading) this.#meanwhile.push(news);
    this.#learn(news);
    this.#show();
  }

  #learn({ messages, changes }: Pick<News, 'messages' | 'changes'>): void {
    for (const { conversation, message } of messages) {
      if (conversation === this.id) this.#keep(message);
    }
    for (const { conversation, change } of changes) {
      if (conversation === this.id) this.#apply(change);
    }
  }

  #keep(message: Message): void {
    this.#known.set(message.id, { ...message, key: this.#keys.get(message.id) ?? message.id });
  }

  #apply(change: Change): void {
    const known = this.#known.get(change.message);
    if (known) this.#known.set(known.id, changed(known, change));
    if (known?.file && change.kind === 'deleted') this.session.files.forget(known.file.id);
    const quoted = this.#quoted.get(change.message);
    if (quoted) this.#quoted = new Map(this.#quoted).set(quoted.id, changed(quoted, change));
  }

  /** Montre le message tout de suite, même si le noyau est occupé. */
  async send(draft: Draft): Promise<void> {
    const key = `written-${this.#written++}`;
    this.#sending.push({
      id: key,
      key,
      seq: null,
      fromMe: true,
      at: null,
      kind: 'text',
      text: draft.text.trim(),
      file: null,
      call: null,
      timer: null,
      lasts: null,
      edited: false,
      replyTo: draft.replyTo ?? null,
      reactions: [],
      state: 'pending',
      unsaved: true,
    });
    this.#show();
    try {
      const message = await this.session.send(this.id, draft);
      this.#keys.set(message.id, key);
      this.#keep(message);
    } finally {
      this.#sending = this.#sending.filter((one) => one.key !== key);
      this.#show();
    }
  }

  react({ id }: Message, emoji: string | null): Promise<void> {
    const change: Change = { message: id, fromMe: true, kind: 'reaction', emoji };
    return this.#act(change, () => this.session.react(this.id, id, emoji));
  }

  edit({ id, replyTo }: Message, text: string): Promise<void> {
    const change: Change = { message: id, fromMe: true, kind: 'edited', text: text.trim() };
    return this.#act(change, () => this.session.edit(this.id, id, text, replyTo));
  }

  deleteForAll({ id }: Message): Promise<void> {
    const change: Change = { message: id, fromMe: true, kind: 'deleted' };
    return this.#act(change, () => this.session.deleteForAll(this.id, id));
  }

  /** Montre le changement tout de suite, et le défait s'il n'a pas pu être enregistré. */
  async #act(change: Change, save: () => Promise<void>): Promise<void> {
    this.#acting.push(change);
    this.#show();
    try {
      await save();
      this.#apply(change);
    } finally {
      this.#acting = this.#acting.filter((one) => one !== change);
      this.#show();
    }
  }

  async deleteForMe(message: Message): Promise<void> {
    await this.session.deleteForMe(this.id, message.id);
    this.#forget(message);
  }

  async discard(message: Message): Promise<void> {
    await this.session.discard(this.id, message.id);
    this.#forget(message);
  }

  #forget({ id, file }: Message): void {
    if (file) this.session.files.forget(file.id);
    this.#known.delete(id);
    this.#show();
  }

  /** `null` pour ne plus répondre. */
  replyTo(id: string | null): void {
    this.replyingTo = id;
    void this.#findQuoted();
  }

  /** `null` : introuvable. `undefined` : pas encore trouvé. */
  quoted(id: string): Message | null | undefined {
    return this.#shown.get(id) ?? this.#quoted.get(id);
  }

  async #findQuoted(): Promise<void> {
    const isMissing = (id: string | null): id is string =>
      id !== null && !this.#known.has(id) && !this.#quoted.has(id) && !this.#wanted.has(id);
    const cited = [this.replyingTo, ...this.messages.map(({ replyTo }) => replyTo)];
    const wanted = [...new Set(cited.filter(isMissing))];
    if (!wanted.length) return;
    for (const id of wanted) this.#wanted.add(id);
    try {
      const found = await this.session.find(this.id, wanted);
      const quoted = new Map(this.#quoted);
      for (const id of wanted) quoted.set(id, found.find((message) => message.id === id) ?? null);
      this.#quoted = quoted;
    } catch {
      // Un nouvel essai viendra avec la prochaine nouveauté.
    } finally {
      for (const id of wanted) this.#wanted.delete(id);
    }
  }

  #show(): void {
    const place = ({ seq }: Message) => seq ?? Number.MAX_SAFE_INTEGER;
    const known = [...this.#known.values()].sort((a, b) => place(a) - place(b));
    const shown = known.map((message) => this.#acting.reduce(changed<Shown>, message));
    this.#settled = [...shown, ...this.#sending];
    void this.#findQuoted();
  }
}
