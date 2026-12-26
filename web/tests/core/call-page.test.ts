//! La page qui porte le son et l'image des appels de l'app Windows. Deux à la fois, sans app.

import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { userEvent } from 'vitest/browser';
import { CallPage, type Answer } from '../../src/call/page.ts';
import { picture, tone } from './tracks.ts';

const SOON = { timeout: 5_000 };
const CALL = '0123456789abcdef';
let sound: AudioContext;
let opened: MediaStreamTrack[];
/** Les caméras branchées. */
let cameras: string[];
/** Ce que répond le système à la place du micro ou de la caméra. */
let refusing: { audio?: string; video?: string };
/** À appeler pour qu'il réponde enfin. */
let waiting: (() => void)[] | undefined;
const pages: Side[] = [];

beforeEach(async () => {
  await userEvent.click(document.body);
  sound = new AudioContext();
  [opened, cameras, refusing, waiting] = [[], ['intégrée'], {}, undefined];
  vi.spyOn(navigator.mediaDevices, 'getUserMedia').mockImplementation(async (wanted = {}) => {
    if (waiting) await new Promise<void>((resolve) => waiting!.push(resolve));
    for (const kind of ['audio', 'video'] as const) {
      if (wanted[kind] && refusing[kind]) throw new DOMException('', refusing[kind]);
    }
    const tracks = [];
    if (wanted.audio) tracks.push(tone(sound));
    if (wanted.video) {
      const name = (wanted.video as { deviceId?: { exact: string } }).deviceId?.exact ?? cameras[0]!;
      if (!cameras.includes(name)) throw new DOMException('', 'OverconstrainedError');
      const track = picture();
      vi.spyOn(track, 'getSettings').mockReturnValue({ deviceId: name });
      tracks.push(track);
    }
    opened.push(...tracks);
    return new MediaStream(tracks);
  });
  vi.spyOn(navigator.mediaDevices, 'enumerateDevices').mockImplementation(async () =>
    // Elles n'ont pas de nom tant qu'aucune n'a servi.
    cameras.map((name) => {
      const deviceId = opened.some((track) => track.kind === 'video') ? name : '';
      return { kind: 'videoinput', deviceId } as MediaDeviceInfo;
    }),
  );
});

afterEach(async () => {
  for (const { page, body } of pages.splice(0)) {
    page.obey({ do: 'release' });
    page.obey({ do: 'close', call: CALL });
    body.remove();
  }
  vi.restoreAllMocks();
  await sound.close();
});

const live = (kind?: 'audio' | 'video') =>
  opened.filter((track) => track.readyState === 'live' && (!kind || track.kind === kind));

class Side {
  readonly said: Answer[] = [];
  readonly body = document.body.appendChild(document.createElement('div'));
  readonly page = new CallPage(this.body, (answer) => this.said.push(answer));

  constructor() {
    pages.push(this);
  }

  /** La prochaine réponse de ce genre. */
  async did<T extends Answer['did']>(did: T, from = 0): Promise<Extract<Answer, { did: T }>> {
    const all = () => this.said.slice(from).filter((one) => one.did === did);
    await expect.poll(() => all().length, SOON).toBeGreaterThan(0);
    return all()[0] as Extract<Answer, { did: T }>;
  }

  async open(what: { micro?: boolean; camera?: boolean; front?: boolean } = { micro: true }) {
    const from = this.said.length;
    this.page.obey({ do: 'open', ask: from, micro: false, camera: false, front: true, ...what });
    const answer = await this.did('opened', from);
    expect(answer.ask).toBe(from);
    return answer;
  }

  send(micro: boolean, camera = false): void {
    this.page.obey({ do: 'send', call: CALL, micro, camera });
  }

  async sdp(order: object): Promise<string> {
    const from = this.said.length;
    this.page.obey({ call: CALL, relays: [], ...order });
    return (await this.did('described', from)).sdp!;
  }

  film(whose: 'friend' | 'self'): HTMLVideoElement {
    return this.body.querySelector(`video.${whose}`)!;
  }

  get sound(): HTMLAudioElement {
    return this.body.querySelector('audio')!;
  }

  get tracks(): MediaStreamTrack[] {
    return (this.film('friend').srcObject as MediaStream).getTracks();
  }
}

async function connect(): Promise<[Side, Side]> {
  const [lea, zoe] = [new Side(), new Side()];
  for (const side of [lea, zoe]) expect(await side.open()).toMatchObject({ micro: null, camera: false });
  const offer = await lea.sdp({ do: 'offer' });
  lea.send(true);
  const answer = zoe.sdp({ do: 'answer', sdp: offer });
  zoe.send(true);
  lea.page.obey({ do: 'accept', call: CALL, sdp: await answer });
  for (const side of [lea, zoe]) {
    expect(await side.did('link')).toEqual({ did: 'link', call: CALL, state: 'connected' });
  }
  return [lea, zoe];
}

test('two pages talk, and turn a camera on', async () => {
  const [lea, zoe] = await connect();
  expect(await zoe.did('told')).toEqual({ did: 'told', call: CALL, told: { micro: true, camera: false } });
  expect(zoe.tracks.map(({ kind }) => kind).sort()).toEqual(['audio', 'video']);
  // Même sans image, le son s'entend.
  await expect.poll(() => zoe.sound.paused, SOON).toBe(false);
  await expect.poll(() => zoe.sound.currentTime, SOON).toBeGreaterThan(0.2);
  expect(zoe.film('friend').muted).toBe(true);
  // Rien à voir : ni l'une ni l'autre.
  for (const whose of ['friend', 'self'] as const) expect(getComputedStyle(zoe.film(whose)).visibility).toBe('hidden');

  expect(await lea.open({ camera: true })).toMatchObject({ micro: null, camera: true, cameras: 1 });
  lea.send(true, true);
  await expect.poll(() => zoe.said.at(-1), SOON).toEqual({ did: 'told', call: CALL, told: { micro: true, camera: true } });
  await expect.poll(() => zoe.film('friend').videoWidth, SOON).toBeGreaterThan(0);
  zoe.page.obey({ do: 'show', friend: 'Image de Léa', self: null });
  expect(zoe.film('friend').ariaLabel).toBe('Image de Léa');
  expect(getComputedStyle(zoe.film('friend')).visibility).toBe('visible');
  lea.page.obey({ do: 'show', friend: null, self: 'Ton image' });
  await expect.poll(() => lea.film('self').videoWidth, SOON).toBe(320);
  expect(lea.film('self').muted).toBe(true);
  expect(getComputedStyle(lea.film('self')).visibility).toBe('visible');

  lea.page.obey({ do: 'closeCamera' });
  lea.send(true);
  expect(live('video')).toHaveLength(0);
  expect(lea.film('self').srcObject).toBeNull();
});

test('a muted microphone is given back, then opened again', async () => {
  const [lea, zoe] = await connect();
  expect(live('audio')).toHaveLength(2);
  lea.send(false);
  expect(live('audio')).toHaveLength(1);
  await expect.poll(() => zoe.said.at(-1), SOON).toMatchObject({ told: { micro: false } });
  lea.send(true);
  await expect.poll(() => live('audio').length, SOON).toBe(2);
  await expect.poll(() => zoe.said.at(-1), SOON).toMatchObject({ told: { micro: true } });
  expect(lea.said.map(({ did }) => did)).not.toContain('microLost');

  // Pris par un autre programme entre-temps.
  lea.send(false);
  refusing.audio = 'NotReadableError';
  lea.send(true);
  await lea.did('microLost');
  // Coupé de nouveau avant qu'il s'ouvre : il se referme.
  refusing = {};
  waiting = [];
  lea.send(true);
  await expect.poll(() => waiting!.length).toBe(1);
  lea.send(false);
  waiting.splice(0).forEach((answer) => answer());
  waiting = undefined;
  await new Promise((resolve) => setTimeout(resolve, 100));
  expect(live('audio')).toHaveLength(1);
});

test('refused, missing or taken', async () => {
  const lea = new Side();
  refusing.video = 'NotFoundError';
  expect(await lea.open({ micro: true, camera: true })).toMatchObject({ micro: null, camera: false });
  expect(live()).toHaveLength(1);
  refusing.audio = 'NotAllowedError';
  lea.page.obey({ do: 'release' });
  expect(live()).toHaveLength(0);
  expect(await lea.open()).toMatchObject({ micro: 'refused', camera: false });
  for (const name of ['NotFoundError', 'NotReadableError', 'AbortError']) {
    refusing.audio = name;
    expect(await lea.open()).toMatchObject({ micro: 'busy' });
  }
  expect(live()).toHaveLength(0);
});

test('nothing stays open after hanging up while it opens', async () => {
  const lea = new Side();
  waiting = [];
  lea.page.obey({ do: 'open', ask: 1, micro: true, camera: true, front: true });
  await expect.poll(() => waiting!.length).toBe(1);
  lea.page.obey({ do: 'release' });
  // L'appel suivant demande déjà.
  lea.page.obey({ do: 'open', ask: 2, micro: true, camera: false, front: true });
  await expect.poll(() => waiting!.length).toBe(2);
  waiting.splice(0).forEach((answer) => answer());
  waiting = undefined;
  expect(await lea.did('opened')).toMatchObject({ ask: 2, micro: null, camera: false });
  expect(live().map(({ kind }) => kind)).toEqual(['audio']);
  expect(lea.said).toHaveLength(1);
});

test('what is unplugged is told once', async () => {
  const [lea] = await connect();
  await lea.open({ camera: true });
  lea.send(true, true);
  const [micro, camera] = [live('audio')[0]!, live('video')[0]!];
  // Windows arrête la piste, puis le dit.
  for (const track of [micro, camera]) {
    track.stop();
    track.dispatchEvent(new Event('ended'));
  }
  await lea.did('microLost');
  await lea.did('cameraLost');
  // Rouverte à la demande de la personne.
  expect(await lea.open()).toMatchObject({ micro: null });
  lea.send(true);
  expect(lea.said.filter(({ did }) => did === 'microLost')).toHaveLength(1);
  // L'ancienne ne compte plus.
  micro.dispatchEvent(new Event('ended'));
  expect(lea.said.filter(({ did }) => did === 'microLost')).toHaveLength(1);
});

test('the other camera', async () => {
  const lea = new Side();
  cameras = ['intégrée', 'à part'];
  expect(await lea.open({ camera: true })).toMatchObject({ camera: true, cameras: 2 });
  expect(live('video')[0]!.getSettings().deviceId).toBe('intégrée');
  await lea.open({ camera: true, front: false });
  expect(live('video').map((track) => track.getSettings().deviceId)).toEqual(['à part']);
  await lea.open({ camera: true, front: true });
  expect(live('video').map((track) => track.getSettings().deviceId)).toEqual(['intégrée']);
  // Débranchée : l'app reviendra d'elle-même à la première.
  cameras = ['intégrée'];
  expect(await lea.open({ camera: true, front: false })).toMatchObject({ camera: false });
});

test('a restart, then goodbye', async () => {
  const [lea, zoe] = await connect();
  const from = lea.said.length;
  const offer = await lea.sdp({ do: 'restart' });
  expect(offer).toMatch(/^a=candidate:/m);
  lea.page.obey({ do: 'accept', call: CALL, sdp: await zoe.sdp({ do: 'answer', sdp: offer }) });
  await new Promise((resolve) => setTimeout(resolve, 300));
  expect(lea.said.slice(from).filter((one) => one.did === 'described' && !one.sdp)).toEqual([]);
  lea.page.obey({ do: 'close', call: CALL });
  await expect.poll(() => zoe.said.at(-1), SOON).toEqual({ did: 'told', call: CALL, told: 'bye' });
  const count = lea.said.length;
  zoe.page.obey({ do: 'close', call: CALL });
  await new Promise((resolve) => setTimeout(resolve, 500));
  expect(lea.said).toHaveLength(count);
  for (const one of [lea.film('friend'), lea.sound]) expect(one.srcObject).toBeNull();
});

test('what the app asks to draw around the pictures', () => {
  const { page, body } = new Side();
  const drawn = body.querySelector('svg')!;
  const plain = { do: 'dress', around: '#080c2b', lines: null, tile: '', width: 192, height: 120, zoom: 1, wide: false };
  page.obey({ ...plain, around: '#2036a8', lines: '#8a9cf0', tile: 'M8,0A8,8 0 0 1 0,8' });
  expect(body.style.backgroundColor).toBe('rgb(32, 54, 168)');
  expect(drawn).toBeVisible();
  expect(drawn.querySelector('path')!.getAttribute('d')).toBe('M8,0A8,8 0 0 1 0,8');
  expect(getComputedStyle(drawn.querySelector('path')!).stroke).toBe('rgb(138, 156, 240)');
  const pattern = drawn.querySelector('pattern')!;
  expect([pattern.width.baseVal.value, pattern.height.baseVal.value]).toEqual([192, 120]);
  // Derrière une image, une couleur unie.
  page.obey(plain);
  expect(body.style.backgroundColor).toBe('rgb(8, 12, 43)');
  expect(drawn).not.toBeVisible();
  // Quand Windows agrandit les lettres, il agrandit toute la page : l'app dit de combien la réduire.
  page.obey({ ...plain, zoom: 0.5, wide: true });
  expect(getComputedStyle(body).zoom).toBe('0.5');
  const self = body.querySelector('video.self')!;
  expect(self).toHaveClass('wide');
  page.obey(plain);
  expect(self).not.toHaveClass('wide');
});

test('a line that cannot be made is told', async () => {
  const lea = new Side();
  await lea.open();
  // Un relais mal écrit : l'app attendrait sans fin.
  expect(await lea.sdp({ do: 'offer', relays: [{ urls: ['pas une adresse'], username: '', credential: '' }] })).toBeNull();
});

test('nonsense changes nothing', async () => {
  const lea = new Side();
  const unhandled = vi.fn();
  window.addEventListener('unhandledrejection', unhandled);
  for (const nonsense of [null, 3, 'open', {}, { do: 'explode' }, { do: 'constructor' }]) lea.page.obey(nonsense);
  // Un appel déjà fini, ou jamais commencé.
  lea.page.obey({ do: 'restart', call: 'autre' });
  lea.page.obey({ do: 'accept', call: 'autre', sdp: 'v=0' });
  lea.page.obey({ do: 'close', call: 'autre' });
  expect(await lea.sdp({ do: 'answer', sdp: 'v=0' })).toBeNull();
  lea.page.obey({ do: 'close', call: CALL });
  await lea.sdp({ do: 'offer' });
  const from = lea.said.length;
  lea.page.obey({ do: 'accept', call: CALL, sdp: 'v=0' });
  expect(await lea.did('described', from)).toEqual({ did: 'described', call: CALL, sdp: null });
  // Raccroché pendant qu'elle se décrit.
  lea.page.obey({ do: 'restart', call: CALL });
  lea.page.obey({ do: 'close', call: CALL });
  const count = lea.said.length;
  await new Promise((resolve) => setTimeout(resolve, 2_500));
  expect(lea.said).toHaveLength(count);
  expect(unhandled).not.toHaveBeenCalled();
  window.removeEventListener('unhandledrejection', unhandled);
});
