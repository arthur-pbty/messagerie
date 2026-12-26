//! Le son et l'image des appels de l'app Windows, qui n'a pas de quoi les porter elle-même.
//! L'app donne des ordres, la page y répond : elle ne décide de rien. Elle ne connaît ni
//! le compte, ni l'ami, ni le serveur.

import {
  openCamera,
  openMedia,
  openMicrophone,
  openThisCamera,
  type MicrophoneProblem,
} from '../lib/media.ts';
import { Peer, type PeerState, type Told } from '../lib/peer.ts';

/** Ce que l'app demande, un ordre à la fois. */
export type Order =
  /** `front` : une autre valeur que la dernière fois veut dire « l'autre caméra ». */
  | { do: 'open'; ask: number; micro: boolean; camera: boolean; front: boolean }
  | { do: 'closeCamera' }
  /** Rien ne reste ouvert. */
  | { do: 'release' }
  | { do: 'offer'; call: string; relays: RTCIceServer[] }
  | { do: 'answer'; call: string; sdp: string; relays: RTCIceServer[] }
  | { do: 'accept'; call: string; sdp: string }
  | { do: 'restart'; call: string }
  | { do: 'send'; call: string; micro: boolean; camera: boolean }
  | { do: 'close'; call: string }
  /** Comment dire chaque image à voix haute. `null` : elle ne se voit pas. */
  | { do: 'show'; friend: string | null; self: string | null }
  | Dress;

/** Ce qui se voit autour des images : un motif de cette taille, ou seulement une couleur. */
type Dress = {
  do: 'dress';
  around: string;
  lines: string | null;
  tile: string;
  width: number;
  height: number;
  /** Annule l'agrandissement des lettres de Windows, qui grossirait aussi les images. */
  zoom: number;
  /** La place d'une plus grande image de soi. */
  wide: boolean;
};

export type Answer =
  | { did: 'opened'; ask: number; micro: 'refused' | 'busy' | null; camera: boolean; cameras: number }
  /** Sans `sdp`, la liaison n'a pas pu se faire. */
  | { did: 'described'; call: string; sdp: string | null }
  | { did: 'link'; call: string; state: Exclude<PeerState, 'connecting'> }
  | { did: 'told'; call: string; told: Told }
  | { did: 'microLost' }
  | { did: 'cameraLost' };

type Sending = { call: string; micro: boolean; camera: boolean };

const SVG = 'http://www.w3.org/2000/svg';

export class CallPage {
  readonly #around = document.createElementNS(SVG, 'svg');
  readonly #friend = film('friend');
  readonly #self = film('self');
  /** À part : un film ne joue pas son son tant qu'il n'a pas d'image. */
  readonly #sound = new Audio();
  readonly #lines = new Map<string, Peer>();
  /** La dernière demande d'ouverture. Une réponse à une autre arrive trop tard. */
  #ask: number | undefined;
  #micro: MediaStreamTrack | null = null;
  #camera: MediaStreamTrack | null = null;
  /** Celle qui a servi en dernier. */
  #chosen: string | undefined;
  #front = true;
  /** Ce qui doit partir. */
  #sending: Sending | undefined;
  /** Le micro se rouvre après une coupure. */
  #reopening = false;

  constructor(
    private readonly body: HTMLElement,
    private readonly say: (answer: Answer) => void,
  ) {
    this.#sound.autoplay = true;
    // Un motif commence au milieu, comme sur le rabat de la fenêtre.
    this.#around.innerHTML = `
      <pattern id="around" x="50%" patternUnits="userSpaceOnUse"><path /></pattern>
      <rect width="100%" height="100%" fill="url(#around)" />`;
    this.#around.setAttribute('aria-hidden', 'true');
    body.append(this.#sound, this.#around, this.#friend, this.#self);
  }

  obey(order: unknown): void {
    const wanted = order as Order | null;
    switch (wanted?.do) {
      case 'open':
        return void this.#open(wanted);
      case 'closeCamera':
        return this.#film(null);
      case 'release':
        return this.#release();
      case 'offer':
        return void this.#describe(wanted.call, () => this.#line(wanted).offer());
      case 'answer':
        return void this.#describe(wanted.call, () => this.#line(wanted).answer(wanted.sdp));
      case 'restart':
        return void this.#describe(wanted.call, () => this.#lines.get(wanted.call)?.restart());
      case 'accept':
        return void this.#describe(wanted.call, () => this.#lines.get(wanted.call)?.accept(wanted.sdp));
      case 'send':
        return this.#send(wanted);
      case 'close':
        return this.#close(wanted.call);
      case 'show':
        show(this.#friend, wanted.friend);
        return show(this.#self, wanted.self);
      case 'dress':
        this.#dress(wanted);
    }
  }

  #dress({ around, lines, tile, width, height, zoom, wide }: Dress): void {
    this.body.style.backgroundColor = around;
    this.body.style.zoom = `${zoom}`;
    this.#self.classList.toggle('wide', wide);
    this.#around.style.display = lines ? '' : 'none';
    const pattern = this.#around.querySelector('pattern')!;
    pattern.setAttribute('width', `${width}`);
    pattern.setAttribute('height', `${height}`);
    const path = pattern.querySelector('path')!;
    path.setAttribute('d', tile);
    path.style.stroke = lines ?? '';
  }

  async #open({ ask, micro, camera, front }: Order & { do: 'open' }): Promise<void> {
    this.#ask = ask;
    let problem: MicrophoneProblem | null = null;
    let got: { micro: MediaStreamTrack | null; camera: MediaStreamTrack | null } = { micro: null, camera: null };
    if (micro) got = await openMedia(camera).catch((why) => ((problem = why), got));
    else if (camera) got.camera = await this.#pick(front);
    const cameras = got.camera ? (await films()).length : 0;
    if (this.#ask !== ask) {
      // Raccroché entre-temps.
      got.micro?.stop();
      got.camera?.stop();
      return;
    }
    if (got.micro) this.#hear(got.micro);
    if (got.camera) {
      this.#film(got.camera);
      this.#front = front;
    }
    this.say({
      did: 'opened',
      ask,
      // Absent ou pris : dans les deux cas, il est à brancher ou à libérer.
      micro: problem && (problem === 'refused' ? 'refused' : 'busy'),
      camera: got.camera !== null,
      cameras,
    });
  }

  /** La dernière qui a servi, ou la suivante. */
  async #pick(front: boolean): Promise<MediaStreamTrack | null> {
    // Avant la première fois, le système les liste sans dire lesquelles.
    const known = (await films()).map(({ deviceId }) => deviceId).filter(Boolean);
    const last = known.indexOf(this.#chosen ?? '');
    if (front === this.#front) return last < 0 ? openCamera('user') : openThisCamera(known[last]!);
    const next = known[(last + 1) % known.length];
    return next && next !== this.#chosen ? openThisCamera(next) : null;
  }

  #hear(track: MediaStreamTrack | null): void {
    this.#micro?.stop();
    this.#micro = track;
    track?.addEventListener('ended', () => {
      if (this.#micro !== track) return;
      this.#hear(null);
      this.say({ did: 'microLost' });
    });
    this.#load();
  }

  #film(track: MediaStreamTrack | null): void {
    this.#camera?.stop();
    this.#camera = track;
    this.#self.srcObject = track && new MediaStream([track]);
    if (track) {
      const { deviceId, facingMode } = track.getSettings();
      this.#chosen = deviceId;
      this.#self.classList.toggle('mirrored', facingMode !== 'environment');
    }
    track?.addEventListener('ended', () => {
      if (this.#camera !== track) return;
      this.#film(null);
      this.say({ did: 'cameraLost' });
    });
    this.#load();
  }

  #release(): void {
    this.#ask = this.#sending = this.#chosen = undefined;
    this.#front = true;
    this.#hear(null);
    this.#film(null);
  }

  /** Rejette si la liaison ne peut pas se créer. */
  #line({ call, relays }: { call: string; relays: RTCIceServer[] }): Peer {
    const known = this.#lines.get(call);
    if (known) return known;
    const line = new Peer(relays, {
      state: (state) => {
        if (state === 'connecting') return;
        // Pas avant : une lecture commencée sans rien à lire ne démarre plus.
        if (state === 'connected') this.#play(line.remote);
        this.say({ did: 'link', call, state });
      },
      told: (told) => this.say({ did: 'told', call, told }),
    });
    this.#lines.set(call, line);
    return line;
  }

  #play(remote: MediaStream): void {
    // Après une coupure, c'est toujours le même.
    if (this.#sound.srcObject !== remote) this.#friend.srcObject = this.#sound.srcObject = remote;
  }

  /** Fait `work`, puis en donne le résultat à l'app, s'il y en a un. */
  async #describe(call: string, work: () => Promise<string | void> | undefined): Promise<void> {
    let sdp: string | void | null;
    try {
      sdp = await work();
    } catch {
      sdp = null;
    }
    // L'appel est peut-être déjà fini. Un échec se dit toujours : la liaison n'a peut-être pas pu être créée.
    if (sdp === null || (sdp !== undefined && this.#lines.has(call))) this.say({ did: 'described', call, sdp });
  }

  /** Un micro coupé est rendu à Windows, qui cesse de le montrer allumé. */
  #send({ call, micro, camera }: Sending): void {
    this.#sending = { call, micro, camera };
    if (!micro) this.#hear(null);
    else if (!this.#micro) void this.#hearAgain();
    this.#load();
  }

  async #hearAgain(): Promise<void> {
    if (this.#reopening) return;
    this.#reopening = true;
    const track = await openMicrophone().catch(() => null);
    this.#reopening = false;
    // Coupé de nouveau, raccroché, ou déjà rouvert.
    if (!this.#sending?.micro || this.#micro) return track?.stop();
    if (track) this.#hear(track);
    else this.say({ did: 'microLost' });
  }

  /** Donne à la liaison ce qui doit partir, et le dit à l'ami. */
  #load(): void {
    const line = this.#sending && this.#lines.get(this.#sending.call);
    if (!line) return;
    const micro = this.#sending!.micro ? this.#micro : null;
    const camera = this.#sending!.camera ? this.#camera : null;
    // Une liaison qui se ferme les refuse.
    void line.setMicro(micro).catch(() => {});
    void line.setCamera(camera).catch(() => {});
    line.tell({ micro: micro !== null, camera: camera !== null });
  }

  #close(call: string): void {
    const line = this.#lines.get(call);
    if (!line) return;
    this.#lines.delete(call);
    if (this.#sound.srcObject === line.remote) this.#friend.srcObject = this.#sound.srcObject = null;
    line.close();
  }
}

function film(whose: 'friend' | 'self'): HTMLVideoElement {
  const video = document.createElement('video');
  video.className = whose;
  video.autoplay = true;
  video.muted = true;
  video.playsInline = true;
  show(video, null);
  return video;
}

function show(video: HTMLVideoElement, name: string | null): void {
  video.style.visibility = name === null ? 'hidden' : 'visible';
  video.ariaLabel = name;
}

const films = async () =>
  (await navigator.mediaDevices.enumerateDevices()).filter(({ kind }) => kind === 'videoinput');
