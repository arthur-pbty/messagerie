//! Le déroulement des appels, avec de faux réseaux et une fausse horloge. Les pistes,
//! elles, sont vraies : on voit si le micro reste ouvert.

import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import type { CallEnd, CallSignal, Heard, KeptCall } from '../../src/core/types.ts';
import { Calls, type Call } from '../../src/lib/call.svelte.ts';
import type { Peer, PeerState, Told } from '../../src/lib/peer.ts';

let sound: AudioContext;
let canvas: HTMLCanvasElement;
/** Toutes les pistes ouvertes pendant l'essai. */
let tracks: MediaStreamTrack[];
/** Ce que répond le navigateur à qui demande le micro ou la caméra. */
let permission: { audio: string | null; video: string | null; wait: Promise<void> };

beforeEach(() => {
  vi.useFakeTimers();
  sound = new AudioContext();
  canvas = document.createElement('canvas');
  tracks = [];
  permission = { audio: null, video: null, wait: Promise.resolve() };
  vi.spyOn(navigator.mediaDevices, 'getUserMedia').mockImplementation(async (asked) => {
    await permission.wait;
    const refused = (asked!.audio && permission.audio) || (asked!.video && permission.video);
    if (refused) throw new DOMException('', refused);
    const given = [
      ...(asked!.audio ? sound.createMediaStreamDestination().stream.getTracks() : []),
      ...(asked!.video ? canvas.captureStream(1).getTracks() : []),
    ];
    tracks.push(...given);
    return new MediaStream(given);
  });
});

afterEach(async () => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  for (const track of tracks) track.stop();
  await sound.close();
});

const open = () => tracks.filter(({ readyState }) => readyState === 'live').length;
const seconds = (count: number) => vi.advanceTimersByTimeAsync(1_000 * count);
const now = () => Date.now() / 1_000;
const settle = () => vi.advanceTimersByTimeAsync(50);

/** Une liaison qui s'établit dès que l'appelant a la réponse. */
class FakePeer {
  static all: FakePeer[] = [];
  static works = true;
  readonly remote = new MediaStream();
  readonly name = `sdp-${FakePeer.all.push(this)}`;
  camera: MediaStreamTrack | null = null;
  micro: MediaStreamTrack | null = null;
  friend: FakePeer | undefined;
  telling: Told | undefined;
  connected = false;
  closed = false;

  constructor(
    _: RTCIceServer[],
    readonly on: { state(state: PeerState): void; told(told: Told): void },
  ) {}

  offer = async () => this.name;
  async answer(sdp: string) {
    this.friend = FakePeer.all.find(({ name }) => name === sdp);
    if (!this.friend) throw new Error('offre illisible');
    return this.name;
  }
  async accept(sdp: string) {
    this.friend = FakePeer.all.find(({ name }) => name === sdp);
    if (!this.friend) throw new Error('réponse illisible');
    if (!FakePeer.works) return;
    this.friend.friend = this;
    for (const peer of [this, this.friend]) {
      peer.connected = true;
      peer.on.state('connected');
    }
    for (const peer of [this, this.friend]) if (peer.telling) peer.tell(peer.telling);
  }
  restart = async () => this.name;
  setMicro = async (track: MediaStreamTrack | null) => void (this.micro = track);
  setCamera = async (track: MediaStreamTrack | null) => void (this.camera = track);
  tell(told: Told) {
    this.telling = told;
    if (this.connected && !this.friend!.closed) this.friend!.on.told(told);
  }
  close() {
    if (this.closed) return;
    this.tell('bye');
    this.closed = true;
  }
}

/** Un appareil, avec sa ligne. */
class Phone {
  readonly lines: (CallEnd & { call: string })[] = [];
  kept: KeptCall | null = null;
  readonly said: CallSignal['kind'][] = [];
  online = true;
  readonly calls = new Calls(
    {
      signal: async (conversation, call, signal) => {
        if (!this.online) throw new Error('network');
        this.said.push(signal.kind);
        this.world.deliver(this, { conversation, call, signal });
      },
      relay: async () => [],
      logCall: async (_, call, ended) => {
        if (!this.lines.some((line) => line.call === call)) this.lines.push({ call, ...ended });
      },
      keepCall: async (kept) => void (this.kept = kept),
    },
    (...args) => new FakePeer(...args) as unknown as Peer,
  );

  constructor(
    readonly world: World,
    readonly account: string,
    readonly device: string,
  ) {}

  get call(): Call | null {
    return this.calls.current;
  }
  get stage() {
    return this.call?.stage ?? null;
  }
  get ended(): Omit<CallEnd, 'video'>[] {
    return this.lines.map(({ outcome, seconds }) => ({ outcome, seconds }));
  }
}

type Said = Pick<Heard, 'conversation' | 'call' | 'signal'>;

/** Le serveur : tous les appareils des deux comptes entendent tout, sauf le leur. */
class World {
  readonly phones: Phone[] = [];
  /** Les signaux qui attendent encore d'être livrés. */
  held: (() => void)[] | null = null;
  last: { from: Phone; said: Said } | undefined;

  constructor() {
    FakePeer.all = [];
    FakePeer.works = true;
  }

  phone(account: string, device = account): Phone {
    const phone = new Phone(this, account, device);
    this.phones.push(phone);
    return phone;
  }

  deliver(from: Phone, said: Said) {
    this.last = { from, said };
    for (const phone of this.phones) {
      const concerned = phone.account === from.account || said.conversation.includes(phone.account);
      if (phone === from || !concerned || !said.conversation.includes(from.account)) continue;
      const fromMe = phone.account === from.account;
      const hear = () => phone.calls.heard([{ ...said, fromMe, device: from.device }]);
      if (this.held) this.held.push(hear);
      else setTimeout(hear, 1);
    }
  }

  release() {
    const held = this.held ?? [];
    this.held = null;
    for (const hear of held) hear();
  }
}

const ID = 'lea+zoe';

async function talking(): Promise<{ world: World; lea: Phone; zoe: Phone }> {
  const world = new World();
  const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
  await lea.calls.start(ID, false);
  await settle();
  void zoe.call!.answer(false);
  await settle();
  expect([lea.stage, zoe.stage]).toEqual(['talking', 'talking']);
  return { world, lea, zoe };
}

test('call, answer, talk, hang up', async () => {
  for (const who of ['lea', 'zoe'] as const) {
    const world = new World();
    const phones = { lea: world.phone('lea'), zoe: world.phone('zoe') };
    const { lea, zoe } = phones;
    const calling = lea.calls.start(ID, false);
    expect(lea.stage).toBe('calling');
    await calling;
    await settle();
    expect(zoe.call).toMatchObject({ stage: 'ringing', incoming: true, video: false });
    // Rien ne part de chez Zoé tant qu'elle n'a pas répondu.
    expect([open(), FakePeer.all.length, zoe.said]).toEqual([1, 1, []]);
    await seconds(10);
    void zoe.call!.answer(false);
    await settle();
    expect([lea.stage, zoe.stage, open()]).toEqual(['talking', 'talking', 2]);
    expect(lea.kept).toMatchObject({ conversation: ID, call: lea.call!.id });
    await seconds(65);
    expect(lea.kept!.lastSeen - lea.kept!.answeredAt!).toBeGreaterThan(55);

    const [first, second] = who === 'lea' ? [lea, zoe] : [zoe, lea];
    first.call!.hangUp();
    await settle();
    for (const { call } of [first, second]) {
      expect(call).toMatchObject({ stage: 'over', reason: 'ended' });
    }
    expect(open()).toBe(0);
    expect(lea.ended).toEqual([{ outcome: 'answered', seconds: 65 }]);
    expect([zoe.ended, lea.kept]).toEqual([[], null]);
    await seconds(5);
    expect([lea.call, zoe.call]).toEqual([null, null]);
  }
});

test('decline, no answer, cancel', async () => {
  const endings = {
    declined: (zoe: Phone) => zoe.call!.decline(),
    noAnswer: () => seconds(45),
    cancelled: (_: Phone, lea: Phone) => lea.call!.hangUp(),
  };
  for (const [reason, end] of Object.entries(endings)) {
    const world = new World();
    const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
    await lea.calls.start(ID, true);
    await settle();
    expect(open()).toBe(2);
    await end(zoe, lea);
    await settle();
    expect(lea.call).toMatchObject({ stage: 'over', reason });
    expect([zoe.call, open(), lea.kept]).toEqual([null, 0, null]);
    const outcome = reason === 'declined' ? 'declined' : 'missed';
    expect(lea.lines).toEqual([
      { call: lea.call!.id, video: true, outcome, seconds: 0 },
    ]);
  }
});

test('the first device to answer wins', async () => {
  const world = new World();
  const lea = world.phone('lea');
  const phone = world.phone('zoe', 'a');
  const tablet = world.phone('zoe', 'b');
  const laptop = world.phone('zoe', 'c');
  await lea.calls.start(ID, false);
  await settle();
  // Les deux répondent avant d'avoir entendu l'autre.
  world.held = [];
  void phone.call!.answer(false);
  void tablet.call!.answer(false);
  await settle();
  expect([phone.stage, tablet.stage]).toEqual(['connecting', 'connecting']);
  world.release();
  await settle();
  expect([lea.stage, phone.stage]).toEqual(['talking', 'talking']);
  expect([tablet.call, laptop.call, open()]).toEqual([null, null, 2]);
  // Qui se tait n'a rien raccroché.
  expect(tablet.said).toEqual(['accept']);
  await seconds(30);
  expect([lea.stage, phone.stage]).toEqual(['talking', 'talking']);

  // Un refus vaut pour tous les appareils de la personne.
  lea.call!.hangUp();
  await seconds(5);
  await lea.calls.start(ID, false);
  await settle();
  laptop.call!.decline();
  await settle();
  expect([phone.call, tablet.call, laptop.call]).toEqual([null, null, null]);
});

test('answering while the caller hangs up ends on both sides', async () => {
  const world = new World();
  const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
  await lea.calls.start(ID, false);
  await settle();
  world.held = [];
  lea.call!.hangUp();
  void zoe.call!.answer(false);
  await settle();
  world.release();
  await settle();
  expect(lea.call).toMatchObject({ stage: 'over', reason: 'cancelled' });
  expect(zoe.call).toMatchObject({ stage: 'over', reason: 'cancelled' });
  expect(open()).toBe(0);
  expect(lea.ended).toEqual([{ outcome: 'missed', seconds: 0 }]);

  // La fin s'est perdue : la réponse apprend quand même que c'est fini.
  await seconds(5);
  await lea.calls.start(ID, false);
  await settle();
  lea.online = false;
  lea.call!.hangUp();
  await settle();
  lea.online = true;
  void zoe.call!.answer(false);
  await settle();
  expect([zoe.stage, open()]).toEqual(['over', 0]);
});

test('two friends calling each other get one call', async () => {
  // Au même instant : les deux ont sonné. Plusieurs fois, car le plus petit numéro gagne.
  for (let round = 0; round < 6; round++) {
    const world = new World();
    const [lea, zoe, tablet] = [world.phone('lea'), world.phone('zoe'), world.phone('zoe', 'b')];
    world.held = [];
    await Promise.all([lea.calls.start(ID, true), zoe.calls.start(ID, false)]);
    world.release();
    await settle();
    expect([lea.stage, zoe.stage, tablet.call]).toEqual(['talking', 'talking', null]);
    expect(lea.call!.id).toBe(zoe.call!.id);
    expect([lea.call!.camera, zoe.call!.camera, open()]).toEqual([true, false, 3]);
    zoe.call!.hangUp();
    await settle();
    expect([...lea.lines, ...zoe.lines]).toHaveLength(1);
    expect([lea.said, zoe.said].flat()).not.toContain('busy');
    expect(open()).toBe(0);
  }

  // L'une sonne pendant que l'autre cherche encore son micro.
  const world = new World();
  const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
  let allow = () => {};
  permission.wait = new Promise((resolve) => (allow = resolve));
  const calling = zoe.calls.start(ID, false);
  permission.wait = Promise.resolve();
  await lea.calls.start(ID, false);
  await settle();
  expect(zoe.stage).toBe('calling');
  allow();
  await calling;
  await settle();
  expect([lea.stage, zoe.stage, open()]).toEqual(['talking', 'talking', 2]);
  expect(zoe.said).toEqual(['accept']);
});

test('a third person hears that the line is busy', async () => {
  const { world, lea, zoe } = await talking();
  const max = world.phone('max');
  await max.calls.start('max+zoe', false);
  await settle();
  expect(max.call).toMatchObject({ stage: 'over', reason: 'busy' });
  expect(max.ended).toEqual([{ outcome: 'missed', seconds: 0 }]);
  expect([lea.stage, zoe.stage]).toEqual(['talking', 'talking']);
  // Et on ne peut pas en commencer un autre.
  await zoe.calls.start('max+zoe', false);
  expect(zoe.call!.conversation).toBe(ID);
});

test('a friend whose app closed can call again', async () => {
  const { world, lea, zoe } = await talking();
  // La page de Léa s'est fermée d'un coup, puis rouverte.
  world.phones.splice(world.phones.indexOf(lea), 1);
  const again = world.phone('lea');
  await again.calls.start(ID, false);
  await settle();
  expect(zoe.stage).toBe('ringing');
  void zoe.call!.answer(false);
  await settle();
  expect([again.stage, zoe.stage]).toEqual(['talking', 'talking']);
});

test('an old ring stays silent', async () => {
  const world = new World();
  const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
  const heard: Heard[] = [];
  const listening = vi.spyOn(zoe.calls, 'heard').mockImplementation((signals) => void heard.push(...signals));
  await lea.calls.start(ID, false);
  await settle();
  lea.call!.hangUp();
  await settle();
  expect(heard.map(({ signal }) => signal.kind)).toEqual(['ring', 'end']);
  const [ring, end] = [heard[0]!, heard[1]!];
  listening.mockRestore();
  for (const late of [[ring, end], [end, ring], [ring]]) {
    zoe.calls.heard(late);
    expect(zoe.call).toBeNull();
  }
  expect(zoe.said).toEqual([]);
});

test('signals in the wrong order or twice do nothing', async () => {
  const { lea, zoe } = await talking();
  const { id: call } = lea.call!;
  const from = (device: string, signal: CallSignal, fromMe = false): Heard => ({
    conversation: ID,
    call,
    device,
    fromMe,
    signal,
  });
  const strange: CallSignal[] = [
    { kind: 'ring', video: false, sdp: 'x', at: now() },
    { kind: 'accept', sdp: 'x' },
    { kind: 'decline' },
    { kind: 'busy' },
    { kind: 'taken', device: 'autre' },
  ];
  for (const signal of strange) {
    lea.calls.heard([from('zoe', signal)]);
    zoe.calls.heard([from('lea', signal)]);
    lea.calls.heard([from('zoe', signal, true)]);
    zoe.calls.heard([from('lea', signal, true)]);
  }
  // Un autre appareil de l'ami ne peut pas raccrocher pour lui.
  lea.calls.heard([from('autre', { kind: 'end' })]);
  zoe.calls.heard([from('autre', { kind: 'end' })]);
  for (const kind of ['accept', 'decline', 'busy', 'end'] as const) {
    lea.calls.heard([{ ...from('zoe', { kind, sdp: 'x' } as CallSignal), call: 'inconnu' }]);
  }
  await settle();
  expect([lea.stage, zoe.stage]).toEqual(['talking', 'talking']);
  expect(lea.said).toEqual(['ring', 'taken']);

  // Une réponse illisible ne laisse pas l'appel en suspens.
  const world = new World();
  const max = world.phone('max');
  await max.calls.start('max+zoe', false);
  max.calls.heard([{ ...from('zoe', { kind: 'accept', sdp: 'x' }), call: max.call!.id }]);
  await settle();
  expect(max.call).toMatchObject({ stage: 'over', reason: 'failed' });
});

test('no microphone, no ring', async () => {
  const world = new World();
  const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
  const problems = { NotAllowedError: 'refused', NotFoundError: 'missing', AbortError: 'busy' };
  for (const [refusal, problem] of Object.entries(problems)) {
    permission.audio = refusal;
    await lea.calls.start(ID, true);
    await settle();
    expect(lea.call).toMatchObject({ stage: 'over', reason: 'failed', problem });
    expect([lea.said, lea.lines, zoe.call]).toEqual([[], [], null]);
    // C'est à lire : ça ne disparaît pas tout seul.
    await seconds(10);
    lea.calls.dismiss(lea.call!);
    expect(lea.call).toBeNull();
  }

  // Chez l'appelé, ça sonne encore : il peut autoriser le micro, ou refuser.
  permission.audio = null;
  await lea.calls.start(ID, false);
  await settle();
  permission.audio = 'NotAllowedError';
  await zoe.call!.answer(false);
  expect(zoe.call).toMatchObject({ stage: 'ringing', problem: 'refused' });
  permission.audio = null;
  await zoe.call!.answer(false);
  await settle();
  expect(zoe.call).toMatchObject({ stage: 'talking', problem: null });
});

test('no camera, the call goes on', async () => {
  const world = new World();
  const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
  permission.video = 'NotAllowedError';
  await lea.calls.start(ID, true);
  await settle();
  expect(lea.call).toMatchObject({ stage: 'calling', camera: false, problem: 'camera' });
  expect(zoe.call!.video).toBe(true);
  void zoe.call!.answer(true);
  await settle();
  expect(zoe.call).toMatchObject({ stage: 'talking', camera: false, problem: 'camera' });
  permission.video = null;
  await zoe.call!.toggleCamera();
  expect(zoe.call).toMatchObject({ camera: true, problem: null });
  expect(zoe.call!.preview!.getTracks()).toHaveLength(1);
  expect(lea.call!.friend).toEqual({ micro: true, camera: true });
  await zoe.call!.switchCamera();
  expect([zoe.call!.facing, zoe.call!.camera, open()]).toEqual(['environment', true, 3]);
  await zoe.call!.toggleCamera();
  await zoe.call!.toggleMicro();
  expect(lea.call!.friend).toEqual({ micro: false, camera: false });
  expect([FakePeer.all[1]!.micro, FakePeer.all[1]!.camera, open()]).toEqual([null, null, 2]);
  await zoe.call!.toggleMicro();
  expect(FakePeer.all[1]!.micro?.enabled).toBe(true);
});

test('a call that cannot connect gives up', async () => {
  const world = new World();
  FakePeer.works = false;
  const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
  await lea.calls.start(ID, false);
  await settle();
  void zoe.call!.answer(false);
  await settle();
  expect([lea.stage, zoe.stage]).toEqual(['connecting', 'connecting']);
  await seconds(20);
  expect([lea.call!.reason, zoe.stage, open()]).toEqual(['failed', 'over', 0]);
  expect(lea.ended).toEqual([{ outcome: 'missed', seconds: 0 }]);

  // Le serveur ne répond plus.
  await seconds(5);
  lea.online = false;
  await lea.calls.start(ID, false);
  expect([lea.call!.reason, open()]).toEqual(['failed', 0]);
});

test('every ending frees the microphone and the camera', async () => {
  // Raccroché pendant que le navigateur demande encore l'autorisation.
  const world = new World();
  const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
  let allow = () => {};
  permission.wait = new Promise((resolve) => (allow = resolve));
  const calling = lea.calls.start(ID, true);
  lea.call!.hangUp();
  allow();
  await calling;
  await settle();
  expect([open(), zoe.call, lea.said, lea.lines]).toEqual([0, null, [], []]);

  // La caméra s'allume au moment où l'ami raccroche.
  await seconds(5);
  await lea.calls.start(ID, false);
  await settle();
  void zoe.call!.answer(false);
  await settle();
  permission.wait = new Promise((resolve) => (allow = resolve));
  const turning = lea.call!.toggleCamera();
  zoe.call!.hangUp();
  await settle();
  allow();
  await turning;
  expect([lea.stage, open()]).toEqual(['over', 0]);
});

/** La liaison entre les deux appareils tombe. */
function cut() {
  for (const peer of FakePeer.all) {
    peer.connected = false;
    peer.on.state('interrupted');
  }
}

test('a lost link comes back', async () => {
  const { lea, zoe } = await talking();
  await seconds(5);
  cut();
  expect([lea.stage, zoe.stage]).toEqual(['interrupted', 'interrupted']);
  await settle();
  expect([lea.stage, zoe.stage]).toEqual(['talking', 'talking']);
  // Un seul des deux relance : deux offres se croiseraient.
  expect([lea.said, zoe.said]).toEqual([
    ['ring', 'taken', 'restart'],
    ['accept', 'restarted'],
  ]);
  await seconds(40);
  expect([lea.stage, zoe.stage]).toEqual(['talking', 'talking']);
  lea.call!.hangUp();
  await settle();
  expect(lea.ended).toEqual([{ outcome: 'answered', seconds: 45 }]);
});

test('the caller keeps trying until the network is back', async () => {
  const { lea, zoe } = await talking();
  lea.online = false;
  cut();
  await seconds(12);
  expect([lea.stage, zoe.stage]).toEqual(['interrupted', 'interrupted']);
  lea.online = true;
  await seconds(6);
  expect([lea.stage, zoe.stage]).toEqual(['talking', 'talking']);

  // Le navigateur dit que le réseau est revenu : inutile d'attendre.
  lea.online = false;
  cut();
  await seconds(6);
  lea.online = true;
  lea.calls.networkBack();
  await settle();
  expect([lea.stage, zoe.stage]).toEqual(['talking', 'talking']);
});

test('a network lost for good ends the call on both sides', async () => {
  const { lea, zoe } = await talking();
  await seconds(10);
  lea.online = zoe.online = false;
  cut();
  await seconds(29);
  expect([lea.stage, zoe.stage]).toEqual(['interrupted', 'interrupted']);
  await seconds(1);
  for (const { call } of [lea, zoe]) expect([call!.stage, call!.reason]).toEqual(['over', 'lost']);
  expect(open()).toBe(0);
  expect(lea.ended).toEqual([{ outcome: 'answered', seconds: 10 }]);
});

test('who hears the end of an interrupted call knows it was cut', async () => {
  const { lea, zoe } = await talking();
  FakePeer.works = false;
  cut();
  await seconds(5);
  lea.call!.hangUp();
  await settle();
  expect([zoe.stage, zoe.call!.reason]).toEqual(['over', 'lost']);
});

test('a finished call does not ring again when the app reopens', async () => {
  const { lea, zoe } = await talking();
  const { id } = lea.call!;
  zoe.call!.hangUp();
  await settle();
  // Le serveur garde une minute ce que Léa a dit. Son app, elle, a tout oublié.
  const reopened = new World().phone('zoe');
  const said: CallSignal[] = [
    { kind: 'ring', video: false, sdp: 'sdp-1', at: now() },
    { kind: 'taken', device: 'zoe' },
  ];
  reopened.calls.heard(
    said.map((signal) => ({ conversation: ID, call: id, device: 'lea', fromMe: false, signal })),
  );
  expect(reopened.call).toBeNull();
});

test('a hacked server cannot make an old call ring', async () => {
  const world = new World();
  const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
  await lea.calls.start(ID, false);
  await settle();
  const { said } = world.last!;
  const reopened = world.phone('zoe', 'tablette');
  const again = () => reopened.calls.heard([{ ...said, fromMe: false, device: 'lea' }]);
  vi.setSystemTime(Date.now() + 25 * 3_600_000);
  again();
  expect(reopened.stage).toBeNull();
  // Une horloge mal réglée de quelques heures n'empêche pas d'appeler.
  vi.setSystemTime(Date.now() - 37 * 3_600_000);
  again();
  expect(reopened.stage).toBe('ringing');
  expect(zoe.stage).toBe('ringing');
});

/** Le navigateur demande l'autorisation, jusqu'à ce qu'on appelle ce qui est rendu. */
function asking(): () => void {
  let answer!: () => void;
  permission.wait = new Promise((resolve) => (answer = resolve));
  return answer;
}

test('hanging up while the browser asks for the microphone tells the friend', async () => {
  const world = new World();
  const [lea, zoe, tablet] = [world.phone('lea'), world.phone('zoe'), world.phone('zoe', 'b')];
  await lea.calls.start(ID, false);
  await settle();
  const allow = asking();
  void zoe.call!.answer(false);
  await settle();
  zoe.call!.hangUp();
  await settle();
  expect(zoe.said).toEqual(['decline']);
  expect([lea.stage, lea.call!.reason, tablet.call]).toEqual(['over', 'declined', null]);
  allow();
  await settle();
  expect(open()).toBe(0);
});

test('hanging up before our answer leaves tells the friend', async () => {
  // La personne raccroche, ou la liaison ne se prépare pas.
  for (const fails of [false, true]) {
    const world = new World();
    const [lea, zoe, tablet] = [world.phone('lea'), world.phone('zoe'), world.phone('zoe', 'b')];
    await lea.calls.start(ID, false);
    await settle();
    let [resolve, reject] = [(_: string) => {}, (_: Error) => {}];
    const prepared = new Promise<string>((...both) => ([resolve, reject] = both));
    vi.spyOn(FakePeer.prototype, 'answer').mockReturnValueOnce(prepared);
    void zoe.call!.answer(false);
    await settle();
    if (fails) reject(new Error('liaison refusée'));
    else zoe.call!.hangUp();
    await settle();
    expect(zoe.said).toEqual(['decline']);
    expect([lea.stage, lea.call!.reason, tablet.call]).toEqual(['over', 'declined', null]);
    resolve('trop tard');
    await settle();
    expect(zoe.said).toEqual(['decline']);
    expect(open()).toBe(0);
  }
});

test("a friend's call rings if ours fails before it rings", async () => {
  for (const how of ['refused', 'hung up'] as const) {
    const world = new World();
    const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
    await lea.calls.start(ID, false);
    const allow = asking();
    void zoe.calls.start(ID, false);
    await settle();
    expect(zoe.call!.incoming).toBe(false);
    if (how === 'refused') permission.audio = 'NotAllowedError';
    else zoe.call!.hangUp();
    allow();
    await settle();
    expect(zoe.call).toMatchObject({ stage: 'ringing', incoming: true });
    permission.audio = null;
    void zoe.call!.answer(false);
    await settle();
    expect([lea.stage, zoe.stage]).toEqual(['talking', 'talking']);
    lea.call!.hangUp();
    await settle();
  }
});

test('leaving the account with a crossed call leaves nothing ringing', async () => {
  const world = new World();
  const [lea, zoe] = [world.phone('lea'), world.phone('zoe')];
  await lea.calls.start(ID, false);
  asking();
  void zoe.calls.start(ID, false);
  await settle();
  zoe.calls.quit();
  await settle();
  expect(zoe.call).toBeNull();
});

test('mute works while the camera is starting', async () => {
  const { lea, zoe } = await talking();
  const allow = asking();
  void lea.call!.toggleCamera();
  void lea.call!.toggleMicro();
  await settle();
  expect([lea.call!.micro, zoe.call!.friend.micro, FakePeer.all[0]!.micro]).toEqual([false, false, null]);
  allow();
  await settle();
  expect([lea.call!.micro, lea.call!.camera]).toEqual([false, true]);
});

test('a problem solved is no longer shown, and the end closes by itself', async () => {
  const { lea, zoe } = await talking();
  tracks[0]!.onended!(new Event('ended'));
  tracks[0]!.stop();
  await settle();
  expect([lea.call!.micro, lea.call!.problem]).toEqual([false, 'busy']);
  await lea.call!.toggleMicro();
  expect([lea.call!.micro, lea.call!.problem]).toEqual([true, null]);
  permission.video = 'NotAllowedError';
  await lea.call!.toggleCamera();
  expect(lea.call!.problem).toBe('camera');
  zoe.call!.hangUp();
  await seconds(5);
  expect(lea.call).toBeNull();
});
