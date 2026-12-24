//! La liaison entre les deux appareils d'un appel : le son, l'image, et un petit canal
//! pour dire si le micro et la caméra sont allumés. Tout y est chiffré d'un bout à
//! l'autre, avec des clés dont l'empreinte voyage dans les signaux scellés.

/** Sans réponse du relais, on part avec les adresses déjà trouvées. */
const LONGEST_SEARCH_MILLISECONDS = 2_000;
/** Le temps que l'au revoir parte. */
const GOODBYE_MILLISECONDS = 300;
const LARGEST_MESSAGE = 1_024;
const VIDEO_BITS_PER_SECOND = 1_500_000;

/** `lost` : à relancer, ou perdue pour de bon. */
export type PeerState = 'connecting' | 'connected' | 'interrupted' | 'lost';
export type Told = { micro: boolean; camera: boolean } | 'bye';
type Listener = { state(state: PeerState): void; told(told: Told): void };

export class Peer {
  /** Le son et l'image de l'autre. */
  readonly remote = new MediaStream();
  readonly #link: RTCPeerConnection;
  readonly #channel: RTCDataChannel;
  /** Un même flux : l'autre garde ainsi le son et l'image ensemble. */
  readonly #together = new MediaStream();
  #micro: RTCRtpSender | undefined;
  #camera: RTCRtpSender | undefined;
  /** À donner à la liaison dès qu'elle a de quoi les porter. */
  #tracks: { micro: MediaStreamTrack | null; camera: MediaStreamTrack | null } = {
    micro: null,
    camera: null,
  };
  #telling: Told | undefined;
  #connected = false;
  #closed = false;

  constructor(
    servers: RTCIceServer[],
    private readonly on: Listener,
  ) {
    const link = (this.#link = new RTCPeerConnection({
      iceServers: servers,
      bundlePolicy: 'max-bundle',
    }));
    link.ontrack = ({ track }) => this.remote.addTrack(track);
    link.onconnectionstatechange = () => this.#changed();
    // Le même numéro des deux côtés : rien à annoncer.
    const channel = (this.#channel = link.createDataChannel('', { negotiated: true, id: 0 }));
    channel.onopen = () => this.#telling && this.#say(this.#telling);
    channel.onmessage = ({ data }) => {
      const told = understood(data);
      if (told && !this.#closed) on.told(told);
    };
    // Sa page s'est fermée sans rien dire.
    channel.onclose = () => {
      if (!this.#closed) on.told('bye');
    };
  }

  /** Prévoit une image dès le départ : allumer la caméra n'aura rien à renégocier. */
  async offer(): Promise<string> {
    const together = { streams: [this.#together] };
    this.#micro = this.#link.addTransceiver('audio', together).sender;
    this.#camera = this.#link.addTransceiver('video', together).sender;
    await this.#sendTracks();
    return this.#describe();
  }

  /** Répond à une offre, la première ou celle d'un `restart`. */
  async answer(sdp: string): Promise<string> {
    await this.#link.setRemoteDescription({ type: 'offer', sdp });
    if (!this.#micro) {
      const [audio, video, ...others] = this.#link.getTransceivers();
      const expected = audio?.receiver.track.kind === 'audio' && video?.receiver.track.kind === 'video';
      if (!expected || others.length) throw new Error("ce n'est pas l'offre d'un appel");
      audio.direction = video.direction = 'sendrecv';
      [this.#micro, this.#camera] = [audio.sender, video.sender];
      this.#micro.setStreams(this.#together);
      this.#camera.setStreams(this.#together);
      await this.#sendTracks();
    }
    return this.#describe();
  }

  /** La réponse à notre offre. */
  async accept(sdp: string): Promise<void> {
    await this.#link.setRemoteDescription({ type: 'answer', sdp });
  }

  /** Le réseau a changé : une nouvelle offre, sans rien perdre du reste. */
  async restart(): Promise<string> {
    this.#link.restartIce();
    return this.#describe();
  }

  /** `null` : plus aucun son ne part. */
  async setMicro(track: MediaStreamTrack | null): Promise<void> {
    this.#tracks.micro = track;
    await this.#micro?.replaceTrack(track);
  }

  async setCamera(track: MediaStreamTrack | null): Promise<void> {
    this.#tracks.camera = track;
    await this.#camera?.replaceTrack(track);
  }

  /** Dit où en sont notre micro et notre caméra, tout de suite ou dès que possible. */
  tell(told: Told): void {
    this.#telling = told;
    this.#say(told);
  }

  /** Dit au revoir, puis ferme. */
  close(): void {
    if (this.#closed) return;
    this.#say('bye');
    this.#closed = true;
    void this.#micro?.replaceTrack(null).catch(() => {});
    void this.#camera?.replaceTrack(null).catch(() => {});
    setTimeout(() => this.#link.close(), GOODBYE_MILLISECONDS);
  }

  #say(told: Told): void {
    if (!this.#closed && this.#channel.readyState === 'open') {
      this.#channel.send(JSON.stringify(told));
    }
  }

  async #sendTracks(): Promise<void> {
    await this.#micro!.replaceTrack(this.#tracks.micro);
    await this.#camera!.replaceTrack(this.#tracks.camera);
  }

  async #describe(): Promise<string> {
    await this.#link.setLocalDescription();
    await this.#searched();
    await this.#limit();
    return this.#link.localDescription!.sdp;
  }

  /** Une image plus lourde étoufferait le son sur un réseau faible. */
  async #limit(): Promise<void> {
    const parameters = this.#camera!.getParameters();
    for (const encoding of parameters.encodings) encoding.maxBitrate = VIDEO_BITS_PER_SECOND;
    // Un navigateur qui refuse garde sa propre limite.
    await this.#camera!.setParameters(parameters).catch(() => {});
  }

  /** Attend nos adresses : elles partent toutes avec l'offre ou la réponse. */
  #searched(): Promise<void> {
    const link = this.#link;
    return new Promise((resolve) => {
      const check = () => {
        if (link.iceGatheringState !== 'complete' && link.signalingState !== 'closed') return;
        done();
      };
      const done = () => {
        clearTimeout(enough);
        link.removeEventListener('icegatheringstatechange', check);
        resolve();
      };
      const enough = setTimeout(done, LONGEST_SEARCH_MILLISECONDS);
      link.addEventListener('icegatheringstatechange', check);
      check();
    });
  }

  #changed(): void {
    if (this.#closed) return;
    const state = this.#link.connectionState;
    if (state === 'connected') {
      this.#connected = true;
      this.on.state('connected');
    } else if (state === 'failed') {
      this.on.state('lost');
    } else if (state !== 'closed') {
      this.on.state(this.#connected ? 'interrupted' : 'connecting');
    }
  }
}

/** L'app de l'autre peut raconter n'importe quoi. */
function understood(data: unknown): Told | undefined {
  if (typeof data !== 'string' || data.length > LARGEST_MESSAGE) return undefined;
  try {
    const told = JSON.parse(data);
    if (told === 'bye') return told;
    const { micro, camera } = told;
    if (typeof micro === 'boolean' && typeof camera === 'boolean') return { micro, camera };
  } catch {
    // Pas du JSON, ou `null`.
  }
  return undefined;
}
