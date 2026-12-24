//! Le site construit et livré par le serveur, avec des données jetables.

import { test as base, type Browser, type Page } from '@playwright/test';
import { fileURLToPath } from 'node:url';
import { freeAddress, startServer } from '../server.ts';

export { expect, type Locator, type Page } from '@playwright/test';

const MESSAGERIE_WEB_DIR = fileURLToPath(new URL('../../dist', import.meta.url));

export const test = base.extend<{ otherPage: Page; thirdPage: Page }, { site: string }>({
  site: [
    async ({}, use) => {
      const address = await freeAddress();
      const stop = await startServer(address, {
        MESSAGERIE_WEB_DIR,
        MESSAGERIE_TRUST_PROXY: 'oui',
      });
      await use(`http://${address}`);
      await stop();
    },
    { scope: 'worker' },
  ],
  baseURL: ({ site }, use) => use(site),
  extraHTTPHeaders: ({}, use) => use(elsewhere()),
  page: async ({ page }, use) => {
    hearFileChoosers(page);
    await use(page);
  },
  otherPage: ({ browser, baseURL }, use) => inOwnBrowser(browser, baseURL, use),
  thirdPage: ({ browser, baseURL }, use) => inOwnBrowser(browser, baseURL, use),
});

/** Une page dans un autre navigateur, qui ne partage rien avec les autres. */
async function inOwnBrowser(
  browser: Browser,
  baseURL: string | undefined,
  use: (page: Page) => Promise<void>,
): Promise<void> {
  const context = await browser.newContext({ baseURL, extraHTTPHeaders: elsewhere() });
  const page = await context.newPage();
  hearFileChoosers(page);
  await use(page);
  await context.close();
}

/** Sans personne qui écoute déjà, un choix de fichier ouvert aussitôt demandé se perd. */
const hearFileChoosers = (page: Page) => void page.on('filechooser', () => {});

let visitors = 0;

/** Une adresse à part : le serveur limite les inscriptions par adresse. */
const elsewhere = () => ({ 'x-forwarded-for': `203.0.113.${visitors++ % 256}` });
