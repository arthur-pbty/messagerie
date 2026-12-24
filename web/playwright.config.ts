import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: 'tests/e2e',
  globalSetup: './tests/e2e/build.ts',
  fullyParallel: true,
  workers: 3,
  reporter: 'list',
  // Les calculs de mot de passe sont lents exprès, et l'ordinateur peut être occupé.
  timeout: 90_000,
  expect: { timeout: 20_000 },
  use: {
    channel: 'chrome',
    locale: 'fr-FR',
    timezoneId: 'Europe/Paris',
    // Un micro qui bipe chaque seconde.
    launchOptions: { args: ['--use-fake-device-for-media-stream'] },
  },
});
