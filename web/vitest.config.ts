import { playwright } from '@vitest/browser-playwright';
import { defineConfig } from 'vitest/config';
import { block, hold, isHeld, unblock } from './tests/core/network.ts';
import { freeAddress } from './tests/server.ts';

// Le serveur de test lit la même variable, dans tests/core/setup.ts.
process.env.MESSAGERIE_LISTEN ??= await freeAddress();

export default defineConfig({
  server: { proxy: { '/v1': `http://${process.env.MESSAGERIE_LISTEN}` } },
  test: {
    include: ['tests/core/**/*.test.ts'],
    globalSetup: './tests/core/setup.ts',
    // Les calculs de mot de passe sont lents exprès, et l'ordinateur peut être occupé.
    testTimeout: 60_000,
    browser: {
      enabled: true,
      headless: true,
      screenshotFailures: false,
      provider: playwright({ launchOptions: { channel: 'chrome' } }),
      instances: [{ browser: 'chromium' }],
      commands: { block, hold, isHeld, unblock },
    },
  },
});
