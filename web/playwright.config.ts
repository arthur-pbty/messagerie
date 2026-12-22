import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: 'tests/e2e',
  globalSetup: './tests/e2e/build.ts',
  fullyParallel: true,
  workers: 3,
  reporter: 'list',
  use: { channel: 'chrome', locale: 'fr-FR', timezoneId: 'Europe/Paris' },
});
