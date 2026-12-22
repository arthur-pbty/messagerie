import { createServer } from 'node:net';
import { once } from 'node:events';
import type { AddressInfo } from 'node:net';
import { playwright } from '@vitest/browser-playwright';
import { defineConfig } from 'vitest/config';
import { block, unblock } from './tests/core/network.ts';

/** Un port libre, pour ne jamais tomber sur un autre programme. */
async function freePort(): Promise<number> {
  const probe = createServer().listen(0, '127.0.0.1');
  await once(probe, 'listening');
  const { port } = probe.address() as AddressInfo;
  probe.close();
  return port;
}

// Le serveur de test lit la même variable, dans tests/core/server.ts.
process.env.MESSAGERIE_LISTEN ??= `127.0.0.1:${await freePort()}`;

export default defineConfig({
  server: { proxy: { '/v1': `http://${process.env.MESSAGERIE_LISTEN}` } },
  test: {
    include: ['tests/core/**/*.test.ts'],
    globalSetup: './tests/core/server.ts',
    browser: {
      enabled: true,
      headless: true,
      screenshotFailures: false,
      provider: playwright({ launchOptions: { channel: 'chrome' } }),
      instances: [{ browser: 'chromium' }],
      commands: { block, unblock },
    },
  },
});
