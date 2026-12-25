//! Un vrai relais d'appels, sur cet ordinateur seulement. `make relay` le télécharge.

import { spawn, type ChildProcess } from 'node:child_process';
import { createHash, createHmac, randomBytes } from 'node:crypto';
import { createSocket } from 'node:dgram';
import { once } from 'node:events';
import { existsSync } from 'node:fs';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { freeAddress } from './server.ts';

const FOLDER = fileURLToPath(new URL('../../target/relay/usr', import.meta.url));

/** Ceux qui seront installés. */
const SETTINGS = fileURLToPath(new URL('../../deploy/turnserver.conf', import.meta.url));
/** L'adresse de la box, vue d'Internet : le relais est derrière elle. */
const OUTSIDE = '203.0.113.9';

export const hasRelay = existsSync(join(FOLDER, 'bin/turnserver'));

export class Relay {
  readonly secret = randomBytes(16).toString('hex');
  #running: ChildProcess | undefined;

  private constructor(
    readonly address: string,
    private readonly data: string,
  ) {}

  static async start(): Promise<Relay> {
    const data = await mkdtemp(join(tmpdir(), 'relais-'));
    const relay = new Relay(await freeAddress(), data);
    await relay.resume();
    return relay;
  }

  get url(): string {
    return `turn:${this.address}?transport=udp`;
  }

  /** Un accès comme ceux que donne notre serveur, valable jusqu'à `until`. */
  access(until: number): RTCIceServer {
    const username = `${until}:essai`;
    const credential = createHmac('sha1', this.secret).update(username).digest('base64');
    return { urls: this.url, username, credential };
  }

  /**
   * Le relais accepte-t-il de parler à cette adresse ? Rend le code du refus, ou 0. Rien
   * ne lui est envoyé.
   */
  async permits(peers: string[]): Promise<Record<string, number>> {
    const [ip, port] = this.address.split(':');
    const socket = createSocket('udp4');
    const ask = async (question: Buffer) => {
      socket.send(question, Number(port), ip);
      const [answer] = await once(socket, 'message', { signal: AbortSignal.timeout(5_000) });
      return read(answer as Buffer);
    };
    try {
      const { username, credential } = this.access(Math.floor(Date.now() / 1_000) + 60);
      const transport = [REQUESTED_TRANSPORT, Buffer.from([17, 0, 0, 0])] as const;
      const greeting = await ask(write(ALLOCATE, [transport]));
      const [realm, nonce] = [greeting.get(REALM)!, greeting.get(NONCE)!];
      const key = createHash('md5').update(`${username}:${realm}:${credential}`).digest();
      const who = [
        [USERNAME, Buffer.from(username!)],
        [REALM, realm],
        [NONCE, nonce],
      ] as const;
      const allocated = await ask(write(ALLOCATE, [transport, ...who], key));
      if (codeIn(allocated)) throw new Error(`pas de place : ${codeIn(allocated)}`);
      const codes: Record<string, number> = {};
      for (const peer of peers) {
        const address = [PEER_ADDRESS, xored(peer)] as const;
        codes[peer] = codeIn(await ask(write(CREATE_PERMISSION, [address, ...who], key)));
      }
      return codes;
    } finally {
      socket.close();
    }
  }

  async resume(): Promise<void> {
    const [ip, port] = this.address.split(':');
    const settings = join(this.data, 'turnserver.conf');
    await writeFile(
      settings,
      `${await readFile(SETTINGS, 'utf8')}
static-auth-secret=${this.secret}
listening-ip=${ip}
listening-port=${port}
relay-ip=${ip}
external-ip=${OUTSIDE}/${ip}
allowed-peer-ip=${ip}
allow-loopback-peers
userdb=${join(this.data, 'turndb')}
pidfile=${join(this.data, 'pid')}
`,
    );
    const running = spawn(join(FOLDER, 'bin/turnserver'), ['-c', settings], {
      env: { ...process.env, LD_LIBRARY_PATH: join(FOLDER, 'lib') },
      stdio: 'ignore',
    });
    this.#running = running;
    // Même si les essais s'arrêtent d'un coup.
    process.once('exit', () => running.kill('SIGKILL'));
    await answering(ip!, Number(port));
  }

  /** Comme un réseau qui tombe : plus rien ne passe. */
  async cut(): Promise<void> {
    const running = this.#running;
    this.#running = undefined;
    if (!running) return;
    const stopped = once(running, 'exit');
    running.kill('SIGKILL');
    await stopped;
  }

  async stop(): Promise<void> {
    await this.cut();
    await rm(this.data, { recursive: true });
  }
}

/** Demande « quelle est mon adresse ? » jusqu'à ce que le relais réponde. */
async function answering(ip: string, port: number): Promise<void> {
  const socket = createSocket('udp4');
  const ask = () => {
    const question = Buffer.alloc(20);
    question.writeUInt16BE(0x0001, 0);
    question.writeUInt32BE(0x2112a442, 4);
    randomBytes(12).copy(question, 8);
    socket.send(question, port, ip);
  };
  const timer = setInterval(ask, 50);
  try {
    await once(socket, 'message', { signal: AbortSignal.timeout(10_000) });
  } finally {
    clearInterval(timer);
    socket.close();
  }
}

// Juste assez de TURN (RFC 8656) pour poser la question.
const ALLOCATE = 0x0003;
const CREATE_PERMISSION = 0x0008;
const USERNAME = 0x0006;
const MESSAGE_INTEGRITY = 0x0008;
const ERROR_CODE = 0x0009;
const PEER_ADDRESS = 0x0012;
const REALM = 0x0014;
const NONCE = 0x0015;
const REQUESTED_TRANSPORT = 0x0019;
const COOKIE = 0x2112a442;

function write(type: number, fields: (readonly [number, Buffer])[], key?: Buffer): Buffer {
  const parts = fields.map(([name, value]) => field(name, value));
  const body = Buffer.concat(parts);
  const head = Buffer.alloc(20);
  head.writeUInt16BE(type, 0);
  head.writeUInt16BE(body.length + (key ? 24 : 0), 2);
  head.writeUInt32BE(COOKIE, 4);
  randomBytes(12).copy(head, 8);
  if (!key) return Buffer.concat([head, body]);
  const signature = createHmac('sha1', key).update(head).update(body).digest();
  return Buffer.concat([head, body, field(MESSAGE_INTEGRITY, signature)]);
}

function field(name: number, value: Buffer): Buffer {
  const written = Buffer.alloc(4 + Math.ceil(value.length / 4) * 4);
  written.writeUInt16BE(name, 0);
  written.writeUInt16BE(value.length, 2);
  value.copy(written, 4);
  return written;
}

function read(answer: Buffer): Map<number, Buffer> {
  const fields = new Map<number, Buffer>();
  for (let place = 20; place < answer.length; ) {
    const length = answer.readUInt16BE(place + 2);
    fields.set(answer.readUInt16BE(place), answer.subarray(place + 4, place + 4 + length));
    place += 4 + Math.ceil(length / 4) * 4;
  }
  return fields;
}

/** 0 si tout va bien. */
function codeIn(answer: Map<number, Buffer>): number {
  const error = answer.get(ERROR_CODE);
  return error ? error[2]! * 100 + error[3]! : 0;
}

/** Une adresse IPv4, port 9. */
function xored(address: string): Buffer {
  const value = Buffer.alloc(8);
  value[1] = 1;
  value.writeUInt16BE(9 ^ (COOKIE >>> 16), 2);
  address.split('.').forEach((part, place) => {
    value[4 + place] = Number(part) ^ ((COOKIE >>> (24 - 8 * place)) & 0xff);
  });
  return value;
}
