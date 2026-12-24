//! Un vrai relais d'appels, sur cet ordinateur seulement. `make relay` le télécharge.

import { spawn, type ChildProcess } from 'node:child_process';
import { createHmac, randomBytes } from 'node:crypto';
import { createSocket } from 'node:dgram';
import { once } from 'node:events';
import { existsSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { freeAddress } from './server.ts';

const FOLDER = fileURLToPath(new URL('../../target/relay/usr', import.meta.url));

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

  async resume(): Promise<void> {
    const [ip, port] = this.address.split(':');
    const running = spawn(
      join(FOLDER, 'bin/turnserver'),
      [
        '-n',
        `--listening-ip=${ip}`,
        `--relay-ip=${ip}`,
        `--listening-port=${port}`,
        '--use-auth-secret',
        `--static-auth-secret=${this.secret}`,
        '--realm=messagerie',
        '--allow-loopback-peers',
        '--no-tls',
        `--userdb=${join(this.data, 'turndb')}`,
        `--pidfile=${join(this.data, 'pid')}`,
        '--log-file=stdout',
      ],
      { env: { ...process.env, LD_LIBRARY_PATH: join(FOLDER, 'lib') }, stdio: 'ignore' },
    );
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
