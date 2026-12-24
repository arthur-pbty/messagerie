import { svelte } from '@sveltejs/vite-plugin-svelte';
import { playwright } from '@vitest/browser-playwright';
import { defineConfig } from 'vitest/config';
import * as network from './tests/core/network.ts';
import { freeAddress } from './tests/server.ts';

// Le serveur de test lit la même variable, dans tests/core/setup.ts.
process.env.MESSAGERIE_LISTEN ??= await freeAddress();

let requests = 0;

export default defineConfig({
  // Pour les fichiers `.svelte.ts`.
  plugins: [svelte()],
  server: {
    proxy: {
      '/v1': {
        target: `http://${process.env.MESSAGERIE_LISTEN}`,
        // Chaque demande vient d'ailleurs : le serveur limite les inscriptions
        // par adresse, et les tests en font beaucoup.
        configure: (proxy) =>
          proxy.on('proxyReq', (request) =>
            request.setHeader('x-forwarded-for', `203.0.113.${requests++ % 256}`),
          ),
      },
    },
  },
  test: {
    include: ['tests/core/**/*.test.ts'],
    globalSetup: './tests/core/setup.ts',
    // Les calculs de mot de passe sont lents exprès, et l'ordinateur peut être occupé.
    testTimeout: 60_000,
    browser: {
      enabled: true,
      headless: true,
      screenshotFailures: false,
      provider: playwright({
        launchOptions: { channel: 'chrome' },
        contextOptions: { locale: 'fr-FR', timezoneId: 'Europe/Paris' },
      }),
      instances: [{ browser: 'chromium' }],
      commands: { ...network },
    },
  },
});
