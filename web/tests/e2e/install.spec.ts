import { expect, test, type Page } from './site.ts';
import { befriend, createLink, fits, join, openAccount } from './steps.ts';

const offer = (page: Page) => page.getByRole('heading', { name: "L'app pour ton téléphone" });
/** La même phrase sous Windows et sous Linux. */
const offerOnComputer = (page: Page) => page.getByRole('heading', { name: "L'app pour ton ordinateur" });

/** Ce que le site propose aux téléphones Android. `null` : pas encore d'app. */
const publish = (page: Page, version: string | null) =>
  page.route('**/android/version.txt', (route) =>
    version ? route.fulfill({ body: version }) : route.fulfill({ status: 404 }),
  );

/** Ce que le site propose aux ordinateurs Windows. */
const publishWindows = (page: Page, there: boolean) =>
  page.route('**/windows/annonce.txt', (route) =>
    there ? route.fulfill({ body: 'signature\nannonce' }) : route.fulfill({ status: 404 }),
  );

/** Ce que le site propose aux ordinateurs Linux. */
const publishLinux = (page: Page, there: boolean) =>
  page.route('**/linux/annonce.txt', (route) =>
    there ? route.fulfill({ body: 'signature\nannonce' }) : route.fulfill({ status: 404 }),
  );

for (const [name, system] of [
  ['a Mac', 'Macintosh; Intel Mac OS X 10_15_7'],
  ['a small Linux computer', 'X11; Linux aarch64'],
]) {
  test.describe(`on ${name}`, () => {
    test.use({ userAgent: `Mozilla/5.0 (${system}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36` });

    test('nothing is offered', async ({ page }) => {
      await Promise.all([publish(page, '12'), publishWindows(page, true), publishLinux(page, true)]);
      let asked = 0;
      page.on('request', (request) => void (asked += Number(/\/(android|windows|linux)\//.test(request.url()))));
      await page.goto('/');
      await expect(page.getByRole('link', { name: 'Créer un compte' })).toBeVisible();
      await expect(offer(page)).toHaveCount(0);
      await expect(offerOnComputer(page)).toHaveCount(0);
      expect(asked).toBe(0);
    });
  });
}

test.describe('on an Android phone that asks for the computer page', () => {
  test.use({
    userAgent: 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36',
  });

  test('the Linux app is not offered', async ({ page }) => {
    await publishLinux(page, true);
    await page.addInitScript(() => Object.defineProperty(navigator, 'platform', { get: () => 'Linux armv81' }));
    let asked = 0;
    page.on('request', (request) => void (asked += Number(request.url().includes('/linux/'))));
    await page.goto('/');
    await expect(page.getByRole('link', { name: 'Créer un compte' })).toBeVisible();
    await expect(offerOnComputer(page)).toHaveCount(0);
    expect(asked).toBe(0);
  });
});

test.describe('on a Linux computer', () => {
  test.use({
    userAgent: 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36',
  });

  test('the app is offered before signing up, and in the account', async ({ page }) => {
    await publishLinux(page, true);
    await page.goto('/');
    await expect(offerOnComputer(page)).toBeVisible();
    const link = page.getByRole('link', { name: "Télécharger l'app" });
    await expect(link).toHaveAttribute('href', '/linux/messagerie.tar.gz');
    await expect(page.getByText('Debian 13')).toBeVisible();
    await fits(page);

    await join(page, 'Léa');
    await expect(offerOnComputer(page)).toHaveCount(0);
    await openAccount(page, 'Léa');
    await expect(offerOnComputer(page)).toBeVisible();
    await fits(page);
  });

  test('nothing is offered while there is no app', async ({ page }) => {
    await publishLinux(page, false);
    const asked = page.waitForResponse('**/linux/annonce.txt');
    await page.goto('/');
    await asked;
    await expect(page.getByRole('link', { name: 'Créer un compte' })).toBeVisible();
    await expect(offerOnComputer(page)).toHaveCount(0);
  });
});

test.describe('on an Android phone', () => {
  test.use({
    userAgent:
      'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Mobile Safari/537.36',
    viewport: { width: 360, height: 740 },
  });

  test('the app is offered before signing up, and in the account', async ({ page }) => {
    await publish(page, '12');
    await page.goto('/');
    await expect(offer(page)).toBeVisible();
    const link = page.getByRole('link', { name: "Télécharger l'app" });
    await expect(link).toHaveAttribute('href', '/android/messagerie.apk');
    await expect(page.getByText('accepte')).toBeVisible();
    await fits(page);

    await join(page, 'Léa');
    await expect(offer(page)).toHaveCount(0);
    await openAccount(page, 'Léa');
    await expect(offer(page)).toBeVisible();
    await fits(page);
  });

  test('a friend link says to open it again in the app', async ({ page, otherPage }) => {
    await join(otherPage, 'Zoé');
    const link = await createLink(otherPage);
    await publish(page, '12');
    await page.goto(link);
    await expect(offer(page)).toBeVisible();
    await expect(page.getByText('Ouvre de nouveau le lien de Zoé')).toBeVisible();
    await fits(page);
  });

  test('nothing is offered while there is no app', async ({ page, otherPage }) => {
    await publish(page, null);
    const asked = page.waitForResponse('**/android/version.txt');
    await page.goto('/');
    await asked;
    await expect(page.getByRole('link', { name: 'Créer un compte' })).toBeVisible();
    await expect(offer(page)).toHaveCount(0);
    await Promise.all([join(page, 'Léa'), join(otherPage, 'Zoé')]);
    await befriend(page, otherPage);
  });
});

test.describe('on a Windows computer', () => {
  test.use({
    userAgent:
      'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36',
  });

  test('the app is offered before signing up, and in the account', async ({ page }) => {
    await publishWindows(page, true);
    await page.goto('/');
    await expect(offerOnComputer(page)).toBeVisible();
    await expect(offer(page)).toHaveCount(0);
    const link = page.getByRole('link', { name: "Télécharger l'app" });
    await expect(link).toHaveAttribute('href', '/windows/Messagerie-installer.exe');
    // Edge, puis Windows, se méfient d'un programme qu'ils ne connaissent pas.
    await expect(page.getByText('Conserver quand même')).toBeVisible();
    await expect(page.getByText('Exécuter quand même')).toBeVisible();
    await fits(page);

    await join(page, 'Léa');
    await expect(offerOnComputer(page)).toHaveCount(0);
    await openAccount(page, 'Léa');
    await expect(offerOnComputer(page)).toBeVisible();
    await fits(page);
  });

  test('nothing is offered while there is no app', async ({ page }) => {
    await publishWindows(page, false);
    const asked = page.waitForResponse('**/windows/annonce.txt');
    await page.goto('/');
    await asked;
    await expect(page.getByRole('link', { name: 'Créer un compte' })).toBeVisible();
    await expect(offerOnComputer(page)).toHaveCount(0);
  });
});
