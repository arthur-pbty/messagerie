//! Le site construit et livré par le serveur, avec des données jetables.

import { test as base, type Page } from '@playwright/test';
import { fileURLToPath } from 'node:url';
import { freeAddress, startServer } from '../server.ts';

export { expect, type Locator, type Page } from '@playwright/test';

const MESSAGERIE_WEB_DIR = fileURLToPath(new URL('../../dist', import.meta.url));

export const test = base.extend<{ otherPage: Page }, { site: string }>({
  site: [
    async ({}, use) => {
      const address = await freeAddress();
      const stop = await startServer(address, { MESSAGERIE_WEB_DIR });
      await use(`http://${address}`);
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
