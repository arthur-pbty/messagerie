//! Le déroulement d'un appel, de la sonnerie à la ligne qu'il laisse.
//!
//! Tous les appareils des deux comptes entendent tous les signaux. L'appelant retient
//! le premier appareil qui répond, et le dit : les autres se taisent.

import type { CallEnd, CallSignal, Client, Heard } from '../core/types.ts';
import {
  openCamera,
  openMedia,
  openMicrophone,
  type Facing,
  type Media,
  type MicrophoneProblem,
} from './media.ts';
import { Peer, type PeerState, type Told } from './peer.ts';

const RING_SECONDS = 45;
const CONNECT_SECONDS = 20;
/** Le temps de retrouver le réseau. */
const COMEBACK_SECONDS = 30;
const RETRY_SECONDS = 5;
const KEEP_SECONDS = 5;
/** Le temps de lire comment l'appel s'est terminé. */
const OVER_SECONDS = 4;
/** Large : une horloge mal réglée ne doit pas empêcher d'appeler. */
const OLD_SECONDS = 24 * 3_600;

export type Stage = 'calling' | 'ringing' | 'connecting' | 'talking' | 'interrupted' | 'over';
export type Reason =
  | 'ended'
  | 'declined'
  | 'busy'
  | 'noAnswer'
  /** Les deux appareils ne se sont pas joints. */
  | 'failed'
  /** Coupé en route. */
  | 'lost'
  /** Un autre de nos appareils s'en occupe. */
  | 'elsewhere'
  | 'cancelled';

type Line = Pick<Client, 'signal' | 'relay' | 'logCall' | 'keepCall'>;
type Link = Pick<Peer, keyof Peer>;
type Connect = (...args: ConstructorParameters<typeof Peer>) => Link;
type Ring = Heard & { signal: { kind: 'ring' } };

/** En secondes depuis 1970. */
const hour = () => Math.floor(Date.now() / 1_000);

/** Un appel à la fois. */
export class Calls {
  current = $state.raw<Call | null>(null);
  /** Pour ne pas sonner après coup. */
  readonly #finished = new Set<string>();
  /** Les appels que cet appareil a passés, et quittés. */
  readonly #left = new Set<string>();

  constructor(
    readonly line: Line,
    readonly connect: Connect = (...args) => new Peer(...args),
  ) {}

  async start(conversation: string, video: boolean): Promise<void> {
    if (this.active) return;
    const call = new Call(this, { id: newId(), conversation, video });
    this.current = call;
    await call.ring();
  }

  heard(signals: Heard[]): void {
    for (const heard of signals) {
      const { call, conversation, fromMe, signal } = heard;
      const active = this.active;
      if (active?.id === call) active.heard(heard);
      else if (signal.kind === 'ring' && !fromMe) this.rung({ ...heard, signal });
      else if (signal.kind === 'end') this.#finished.add(call);
      else if (signal.kind === 'accept' && !fromMe && this.#left.has(call)) {
        // Sa réponse a croisé notre fin.
        void this.say(conversation, call, { kind: 'end' });
      }
    }
  }

  /** Sonne, ou est en cours. */
  get active(): Call | null {
    return this.current?.stage === 'over' ? null : this.current;
  }

  /** L'écran d'appel cache tout le reste. */
  get covers(): boolean {
    return this.current !== null && this.current.stage !== 'ringing' && !this.current.folded;
  }

  /** Le micro est à l'appel. */
  get busy(): boolean {
    return this.active !== null && this.active.stage !== 'ringing';
  }

  rung(ring: Ring): void {
    const { call, conversation, device, signal } = ring;
    if (this.#finished.has(call) || Math.abs(hour() - signal.at) > OLD_SECONDS) return;
    const active = this.active;
    if (active?.conversation === conversation) {
      // Les deux s'appellent au même instant : le même des deux appels reste, vu des
      // deux côtés.
      if (active.stage === 'calling') return active.crossed(ring);
      // Son app s'est fermée puis rouverte : l'ancien appel est fini pour elle.
      if (active.other === device) active.replaced();
    }
    if (this.active) {
      this.#finished.add(call);
      void this.say(conversation, call, { kind: 'busy' });
      return;
    }
    this.current = this.#incoming(ring);
    this.current.ringing();
  }

  #incoming({ call: id, conversation, device, signal: { video, sdp } }: Ring): Call {
    return new Call(this, { id, conversation, video, from: { device, sdp } });
  }

  isFinished = (call: string): boolean => this.#finished.has(call);

  /** Répond à `ring` à la place de l'appel que nous passions. */
  adopt(ring: Ring, media: Media): void {
    const call = (this.current = this.#incoming(ring));
    void call.answerWith(media);
  }

  /** Un signal perdu n'arrête rien : l'autre app a ses propres délais. */
  async say(conversation: string, call: string, signal: CallSignal): Promise<void> {
    await this.line.signal(conversation, call, signal).catch(() => {});
  }

  /** L'appel est fini. */
  over(call: Call): void {
    this.#finished.add(call.id);
    if (!call.incoming) this.#left.add(call.id);
    if (this.current !== call) return;
    // Il sonnait encore : il n'y a rien à expliquer.
    if (call.reason === 'elsewhere' || (call.incoming && !call.answered)) this.current = null;
    // Pourquoi il n'a pas commencé reste à lire.
    else if (call.since !== null || !call.problem || call.problem === 'camera') {
      setTimeout(() => this.dismiss(call), 1_000 * OVER_SECONDS);
    }
  }

  networkBack(): void {
    void this.active?.restart();
  }

  /** Le compte s'en va d'ici : l'appel aussi. */
  quit(): void {
    // Raccrocher peut laisser sonner l'appel que l'ami passait en même temps.
    for (let call = this.active; call; call = this.active) call.hangUp();
    this.current = null;
  }

  dismiss(call: Call): void {
    if (this.current === call && call.stage === 'over') this.current = null;
  }
}

type Start = {
  id: string;
  conversation: string;
  video: boolean;
  /** Absent si c'est nous qui appelons. */
  from?: { device: string; sdp: string };
};

export class Call {
  readonly id: string;
  readonly conversation: string;
  readonly incoming: boolean;
  /** Demandé en visio. */
  readonly video: boolean;
  stage = $state<Stage>('calling');
  reason = $state<Reason | null>(null);
  /** L'écran laisse la place à une ligne, pour écrire pendant l'appel. */
  folded = $state(false);
  /** Quand la conversation a commencé, en secondes depuis 1970. */
  since = $state<number | null>(null);
  micro = $state(true);
  camera = $state(false);
  facing = $state<Facing>('user');
  friend = $state.raw({ micro: true, camera: false });
  problem = $state<MicrophoneProblem | 'camera' | null>(null);
  /** Le son et l'image de l'ami. */
  remote = $state.raw<MediaStream | null>(null);
  /** Notre image. */
  preview = $state.raw<MediaStream | null>(null);
  /** Nous avons répondu. */
  answered = false;
  /** Notre réponse est partie chez l'ami. */
  #accepted = false;
  /** L'appareil au bout de l'appel. */
  other: string | undefined;

  readonly #calls: Calls;
  readonly #offer: string;
  #peer: Link | undefined;
  #micro: MediaStreamTrack | null = null;
  #camera: MediaStreamTrack | null = null;
  /** Une demande de caméra ou de micro est en cours. */
  #turning = false;
  /** L'ami a pu entendre sonner. */
  #rang = false;
  /** Son appel, arrivé pendant que nous préparions le nôtre. */
  #crossed: Ring | undefined;
  /** Nos autres appareils qui ont répondu aussi. */
  readonly #rivals = new Set<string>();
  #deadline: ReturnType<typeof setTimeout> | undefined;
  #beat: ReturnType<typeof setInterval> | undefined;
  #retry: ReturnType<typeof setTimeout> | undefined;
  /** La dernière offre de l'ami pour refaire la liaison. */
  #offered: string | null = null;
  #rebuilding = false;
  /** Quand la liaison est tombée. */
  #downSince: number | null = null;

  constructor(calls: Calls, { id, conversation, video, from }: Start) {
    this.#calls = calls;
    this.id = id;
    this.conversation = conversation;
    this.video = video;
    this.incoming = from !== undefined;
    this.other = from?.device;
    this.#offer = from?.sdp ?? '';
  }

  get #over(): boolean {
    return this.stage === 'over';
  }

  /** Appelle. Sans micro, rien ne sonne chez l'ami. */
  async ring(): Promise<void> {
    if (!(await this.#open(this.video))) return;
    try {
      const sdp = await (await this.#connect()).offer();
      if (this.#over) return;
      if (this.#crossed && !this.#calls.isFinished(this.#crossed.call)) {
        return this.#giveWay(this.#crossed);
      }
      this.#rang = true;
      this.#keep();
      const { conversation, id, video } = this;
      await this.#calls.line.signal(conversation, id, { kind: 'ring', video, sdp, at: hour() });
      if (this.stage === 'calling') this.#within(RING_SECONDS, 'noAnswer');
    } catch {
      this.#finish('failed');
    }
  }

  ringing(): void {
    this.stage = 'ringing';
    this.#within(RING_SECONDS, 'cancelled');
  }

  async answer(withCamera: boolean): Promise<void> {
    if (this.stage !== 'ringing') return;
    this.stage = 'connecting';
    if (await this.#open(withCamera)) await this.#accept();
  }

  /** La personne voulait déjà parler. */
  async answerWith({ micro, camera }: Media): Promise<void> {
    this.stage = 'connecting';
    this.#take({ micro, camera });
    await this.#accept();
  }

  async #accept(): Promise<void> {
    this.answered = true;
    try {
      const sdp = await (await this.#connect()).answer(this.#offer);
      if (this.#over) return;
      this.#accepted = true;
      await this.#calls.line.signal(this.conversation, this.id, { kind: 'accept', sdp });
      if (this.stage === 'connecting') this.#within(CONNECT_SECONDS, 'failed');
    } catch {
      this.#hangUp('failed');
    }
  }

  decline(): void {
    if (this.stage === 'ringing') this.#decline();
  }

  #decline(): void {
    if (this.#over) return;
    this.#say({ kind: 'decline' });
    this.#finish('ended');
  }

  hangUp(): void {
    // Même pendant que le navigateur demande le micro : l'ami attend.
    if (this.incoming && !this.answered) this.#decline();
    else this.#hangUp(this.stage === 'calling' ? 'cancelled' : 'ended');
  }

  /** Il nous rappelle : cet appel-ci est fini. */
  replaced(): void {
    this.#finish('ended');
  }

  /** Nous nous appelons l'un l'autre. */
  crossed(ring: Ring): void {
    if (!this.#rang) this.#crossed = ring;
    else if (ring.call < this.id) this.#giveWay(ring);
  }

  /** Abandonne notre appel pour répondre au sien. */
  #giveWay(ring: Ring): void {
    const media = { micro: this.#micro!, camera: this.#camera };
    [this.#micro, this.#camera] = [null, null];
    this.#crossed = undefined;
    // Ses autres appareils sonnent encore pour celui-ci.
    if (this.#rang) this.#say({ kind: 'end' });
    this.#rang = false;
    void this.#calls.line.keepCall(null).catch(() => {});
    this.#finish('elsewhere');
    this.#calls.adopt(ring, media);
  }

  heard({ fromMe, device, signal }: Heard): void {
    if (this.#over) return;
    if (fromMe) this.#heardFromMe(device, signal);
    else if (this.stage === 'calling') this.#heardWhileCalling(device, signal);
    else if (device === this.other) this.#heardFromFriend(signal);
  }

  #heardFromMe(device: string, { kind }: CallSignal): void {
    if (!this.incoming) return;
    if (kind === 'accept' && this.answered) this.#rivals.add(device);
    else if (kind === 'accept' || kind === 'decline' || kind === 'busy') {
      if (!this.answered) this.#finish('elsewhere');
    }
  }

  #heardWhileCalling(device: string, signal: CallSignal): void {
    if (!this.#rang) return;
    if (signal.kind === 'decline') this.#hangUp('declined');
    else if (signal.kind === 'busy') this.#hangUp('busy');
    else if (signal.kind === 'accept') {
      this.other = device;
      this.stage = 'connecting';
      this.#say({ kind: 'taken', device });
      this.#within(CONNECT_SECONDS, 'failed');
      this.#peer!.accept(signal.sdp).catch(() => this.#hangUp('failed'));
    }
  }

  #heardFromFriend(signal: CallSignal): void {
    if (signal.kind === 'end') {
      if (this.stage === 'interrupted') this.#finish('lost');
      else this.#finish(this.since === null ? 'cancelled' : 'ended');
    } else if (signal.kind === 'taken' && this.incoming) {
      // Sans avoir répondu : c'est un autre appareil, ou cette app avant d'être rouverte.
      if (!this.answered || this.#rivals.has(signal.device)) this.#finish('elsewhere');
    } else if (this.since === null) return;
    else if (signal.kind === 'restart' && this.incoming) void this.#rebuild(signal.sdp);
    else if (signal.kind === 'restarted' && !this.incoming) {
      // Une réponse en retard ne sert plus à rien : un autre essai suit.
      void this.#peer!.accept(signal.sdp).catch(() => {});
    }
  }

  /** Refait la liaison. L'appelant seul le propose : deux offres se croiseraient. */
  async restart(): Promise<void> {
    if (this.incoming || this.stage !== 'interrupted') return;
    clearTimeout(this.#retry);
    this.#retry = setTimeout(() => this.restart(), 1_000 * RETRY_SECONDS);
    try {
      const sdp = await this.#peer!.restart();
      if (this.stage === 'interrupted') this.#say({ kind: 'restart', sdp });
    } catch {
      // L'essai suivant y arrivera peut-être.
    }
  }

  /** Répond à l'offre la plus récente : les autres ont été abandonnées. */
  async #rebuild(sdp: string): Promise<void> {
    this.#offered = sdp;
    if (this.#rebuilding) return;
    this.#rebuilding = true;
    while (this.#offered !== null && !this.#over) {
      const offered = this.#offered;
      this.#offered = null;
      const answer = await this.#peer!.answer(offered).catch(() => null);
      if (answer !== null && !this.#over) this.#say({ kind: 'restarted', sdp: answer });
    }
    this.#rebuilding = false;
  }

  async toggleMicro(): Promise<void> {
    if (this.#over) return;
    if (!this.micro && this.#micro?.readyState !== 'live') {
      // Débranché en route. Couper, en revanche, n'attend jamais.
      if (this.#turning) return;
      const reopened = await this.#turn(async () => {
        this.#takeMicro(await openMicrophone());
        this.problem = null;
      });
      if (!reopened) return;
    }
    this.micro = !this.micro;
    if (this.#micro) this.#micro.enabled = this.micro;
    await this.#peer?.setMicro(this.micro ? this.#micro : null);
    this.#tell();
  }

  async toggleCamera(): Promise<void> {
    if (this.#over || this.#turning) return;
    if (this.camera) this.#takeCamera(null);
    else await this.#turn(async () => this.#takeCamera(await this.#findCamera(this.facing)));
    await this.#peer?.setCamera(this.#camera);
    this.#tell();
  }

  /** De la caméra avant à la caméra arrière. */
  async switchCamera(): Promise<void> {
    if (!this.camera || this.#turning) return;
    const facing = this.facing === 'user' ? 'environment' : 'user';
    // Un téléphone n'ouvre pas les deux à la fois.
    this.#camera?.stop();
    await this.#turn(async () => {
      const other = await openCamera(facing);
      if (other) this.facing = facing;
      this.#takeCamera(other ?? (await this.#findCamera(this.facing)));
    });
    await this.#peer?.setCamera(this.#camera);
    this.#tell();
  }

  async #findCamera(facing: Facing): Promise<MediaStreamTrack | null> {
    const camera = await openCamera(facing);
    this.problem = camera ? null : 'camera';
    return camera;
  }

  /** Une demande à la fois. Rend `false` si elle a échoué. */
  async #turn(work: () => Promise<void>): Promise<boolean> {
    this.#turning = true;
    try {
      await work();
      return !this.#over;
    } catch (problem) {
      this.problem = problem as MicrophoneProblem;
      return false;
    } finally {
      this.#turning = false;
      // Raccroché pendant que le navigateur demandait l'autorisation.
      if (this.#over) this.#release();
    }
  }

  /** Rend `false` si l'appel ne peut pas continuer. */
  async #open(withCamera: boolean): Promise<boolean> {
    this.problem = null;
    const ready = await this.#turn(async () => {
      const media = await openMedia(withCamera);
      this.#take(media);
      if (withCamera && !media.camera) this.problem = 'camera';
    });
    if (ready || this.#over) return ready;
    // Il sonne toujours : la personne peut autoriser le micro et répondre.
    if (this.incoming) this.stage = 'ringing';
    else this.#finish('failed');
    return false;
  }

  #take({ micro, camera }: Media): void {
    this.#takeMicro(micro);
    this.#takeCamera(camera);
  }

  #takeMicro(track: MediaStreamTrack): void {
    this.#micro = track;
    track.onended = () => {
      if (this.#micro !== track || !this.micro) return;
      this.problem = 'busy';
      void this.toggleMicro();
    };
  }

  #takeCamera(track: MediaStreamTrack | null): void {
    this.#camera?.stop();
    this.#camera = track;
    this.camera = track !== null;
    this.preview = track && new MediaStream([track]);
    if (!track) return;
    track.onended = () => {
      if (this.#camera !== track) return;
      this.problem = 'camera';
      void this.toggleCamera();
    };
  }

  #release(): void {
    this.#micro?.stop();
    this.#micro = null;
    this.#takeCamera(null);
  }

  async #connect(): Promise<Link> {
    // Sans relais, la plupart des appels passent quand même.
    const servers = await this.#calls.line.relay().catch(() => []);
    const peer = this.#calls.connect(servers, {
      state: (state) => this.#changed(state),
      told: (told) => this.#told(told),
    });
    if (this.#over) {
      peer.close();
      return peer;
    }
    this.#peer = peer;
    this.remote = peer.remote;
    await peer.setMicro(this.micro ? this.#micro : null);
    await peer.setCamera(this.#camera);
    this.#tell();
    return peer;
  }

  #changed(state: PeerState): void {
    if (this.#over) return;
    if (state === 'connected') {
      clearTimeout(this.#deadline);
      clearTimeout(this.#retry);
      this.#downSince = null;
      this.since ??= now();
      this.stage = 'talking';
      if (this.incoming) return;
      this.#keep();
      this.#beat ??= setInterval(() => this.#keep(), 1_000 * KEEP_SECONDS);
    } else if (this.since === null) {
      if (state === 'lost') this.#hangUp('failed');
    } else if (state !== 'connecting' && this.stage === 'talking') {
      this.stage = 'interrupted';
      this.#downSince = now();
      this.#within(COMEBACK_SECONDS, 'lost');
      void this.restart();
    }
  }

  #told(told: Told): void {
    if (told !== 'bye') this.friend = told;
    else if (this.since !== null) this.#finish('ended');
  }

  #tell(): void {
    if (!this.#over) this.#peer?.tell({ micro: this.micro, camera: this.camera });
  }

  #say(signal: CallSignal): void {
    void this.#calls.say(this.conversation, this.id, signal);
  }

  #within(seconds: number, reason: Reason): void {
    clearTimeout(this.#deadline);
    this.#deadline = setTimeout(() => this.#hangUp(reason), 1_000 * seconds);
  }

  /** Termine, et le dit à l'ami s'il est au courant de cet appel. */
  #hangUp(reason: Reason): void {
    if (this.#over) return;
    // Avant notre réponse, ça sonne encore chez lui et sur nos autres appareils.
    if (this.incoming && this.answered && !this.#accepted) this.#say({ kind: 'decline' });
    else if (this.incoming ? this.answered : this.#rang) this.#say({ kind: 'end' });
    this.#finish(reason);
  }

  #finish(reason: Reason): void {
    if (this.#over) return;
    this.stage = 'over';
    this.reason = reason;
    clearTimeout(this.#deadline);
    clearInterval(this.#beat);
    clearTimeout(this.#retry);
    this.#release();
    this.#peer?.close();
    if (!this.incoming && this.#rang) void this.#log(reason);
    this.#calls.over(this);
    // Le sien attendait que le nôtre sonne : c'est à lui de sonner.
    if (this.#crossed) this.#calls.rung(this.#crossed);
  }

  /** La ligne de l'appel. Seul l'appelant l'écrit : il n'y en a qu'une. */
  async #log(reason: Reason): Promise<void> {
    const { video, since, conversation, id } = this;
    const seconds = since === null ? 0 : Math.max(0, Math.round((this.#downSince ?? now()) - since));
    const outcome: CallEnd['outcome'] =
      since !== null ? 'answered' : reason === 'declined' ? 'declined' : 'missed';
    const { line } = this.#calls;
    try {
      await line.logCall(conversation, id, { video, outcome, seconds });
      await line.keepCall(null);
    } catch {
      // Elle sera écrite à la prochaine ouverture.
    }
  }

  /** Au cas où la page se fermerait. */
  #keep(): void {
    const { conversation, id: call, video, since: answeredAt } = this;
    const kept = { conversation, call, video, answeredAt, lastSeen: this.#downSince ?? now() };
    void this.#calls.line.keepCall(kept).catch(() => {});
  }
}

const now = () => Date.now() / 1_000;

/** De la même forme que le numéro d'un message : la ligne de l'appel le portera. */
function newId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  const text = btoa(String.fromCharCode(...bytes));
  return text.replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
}
