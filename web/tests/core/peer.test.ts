//! Deux vraies liaisons, dans la même page.

import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { userEvent } from 'vitest/browser';
import { Peer, type PeerState, type Told } from '../../src/lib/peer.ts';

const SOON = { timeout: 5_000 };
const links: RTCPeerConnection[] = [];
const Real = RTCPeerConnection;
let sound: AudioContext;

beforeEach(async () => {
  // Sans un geste, Chrome ne laisse pas la page faire du son.
  await userEvent.click(document.body);
  sound = new AudioContext();
  vi.stubGlobal(
    'RTCPeerConnection',
    class extends Real {
      constructor(configuration?: RTCConfiguration) {
        super(configuration);
        links.push(this);
      }
    },
  );
});

afterEach(async () => {
  for (const link of links.splice(0)) link.close();
  vi.unstubAllGlobals();
  await sound.close();
});

class Side {
  readonly states: PeerState[] = [];
  readonly told: Told[] = [];
  readonly peer = new Peer([], {
    state: (state) => this.states.push(state),
    told: (told) => this.told.push(told),
  });
  readonly link = links.at(-1)!;

  async received(kind: 'audio' | 'video'): Promise<number> {
    const stats = [...(await this.link.getStats()).values()];
    return stats.find((stat) => stat.type === 'inbound-rtp' && stat.kind === kind)?.bytesReceived ?? 0;
  }
}

function tone(): MediaStreamTrack {
  const [oscillator, output] = [sound.createOscillator(), sound.createMediaStreamDestination()];
  oscillator.connect(output);
  oscillator.start();
  return output.stream.getAudioTracks()[0]!;
}

function picture(): MediaStreamTrack {
  const canvas = Object.assign(document.createElement('canvas'), { width: 320, height: 240 });
  const drawing = canvas.getContext('2d')!;
  const timer = setInterval(() => {
    if (track.readyState === 'ended') return clearInterval(timer);
    drawing.fillStyle = `hsl(${performance.now() % 360} 80% 50%)`;
    drawing.fillRect(0, 0, 320, 240);
  }, 50);
  const track = canvas.captureStream(20).getVideoTracks()[0]!;
  return track;
}

async function connect(): Promise<[Side, Side]> {
  const [lea, zoe] = [new Side(), new Side()];
  await lea.peer.setMicro(tone());
  await zoe.peer.setMicro(tone());
  await lea.peer.accept(await zoe.peer.answer(await lea.peer.offer()));
  for (const side of [lea, zoe]) await expect.poll(() => side.states.at(-1), SOON).toBe('connected');
  return [lea, zoe];
}

/** Le débit reprend, après cet instant. */
async function flows(side: Side, kind: 'audio' | 'video'): Promise<void> {
  const before = await side.received(kind);
  await expect.poll(() => side.received(kind), SOON).toBeGreaterThan(before + 200);
}

test('two peers connect and hear each other', async () => {
  const [lea, zoe] = await connect();
  await Promise.all([flows(lea, 'audio'), flows(zoe, 'audio')]);
  for (const { peer } of [lea, zoe]) {
    expect(peer.remote.getTracks().map(({ kind }) => kind).sort()).toEqual(['audio', 'video']);
  }
  await lea.peer.setMicro(null);
  await new Promise((resolve) => setTimeout(resolve, 300));
  const before = await zoe.received('audio');
  await new Promise((resolve) => setTimeout(resolve, 500));
  expect(await zoe.received('audio')).toBe(before);
});

test('the camera turns on and off without a new offer', async () => {
  const [lea, zoe] = await connect();
  const negotiated = vi.fn();
  for (const { link } of [lea, zoe]) link.addEventListener('signalingstatechange', negotiated);
  await lea.peer.setCamera(picture());
  lea.peer.tell({ micro: true, camera: true });
  await flows(zoe, 'video');
  await expect.poll(() => zoe.told, SOON).toEqual([{ micro: true, camera: true }]);
  await zoe.peer.setCamera(picture());
  await flows(lea, 'video');
  await lea.peer.setCamera(null);
  expect(negotiated).not.toHaveBeenCalled();
});

test('what is said before connecting arrives', async () => {
  const [lea, zoe] = [new Side(), new Side()];
  zoe.peer.tell({ micro: true, camera: false });
  zoe.peer.tell({ micro: false, camera: false });
  await lea.peer.accept(await zoe.peer.answer(await lea.peer.offer()));
  await expect.poll(() => lea.told, SOON).toEqual([{ micro: false, camera: false }]);
});

test('a restart keeps the tracks', async () => {
  const [lea, zoe] = await connect();
  const tracks = zoe.peer.remote.getTracks();
  const credentials = () => zoe.link.remoteDescription!.sdp.match(/ice-ufrag:(.+)/)![1];
  const before = credentials();
  const offer = await lea.peer.restart();
  const answer = await zoe.peer.answer(offer);
  // Les nouvelles adresses sont dedans.
  for (const sdp of [offer, answer]) expect(sdp).toMatch(/^a=candidate:/m);
  await lea.peer.accept(answer);
  expect(credentials()).not.toBe(before);
  await expect.poll(() => lea.states.at(-1), SOON).toBe('connected');
  await Promise.all([flows(lea, 'audio'), flows(zoe, 'audio')]);
  expect(zoe.peer.remote.getTracks()).toEqual(tracks);
});

test('closing is seen by the other within a second', async () => {
  const [lea, zoe] = await connect();
  lea.peer.close();
  await expect.poll(() => zoe.told, { timeout: 1_000 }).toContain('bye');
  expect(lea.told).toEqual([]);
  // La page se ferme d'un coup.
  const [max, ana] = await connect();
  max.link.close();
  await expect.poll(() => ana.told, { timeout: 1_000 }).toContain('bye');
});

test('nonsense on the channel is ignored', async () => {
  const [lea, zoe] = [new Side(), new Side()];
  const channel = vi.spyOn(RTCDataChannel.prototype, 'send');
  await lea.peer.accept(await zoe.peer.answer(await lea.peer.offer()));
  await expect.poll(() => lea.states.at(-1), SOON).toBe('connected');
  lea.peer.tell({ micro: true, camera: false });
  await expect.poll(() => zoe.told.length, SOON).toBe(1);
  const raw = channel.mock.contexts[0] as RTCDataChannel;
  for (const nonsense of ['', '{', 'null', '3', '{"micro":1,"camera":true}', '{"micro":true}']) {
    raw.send(nonsense);
  }
  raw.send(`{"micro":true,"camera":true,"more":"${'a'.repeat(2_000)}"}`);
  raw.send(new Uint8Array(10));
  raw.send('{"micro":false,"camera":true,"more":1}');
  await expect.poll(() => zoe.told.length, SOON).toBe(2);
  expect(zoe.told[1]).toEqual({ micro: false, camera: true });
  channel.mockRestore();
});

test('a broken offer is refused, not thrown at the page', async () => {
  const unhandled = vi.fn();
  window.addEventListener('unhandledrejection', unhandled);
  const audioOnly = new Real();
  audioOnly.addTransceiver('audio');
  const poor = (await audioOnly.createOffer()).sdp!;
  audioOnly.close();
  for (const sdp of ['', 'v=0', 'a'.repeat(20_000), poor]) {
    await expect(new Side().peer.answer(sdp)).rejects.toThrow();
  }
  const { peer } = new Side();
  await peer.offer();
  await expect(peer.accept('v=0')).rejects.toThrow();
  peer.close();
  peer.close();
  await new Promise((resolve) => setTimeout(resolve, 400));
  expect(unhandled).not.toHaveBeenCalled();
  window.removeEventListener('unhandledrejection', unhandled);
});
