import { expect, test, type Page } from './site.ts';
import {
  NEW_PASSWORD,
  PASSWORD,
  atHome,
  button,
  confirmCode,
  createLink,
  field,
  heading,
  join,
  link,
  log,
  logIn,
  openAccount,
  say,
} from './steps.ts';

/** Sous le Mo promis : au-delà, c'est que la compression ne marche plus. */
const LARGEST_FIRST_LOAD = 700_000;

/**
 * Inscription, connexion dans un autre navigateur, ami qui s'inscrit avec un
 * lien, message, réponse, récupération, suppression du compte.
 */
async function journey(page: Page, otherPage: Page, thirdPage: Page): Promise<void> {
  const { id, code } = await join(page, 'Léa');
  await logIn(otherPage, id, PASSWORD);
  await openAccount(otherPage);
  await expect(otherPage.getByRole('listitem')).toHaveCount(2);
  await otherPage.goto('/');
  await atHome(otherPage);

  await thirdPage.goto(await createLink(page));
  await link(thirdPage, 'Créer un compte').click();
  await field(thirdPage, 'Ton nom').fill('Zoé');
  await field(thirdPage, 'Mot de passe').fill(PASSWORD);
  await button(thirdPage, 'Créer mon compte').click();
  await expect(heading(page, 'Zoé')).toBeVisible();
  await confirmCode(thirdPage);
  await expect(heading(thirdPage, 'Léa')).toBeVisible();
  await expect(otherPage.getByRole('link', { name: 'Zoé' })).toBeVisible();
  await say(page, 'coucou');
  await expect(log(thirdPage).getByText('coucou')).toBeVisible();
  await say(thirdPage, 'ça marche !');
  await expect(log(page).getByText('ça marche !')).toBeVisible();

  await page.goto('/#recuperation');
  await field(page, 'Ton code de secours').fill(code);
  await field(page, 'Nouveau mot de passe').fill(NEW_PASSWORD);
  await button(page, 'Changer mon mot de passe').click();
  await expect(page.getByText('Ton mot de passe est changé.')).toBeVisible();

  await page.goto('/#compte/supprimer');
  await field(page, 'Mot de passe').fill(NEW_PASSWORD);
  await button(page, 'Supprimer mon compte').click();
  await expect(link(page, 'Créer un compte')).toBeVisible();
  await expect(thirdPage.getByText("Ce compte n'existe plus.")).toBeVisible();
  await expect(log(thirdPage).getByText('coucou')).toBeVisible();
}

test('whole journey works on the built site', async ({ page, otherPage, thirdPage }) => {
  await journey(page, otherPage, thirdPage);
});

test('no blocked content and no other server', async ({ page, otherPage, thirdPage, site }) => {
  const complaints: string[] = [];
  const hosts = new Set<string>();
  for (const context of [page.context(), otherPage.context(), thirdPage.context()]) {
    context.on('console', (message) => complaints.push(message.text()));
    context.on('weberror', ({ error }) => complaints.push(String(error())));
    context.on('request', (request) => hosts.add(new URL(request.url()).origin));
  }
  await journey(page, otherPage, thirdPage);
  expect(complaints).toEqual([]);
  expect([...hosts]).toEqual([site]);
});

test('a slow start says so', async ({ page }) => {
  const opening = page.getByText('Ouverture…');
  // D'abord la page seule, puis l'app, qui a déjà dessiné son enveloppe.
  const styled = () => page.waitForFunction(() => document.styleSheets.length > 0);
  const drawn = () => page.locator('#app svg').first().waitFor();
  for (const [slow, started] of [['**/assets/*.js', styled], ['**/*.wasm', drawn]] as const) {
    let arrive = () => {};
    const arrived = new Promise<void>((resolve) => (arrive = resolve));
    await page.route(slow, async (route) => {
      await arrived;
      await route.continue();
    });
    await page.goto('/', { waitUntil: 'commit' });
    await started();
    await expect(opening, slow).toBeVisible({ timeout: 3_000 });
    arrive();
    await expect(link(page, 'Créer un compte')).toBeVisible();
    await expect(opening, slow).toHaveCount(0);
    await page.unroute(slow);
  }
});

test('first load stays under 700 KB', async ({ page }) => {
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
