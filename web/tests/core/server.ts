//! Un vrai serveur, avec des données jetables, le temps des tests.

import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

export default async function start(): Promise<() => Promise<void>> {
  const data = await mkdtemp(join(tmpdir(), 'messagerie-'));
  const server = spawn('cargo', ['run', '--quiet', '--package', 'messagerie-server'], {
    env: { ...process.env, MESSAGERIE_DATA: data },
    stdio: 'inherit',
  });
  const stopped = once(server, 'exit');
  await answering(`http://${process.env.MESSAGERIE_LISTEN}/v1`, stopped);
  return async () => {
    server.kill();
    await stopped;
    await rm(data, { recursive: true });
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
      await sleep(100);
    }
  }
  throw new Error("le serveur de test n'a pas démarré");
}
