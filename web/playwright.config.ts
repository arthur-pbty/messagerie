import { defineConfig } from '@playwright/test';

/**
 * Un fuseau où il est midi : la nuit, « Demain à 8:00 » devient « Ce matin à 8:00 », et
 * minuit change les dates en plein essai. Choisi une fois pour tous les processus.
 */
function noon(): string {
  const late = new Date().getUTCHours() - 12;
  return `Etc/GMT${late < 0 ? '' : '+'}${late}`;
}
process.env.TZ = process.env.MESSAGERIE_NOON ??= noon();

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
    timezoneId: process.env.TZ,
    // Un micro qui bipe chaque seconde.
    launchOptions: { args: ['--use-fake-device-for-media-stream'] },
  },
});
