//! L'état de l'app, commun à tous les écrans.

import { openClient } from '../core/client.ts';
import {
  CoreError,
  type Account,
  type Client,
  type Conversation,
  type Draft,
  type Attachment,
  type CallEnd,
  type CallSignal,
  type Invited,
  type KeptCall,
  type News,
  type Opened,
  type Prepared,
  type Settings,
  type Unsent as Interrupted,
  type Watched,
} from '../core/types.ts';
import { Calls } from './call.svelte.ts';
import { Chosen } from './chosen.svelte.ts';
import { Files } from './files.svelte.ts';
import { text, messageFor } from './messages.ts';
import { Notify } from './notify.svelte.ts';
import { Typing } from './typing.svelte.ts';
import { Outbox } from './outbox.svelte.ts';

export type Route = '' | '#connexion' | '#ami' | '#compte' | `#discussion/${string}`;

/** Le début de l'adresse d'un lien, avant son secret. */
const LINK = '#ami/';

/** Un lien reçu. */
export type Invitation =
  | { state: 'opening' }
  | { state: 'open'; from: Invited; error?: string }
  | { state: 'failed'; secret: string; error: string };

/** Commencé dans une discussion, et pas encore envoyé. */
export type Unsent = { text: string; replyTo: string | null; chosen: Chosen[] };

export class Session {
  stage = $state<'opening' | 'ready' | 'elsewhere' | 'unavailable'>('opening');
  account = $state.raw<Account | null>(null);
  conversations = $state.raw<Conversation[]>([]);
  /** `false` : le serveur ne répond plus. L'app réessaie toute seule. */
  online = $state(true);
  /** En secondes depuis 1970, à jour chaque fois que quelque chose change. */
  now = $state(Date.now() / 1_000);
  readonly unread = $derived(this.conversations.reduce((sum, { unread }) => sum + unread, 0));
  /** Dans toutes les discussions. */
  readonly scheduledCount = $derived(
    this.conversations.reduce((sum, { scheduled }) => sum + scheduled, 0),
  );
  /** Par discussion. */
  readonly drafts = new Map<string, Unsent>();
  invitation = $state.raw<Invitation | null>(null);
  accepting = $state(false);
  route = $state('');
  /** À dire une fois, en haut du nouvel écran. */
  notice = $state('');
  /** Le compte est en train d'être créé ou ouvert. */
  busy = $state(false);

  /** Le secret d'un lien reçu, pas encore ouvert. */
  #secret: string | undefined;
  /** La personne quitte ce compte elle-même. */
  #leaving = false;
  readonly #listeners = new Set<(news: News) => void>();
  #client: Client | undefined;
  #waiting: Opened | undefined;

  constructor() {
    this.#readAddress();
  }

  async open(): Promise<void> {
    await this.#start(async () => {
      this.#waiting = await openClient();
      if (this.#waiting.status === 'ready') return this.#waiting.client;
      // Un lien vient d'être ouvert ici : c'est ici que la personne regarde.
      return this.#secret === undefined ? undefined : await this.#waiting.takeOver();
    });
  }

  /** Reprend la main sur l'autre onglet. */
  async useHere(): Promise<void> {
    await this.#start(async () => {
      const opened = this.#waiting ?? (await openClient());
      return opened.status === 'ready' ? opened.client : await opened.takeOver();
    });
  }

  async #start(open: () => Promise<Client | undefined>): Promise<void> {
    this.stage = 'opening';
    try {
      const client = await open();
      if (!client) {
        this.stage = 'elsewhere';
        return;
      }
      client.onStopped(() => {
        this.calls.quit();
        this.#waiting = undefined;
        this.stage = 'elsewhere';
      });
      this.account = await client.account();
      client.onNews((news) => this.#heard(news));
      const kept = await client.pendingInvitation();
      this.invitation = kept && { state: 'open', from: kept };
      this.#client = client;
      if (this.account) this.outbox.lost = await client.unsent();
      if (this.#secret !== undefined) void this.openLink(this.#secret);
      else if (kept) void this.#reopen(kept);
      this.stage = 'ready';
      if (this.account) this.#openNotify();
    } catch (error) {
      if (codeOf(error) !== 'stopped') this.stage = 'unavailable';
    }
  }

  /** Le noyau parle dès l'ouverture, puis chaque fois que quelque chose change. */
  #heard(news: News): void {
    this.conversations = news.conversations;
    this.online = news.online;
    this.now = Date.now() / 1_000;
    for (const listener of this.#listeners) listener(news);
    this.typing.heard(news);
    this.calls.heard(news.signals.filter(({ signal }) => signal.kind !== 'typing'));
    // Retiré depuis un autre appareil : personne ne parle à qui n'est plus un ami.
    const other = this.calls.current?.conversation;
    const friends = (one: Conversation) => one.id === other && one.status === 'friends';
    if (other !== undefined && !news.conversations.some(friends)) this.calls.quit();
    // Sans compte, c'est l'écran en cours qui décide quand entrer.
    if (!this.account) return;
    if (news.account) this.account = news.account;
    else if (!this.#leaving) this.#revoked();
  }

  /** Cet appareil a été déconnecté depuis un autre. */
  #revoked(): void {
    this.#forget('#connexion');
    this.notice = messageFor('session_revoked', 'other');
  }

  /** Sans réseau, ce sera à la prochaine ouverture. */
  #openNotify(): void {
    void this.notify.open().catch(codeOf);
  }

  #forget(route: Route): void {
    this.calls.quit();
    void this.notify.forget().catch(codeOf);
    this.account = null;
    for (const { chosen } of this.drafts.values()) for (const one of chosen) one.forget();
    this.drafts.clear();
    this.outbox.clear();
    this.files.clear();
    this.#go(route);
  }

  async register(name: string, password: string): Promise<Account> {
    return this.#ask((client) => client.register(name, password));
  }

  async login(id: string, password: string): Promise<void> {
    this.enter(await this.#ask((client) => client.login(id, password)));
  }

  /** Un QR code à montrer, qui expire à `until`, en millisecondes depuis 1970. */
  async arrive(): Promise<{ until: number; squares: boolean[][] }> {
    const { squares, expiresIn } = await this.#ask((client) => client.arrive());
    return { squares, until: Date.now() + 1_000 * expiresIn };
  }

  /** `false` tant qu'aucun téléphone n'a fait entrer cet appareil. */
  async collect(): Promise<boolean> {
    const account = await this.#ask((client) => client.collect());
    if (account) this.enter(account);
    return account !== null;
  }

  async recover(id: string, code: string, newPassword: string): Promise<void> {
    const back = this.account ? '#compte' : '';
    this.enter(await this.#ask((client) => client.recover(id, code, newPassword)), back);
    this.notice = text.recover.done;
  }

  async confirmCode(): Promise<void> {
    this.account = await this.#ask((client) => client.confirmCode());
  }

  devices = () => this.#ask((client) => client.devices());
  disconnect = (id: string) => this.#ask((client) => client.disconnect(id));

  /** Le nouveau code est à noter, comme à l'inscription. */
  async renewCode(password: string): Promise<void> {
    this.account = await this.#ask((client) => client.renewRecoveryCode(password));
    this.#go('#compte');
  }

  logout = () => this.#leave((client) => client.logout());

  async deleteAccount(password: string): Promise<void> {
    await this.#leave((client) => client.deleteAccount(password));
    this.notice = text.deleteAccount.done;
  }

  async #leave(request: (client: Client) => Promise<void>): Promise<void> {
    this.calls.quit();
    this.#leaving = true;
    try {
      await this.#ask(request);
    } finally {
      this.#leaving = false;
    }
    this.#forget('');
  }

  enter(account: Account, route: Route = ''): void {
    const joining = !this.account;
    this.account = account;
    if (joining) this.#openNotify();
    if (joining && this.invitation?.state === 'open') {
      this.#go('#ami');
      void this.accept(joining);
    } else {
      this.#go(route);
    }
  }

  /** Un lien à envoyer, qui expire à `until`, en millisecondes depuis 1970. */
  async invite(): Promise<{ url: string; until: number; squares: boolean[][] }> {
    const { secret, expiresIn } = await this.#ask((client) => client.invite());
    const until = Date.now() + 1_000 * expiresIn;
    const url = `${location.origin}/${LINK}${secret}`;
    return { url, until, squares: await this.#ask((client) => client.qr(url)) };
  }

  /** Ouvre un lien reçu. */
  async openLink(secret: string): Promise<void> {
    this.#secret = undefined;
    this.invitation = { state: 'opening' };
    try {
      const found = await this.#ask((client) => client.openInvitation(secret));
      if ('conversation' in found) {
        this.#closeInvitation(`#discussion/${found.conversation}`);
        this.notice = messageFor('already_friends', 'other');
      } else {
        this.invitation = { state: 'open', from: found };
      }
    } catch (error) {
      this.invitation = { state: 'failed', secret, error: codeOf(error) };
    }
  }

  /** Au lancement, un lien gardé qui ne marche plus est oublié sans rien dire. */
  async #reopen({ secret }: Invited): Promise<void> {
    const kept = this.invitation;
    const found = await this.#ask((client) => client.openInvitation(secret)).catch(codeOf);
    // La personne a déjà répondu.
    if (this.invitation !== kept) return;
    if (typeof found === 'string') {
      if (isGone(found)) await this.refuse();
    } else if ('conversation' in found) {
      this.#closeInvitation(`#discussion/${found.conversation}`);
    } else if (this.route === '') {
      this.#go('#ami');
    }
  }

  /** `joining` : la personne vient d'ouvrir son compte pour cela. */
  async accept(joining = false): Promise<void> {
    if (this.invitation?.state !== 'open' || this.accepting) return;
    const { from } = this.invitation;
    this.accepting = true;
    try {
      const id = await this.#ask((client) => client.acceptInvitation());
      this.#closeInvitation(`#discussion/${id}`);
    } catch (error) {
      const code = codeOf(error);
      if (joining && code === 'expired_invitation') {
        this.#closeInvitation('');
        this.notice = text.invited.tooLate(from.name);
      } else if (isGone(code)) {
        this.invitation = { state: 'failed', secret: from.secret, error: code };
      } else {
        this.invitation = { state: 'open', from, error: code };
      }
    } finally {
      this.accepting = false;
    }
  }

  /** Le lien reste valable : il peut être rouvert plus tard. */
  async refuse(): Promise<void> {
    this.#closeInvitation('');
    await this.#ask((client) => client.forgetInvitation());
  }

  #closeInvitation(route: Route): void {
    this.invitation = null;
    // Ailleurs, la personne fait déjà autre chose.
    if (this.route === '#ami') this.#go(route);
  }

  /** Rend de quoi arrêter. */
  listen(listener: (news: News) => void): () => void {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  }

  messages = (id: string, before?: number) => this.#ask((client) => client.messages(id, before));
  send = (id: string, draft: Draft) => this.#ask((client) => client.send(id, draft));
  react = (id: string, message: string, emoji: string | null) =>
    this.#ask((client) => client.react(id, message, emoji));
  edit = (id: string, message: string, text: string, replyTo: string | null) =>
    this.#ask((client) => client.edit(id, message, text, replyTo));
  deleteForAll = (id: string, message: string) =>
    this.#ask((client) => client.deleteForAll(id, message));
  deleteForMe = (id: string, message: string) =>
    this.#ask((client) => client.deleteForMe(id, message));
  find = (id: string, messages: string[]) => this.#ask((client) => client.find(id, messages));
  scheduled = (id: string) => this.#ask((client) => client.scheduled(id));
  scheduledHere = (id: string) => this.#ask((client) => client.scheduledHere(id));
  reschedule = (id: string, message: string, draft: Draft) =>
    this.#ask((client) => client.reschedule(id, message, draft));
  unschedule = (id: string, message: string) =>
    this.#ask((client) => client.unschedule(id, message));
  discard = (id: string, message: string) => this.#ask((client) => client.discard(id, message));

  prepare = (file: File, asIs: boolean) => this.#ask((client) => client.prepare(file, asIs));
  keepUnsent = (unsent: Interrupted[]) => this.#ask((client) => client.keepUnsent(unsent));
  upload = (id: string, file: Prepared, watched: Watched) =>
    this.#ask((client) => client.upload(id, file, watched));
  download = (file: Attachment, watched: Watched) =>
    this.#ask((client) => client.download(file, watched));
  storageUse = () => this.#ask((client) => client.storageUse());
  readonly files = new Files(this.download);
  readonly outbox = new Outbox(this);

  signal = (id: string, call: string, signal: CallSignal) =>
    this.#ask((client) => client.signal(id, call, signal));
  setTimer = (id: string, lasts: number | null) =>
    this.#ask((client) => client.setTimer(id, lasts));
  settings = () => this.#ask((client) => client.settings());
  changeSettings = (change: Partial<Settings>) =>
    this.#ask((client) => client.changeSettings(change));
  readonly typing = new Typing((id) => this.#ask((client) => client.typing(id)));
  relay = () => this.#ask((client) => client.relay());
  logCall = (id: string, call: string, ended: CallEnd) =>
    this.#ask((client) => client.logCall(id, call, ended));
  keepCall = (kept: KeptCall | null) => this.#ask((client) => client.keepCall(kept));
  readonly calls = new Calls(this);
  readonly notify = new Notify((request) => this.#ask(request));

  /** Un vocal laissé en changeant d'écran attend avec ce qui n'est pas envoyé. */
  keepVoice(id: string, voice: Prepared): void {
    if (!this.account) return;
    const { text, replyTo, chosen } = this.drafts.get(id) ?? { text: '', replyTo: null, chosen: [] };
    const kept = new Chosen(new File([voice.blob], voice.name), async () => voice);
    this.drafts.set(id, { text, replyTo, chosen: [...chosen, kept] });
  }

  /** Un échec se rattrape à la nouveauté suivante. */
  markRead = (id: string) => this.#ask((client) => client.markRead(id)).catch(codeOf);

  setNickname = (id: string, nickname: string | null) =>
    this.#ask((client) => client.setNickname(id, nickname));

  async removeFriend(id: string): Promise<void> {
    if (this.calls.current?.conversation === id) this.calls.quit();
    await this.#ask((client) => client.removeFriend(id));
    this.#go('');
  }

  openConversation = (id: string) => this.#go(`#discussion/${id}`);

  /** La personne a suivi un lien, ou utilisé le bouton Précédent. */
  navigated(): void {
    this.#readAddress();
    this.notice = '';
    if (this.#secret === undefined) return;
    if (this.stage === 'ready') void this.openLink(this.#secret);
    else if (this.stage === 'elsewhere') void this.useHere();
  }

  #readAddress(): void {
    if (location.hash.startsWith(LINK)) {
      this.#secret = location.hash.slice(LINK.length);
      // Un secret ne doit pas rester dans l'historique du navigateur.
      history.replaceState(null, '', '#ami');
    }
    this.route = location.hash;
  }

  /** Remplace l'écran, sans qu'on puisse y revenir avec le bouton Précédent. */
  #go(route: Route): void {
    history.replaceState(null, '', route || location.pathname);
    this.route = route;
    this.notice = '';
  }

  #ask<T>(request: (client: Client) => Promise<T>): Promise<T> {
    return request(this.#client!);
  }
}

/** Pour ces erreurs, rouvrir le même lien ne servirait à rien. */
export const isGone = (code: string): boolean =>
  code === 'expired_invitation' || code === 'own_invitation';

/** Le code d'une erreur du noyau. Toute autre erreur est un bug de l'interface. */
export function codeOf(error: unknown): string {
  if (error instanceof CoreError) return error.code;
  console.error(error);
  return 'unavailable';
}
