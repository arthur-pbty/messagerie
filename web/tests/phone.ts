//! Un téléphone déjà connecté, le temps d'un essai : le vrai moteur de l'app Android.

import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';

export type Phone = {
  id: string;
  /** Lit une image grise, un octet par point, et accueille l'appareil dont c'est le code. */
  scan: (picture: { width: number; height: number; gray: Buffer }) => Promise<string>;
  close: () => Promise<void>;
};

export async function startPhone(server: string, name: string, password: string): Promise<Phone> {
  const pictures = await mkdtemp(join(tmpdir(), 'messagerie-'));
  const example = ['run', '--quiet', '--package', 'messagerie-app', '--example', 'phone', '--'];
  const phone = spawn('cargo', [...example, server, name, password], {
    stdio: ['pipe', 'pipe', 'inherit'],
  });
  const lines = createInterface(phone.stdout)[Symbol.asyncIterator]();
  const answer = async () => {
    const { value, done } = await lines.next();
    if (done) throw new Error("le téléphone d'essai s'est arrêté");
    return value;
  };
  return {
    id: await answer(),
    async scan({ width, height, gray }) {
      const file = join(pictures, 'image');
      await writeFile(file, gray);
      phone.stdin.write(`${width} ${height} ${file}\n`);
      return answer();
    },
    async close() {
      const closed = once(phone, 'exit');
      phone.stdin.end();
      await closed;
      await rm(pictures, { recursive: true });
    },
  };
}
