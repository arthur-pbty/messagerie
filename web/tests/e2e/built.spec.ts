import { expect, test, type Page } from './site.ts';
import {
  NEW_PASSWORD,
  PASSWORD,
  button,
  confirmCode,
  field,
  heading,
  logIn,
  signUp,
} from './steps.ts';

/** Bien sous le Mo promis : au-delà, c'est que la compression ne marche plus. */
const LARGEST_FIRST_LOAD = 500_000;

/** Inscription, connexion dans un autre navigateur, puis récupération. */
async function journey(page: Page, otherPage: Page): Promise<void> {
  const { id, code } = await signUp(page);
  await confirmCode(page);
  await expect(heading(page, 'Léa')).toBeVisible();

  await logIn(otherPage, id, PASSWORD);
  await expect(heading(otherPage, 'Léa')).toBeVisible();
  await expect(otherPage.getByRole('listitem')).toHaveCount(2);

  await page.goto('/#recuperation');
  await field(page, 'Ton code de secours').fill(code);
  await field(page, 'Nouveau mot de passe').fill(NEW_PASSWORD);
  await button(page, 'Changer mon mot de passe').click();
  await expect(page.getByText('Ton mot de passe est changé.')).toBeVisible();
}

test('whole journey works on the built site', async ({ page, otherPage }) => {
  await journey(page, otherPage);
});

test('no blocked content and no other server', async ({ page, otherPage, site }) => {
  const complaints: string[] = [];
  const hosts = new Set<string>();
  for (const context of [page.context(), otherPage.context()]) {
    context.on('console', (message) => complaints.push(message.text()));
    context.on('weberror', ({ error }) => complaints.push(String(error())));
    context.on('request', (request) => hosts.add(new URL(request.url()).origin));
  }
  await journey(page, otherPage);
  expect(complaints).toEqual([]);
  expect([...hosts]).toEqual([site]);
});

test('first load stays under 1 MB', async ({ page }) => {
  const sizes = new Map<string, Promise<number>>();
  page.context().on('requestfinished', (request) => {
    const size = request.sizes().then((all) => all.responseHeadersSize + all.responseBodySize);
    sizes.set(new URL(request.url()).pathname, size);
  });
  await page.goto('/');
  await expect(page.getByRole('link', { name: 'Créer un compte' })).toBeVisible();

  const loaded = await Promise.all(
    [...sizes].map(async ([path, size]) => [path, await size] as const),
  );
  expect(loaded.map(([path]) => path)).toContainEqual(expect.stringMatching(/\.wasm$/));
  const total = loaded.reduce((sum, [, size]) => sum + size, 0);
  expect(total, JSON.stringify(loaded)).toBeLessThan(LARGEST_FIRST_LOAD);
});
