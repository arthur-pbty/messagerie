//! Un vrai serveur, avec des données jetables, le temps des tests.

import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, rm } from 'node:fs/promises';
import { createServer, type AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

/** Une adresse libre, pour ne jamais tomber sur un autre programme. */
export async function freeAddress(): Promise<string> {
  const probe = createServer().listen(0, '127.0.0.1');
  await once(probe, 'listening');
  const { port } = probe.address() as AddressInfo;
  probe.close();
  return `127.0.0.1:${port}`;
}

/** Rend de quoi l'arrêter. Ses données sont jetées avec lui, sauf si leur dossier est donné. */
export async function startServer(
  address: string,
  settings: Record<string, string> = {},
): Promise<() => Promise<void>> {
  const { MESSAGERIE_DATA: kept } = settings;
  const data = kept ?? (await mkdtemp(join(tmpdir(), 'messagerie-')));
  const server = spawn('cargo', ['run', '--quiet', '--package', 'messagerie-server'], {
    env: { ...process.env, ...settings, MESSAGERIE_DATA: data, MESSAGERIE_LISTEN: address },
    stdio: 'inherit',
  });
  const stopped = once(server, 'exit');
  await answering(`http://${address}/v1`, stopped);
  return async () => {
    server.kill();
    await stopped;
    if (!kept) await rm(data, { recursive: true });
  };
}

/** La première fois, le serveur doit d'abord être compilé. */
async function answering(address: string, stopped: Promise<unknown>): Promise<void> {
  let running = true;
  void stopped.then(() => (running = false));
  while (running) {
    try {
      await fetch(address);
      return;
    } catch {
      await sleep(50);
    }
  }
  throw new Error("le serveur de test n'a pas démarré");
}
