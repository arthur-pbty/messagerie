//! Se connecter en montrant un QR code à un téléphone déjà connecté.

import { startPhone, type Phone } from '../phone.ts';
import { expect, test as base, type Page } from './site.ts';
import { PASSWORD, atHome, button, heading, link, openAccount } from './steps.ts';

const COLLECT = '**/v1/arrivals/collect';

const test = base.extend<{ phone: Phone }>({
  phone: async ({ baseURL }, use) => {
    const phone = await startPhone(baseURL!, 'Léa', PASSWORD);
    await use(phone);
    await phone.close();
  },
});

const shown = (page: Page) => page.getByRole('img', { name: 'QR code de cet appareil' });

async function showCode(page: Page): Promise<void> {
  await page.goto('/#connexion');
  await link(page, 'Me connecter avec mon téléphone').click();
  await expect(heading(page, 'Te connecter avec ton téléphone')).toBeFocused();
  await expect(shown(page)).toBeVisible();
}

/** Ce que l'écran montre, tel qu'un appareil photo le verrait. */
async function photographed(page: Page): Promise<Parameters<Phone['scan']>[0]> {
  const png = (await shown(page).screenshot()).toString('base64');
  const { width, height, gray } = await page.evaluate(async (png) => {
    const bytes = Uint8Array.from(atob(png), (character) => character.charCodeAt(0));
    const picture = await createImageBitmap(new Blob([bytes]));
    const { width, height } = picture;
    const context = new OffscreenCanvas(width, height).getContext('2d')!;
    context.drawImage(picture, 0, 0);
    const { data } = context.getImageData(0, 0, width, height);
    const gray = Array.from({ length: width * height }, (_, at) => data[4 * at + 1]!);
    return { width, height, gray };
  }, png);
  return { width, height, gray: Buffer.from(gray) };
}

test('a phone lets this device in', async ({ page, phone }) => {
  await page.setViewportSize({ width: 360, height: 740 });
  // Le réseau coupe un moment : le code affiché reste bon.
  let cuts = 0;
  await page.route(COLLECT, (route) => (cuts++ < 2 ? route.abort() : route.continue()));
  await showCode(page);
  await expect(page.getByText(/^Encore [45] min/)).toBeVisible();
  const wide = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(wide).toBeLessThanOrEqual(360);
  await expect.poll(() => cuts).toBeGreaterThan(2);

  expect(await phone.scan(await photographed(page))).toBe('accueilli : Chrome sur Linux');
  await atHome(page);
  await page.reload();
  await atHome(page);
  await openAccount(page, 'Léa');
  await expect(page.getByText(phone.id, { exact: true })).toBeVisible();
  await expect(page.getByRole('listitem')).toHaveCount(2);
});

test('an old code is replaced', async ({ page, phone }) => {
  const expired = { status: 410, json: { code: 'expired' } };
  await page.route(COLLECT, (route) => route.fulfill(expired));
  await showCode(page);
  await expect(page.getByRole('alert')).toHaveText('Ce code a expiré.');
  await expect(shown(page)).toHaveCount(0);
  await page.unroute(COLLECT);
  await button(page, 'Montrer un nouveau code').click();
  await expect(shown(page)).toBeVisible();
  await phone.scan(await photographed(page));
  await atHome(page);
});

test('a code that is no longer shown is no longer asked about', async ({ page }) => {
  await showCode(page);
  await page.waitForRequest(COLLECT);
  await page.goBack();
  await expect(heading(page, 'Se connecter')).toBeVisible();
  await page.waitForTimeout(500);
  let asked = 0;
  page.on('request', (request) => (asked += Number(request.url().includes('/v1/arrivals'))));
  await page.waitForTimeout(5_000);
  expect(asked).toBe(0);
});

test('without a network, it says so and tries again', async ({ page }) => {
  await page.route('**/v1/arrivals', (route) => route.abort());
  await page.goto('/#connexion/telephone');
  await expect(page.getByRole('alert')).toContainText('serveur');
  await page.unroute('**/v1/arrivals');
  await button(page, 'Réessayer').click();
  await expect(shown(page)).toBeVisible();
});
