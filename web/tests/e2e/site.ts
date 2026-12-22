//! Le site construit et son serveur, avec des données jetables.

import { test as base, type Page } from '@playwright/test';
import { preview } from 'vite';
import { freeAddress, startServer } from '../server.ts';

export { expect, type Locator, type Page } from '@playwright/test';

export const test = base.extend<{ otherPage: Page }, { site: string }>({
  site: [
    async ({}, use) => {
      const address = await freeAddress();
      const stop = await startServer(address);
      const site = await preview({
        preview: { port: 0, proxy: { '/v1': `http://${address}` } },
        logLevel: 'warn',
      });
      await use(site.resolvedUrls!.local[0]!);
      await site.close();
      await stop();
    },
    { scope: 'worker' },
  ],
  baseURL: ({ site }, use) => use(site),
  /** Une page dans un autre navigateur, qui ne partage rien avec le premier. */
  otherPage: async ({ browser, baseURL }, use) => {
    const context = await browser.newContext({ baseURL });
    await use(await context.newPage());
    await context.close();
  },
});
