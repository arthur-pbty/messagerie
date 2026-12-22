import { expect, test, type Locator, type Page } from './site.ts';

const PASSWORD = 'trois chats dorment';
const NEW_PASSWORD = 'quatre chiens courent';

const heading = (page: Page, name: string) => page.getByRole('heading', { level: 1, name });
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const link = (page: Page, name: string) => page.getByRole('link', { name, exact: true });
const field = (page: Page, name: string) => page.getByRole('textbox', { name, exact: true });

async function signUp(page: Page, name = 'Léa'): Promise<{ id: string; code: string }> {
  await page.goto('/#inscription');
  await field(page, 'Ton nom').fill(name);
  await field(page, 'Mot de passe').fill(PASSWORD);
  await button(page, 'Créer mon compte').click();
  return toWriteDown(page);
}

async function toWriteDown(page: Page): Promise<{ id: string; code: string }> {
  await expect(heading(page, 'Note ton ID et ton code de secours')).toBeVisible();
  const shown = (term: string) =>
    page.locator('dt', { hasText: term }).locator('+ dd').innerText();
  const code = (await shown('Ton code de secours')).trim().replace(/\s+/g, '-');
  return { id: (await shown('Ton ID')).trim(), code };
}

async function confirmCode(page: Page): Promise<void> {
  await page.getByLabel("J'ai noté mon ID et mon code de secours").check();
  await button(page, 'Continuer').click();
}

async function logIn(page: Page, id: string, password: string): Promise<void> {
  await page.goto('/#connexion');
  await field(page, 'Ton ID').fill(id);
  await field(page, 'Mot de passe').fill(password);
  await button(page, 'Se connecter').click();
}

test('sign up, save the code, land on home', async ({ page }) => {
  await page.goto('/');
  await link(page, 'Créer un compte').click();
  await field(page, 'Ton nom').fill('Léa');
  await field(page, 'Mot de passe').fill(PASSWORD);
  await button(page, 'Créer mon compte').click();

  const { id, code } = await toWriteDown(page);
  expect(id).toMatch(/^[2-9A-Z]{4}-[2-9A-Z]{4}$/);
  expect(code).toMatch(/^[2-9A-Z]{4}(-[2-9A-Z]{4}){5}$/);
  await expect(page.getByText('Si tu perds ton mot de passe et ce code, ton compte est perdu. Personne ne peut le récupérer, pas même la personne qui gère le serveur.')).toBeVisible();

  await expect(button(page, 'Continuer')).toBeDisabled();
  await confirmCode(page);
  await expect(heading(page, 'Léa')).toBeVisible();
  await expect(page.getByText(id, { exact: true })).toBeVisible();
  await expect(page.getByRole('listitem')).toHaveText(/Chrome sur Linux\s*Cet appareil/);
});

test('closing before saving the code shows it again', async ({ page }) => {
  const written = await signUp(page);
  await page.reload();
  expect(await toWriteDown(page)).toEqual(written);
  await confirmCode(page);
  await page.reload();
  await expect(heading(page, 'Léa')).toBeVisible();
});

test('log in from another browser with ID and password', async ({ page, otherPage }) => {
  const { id } = await signUp(page, 'Zoé');
  await logIn(otherPage, id.toLowerCase().replace('-', ' '), PASSWORD);
  await expect(heading(otherPage, 'Zoé')).toBeVisible();
  await expect(otherPage.getByRole('listitem')).toHaveCount(2);
});

test('typing a first name explains what an ID is', async ({ page }) => {
  await logIn(page, 'Caroline', PASSWORD);
  await expect(page.getByText("Ça ne ressemble pas à un ID. Ton ID a 8 caractères, comme K7Q4-9MTX. Tu le trouves dans l'app sur un autre appareil, ou là où tu as noté ton code de secours.")).toBeVisible();
  await expect(field(page, 'Ton ID')).toBeFocused();
  await expect(field(page, 'Ton ID')).toHaveAccessibleDescription(/Ça ne ressemble pas à un ID/);
});

test('recover, then the old password is refused', async ({ page, otherPage }) => {
  const { id, code } = await signUp(page);
  await otherPage.goto('/#connexion');
  await link(otherPage, 'Mot de passe oublié ?').click();
  await expect(heading(otherPage, 'Choisir un nouveau mot de passe')).toBeVisible();
  await field(otherPage, 'Ton ID').fill(id);
  await field(otherPage, 'Ton code de secours').fill(code);
  await field(otherPage, 'Nouveau mot de passe').fill(NEW_PASSWORD);
  await button(otherPage, 'Changer mon mot de passe').click();
  await expect(heading(otherPage, 'Léa')).toBeVisible();
  await expect(otherPage.getByText('Ton mot de passe est changé.')).toBeVisible();

  await logOut(otherPage);
  await logIn(otherPage, id, PASSWORD);
  await expect(otherPage.getByText("ID ou mot de passe incorrect. L'ID n'est pas ton nom : il ressemble à K7Q4-9MTX.")).toBeVisible();
  await field(otherPage, 'Mot de passe').fill(NEW_PASSWORD);
  await button(otherPage, 'Se connecter').click();
  await expect(heading(otherPage, 'Léa')).toBeVisible();
});

test('the password can be changed from a connected device', async ({ page }) => {
  const { id, code } = await signUp(page);
  await confirmCode(page);
  await link(page, 'Changer de mot de passe').click();
  await expect(heading(page, 'Changer de mot de passe')).toBeVisible();
  await expect(field(page, 'Ton ID')).toHaveValue(id);
  await field(page, 'Ton code de secours').fill('2345-6789');
  await field(page, 'Nouveau mot de passe').fill(NEW_PASSWORD);
  await button(page, 'Changer mon mot de passe').click();
  await expect(field(page, 'Ton code de secours')).toBeFocused();

  await field(page, 'Ton code de secours').fill(code);
  await button(page, 'Changer mon mot de passe').click();
  await expect(page.getByText('Ton mot de passe est changé.')).toBeVisible();
  await expect(page.getByRole('listitem')).toHaveCount(1);
});

test('disconnecting a device sends it to login with the message', async ({ page, otherPage }) => {
  const { id } = await signUp(page);
  await confirmCode(page);
  await logIn(otherPage, id, PASSWORD);
  await button(otherPage, 'Déconnecter').click();
  await expect(otherPage.getByRole('listitem')).toHaveCount(1);

  await page.reload();
  await expect(heading(page, 'Se connecter')).toBeVisible();
  await expect(page.getByText('Cet appareil a été déconnecté. Reconnecte-toi pour continuer.')).toBeVisible();
  await page.reload();
  await expect(page.getByText('Cet appareil a été déconnecté.')).toBeHidden();
});

async function logOut(page: Page): Promise<void> {
  await button(page, 'Se déconnecter').click();
  await page.getByRole('dialog').getByRole('button', { name: 'Se déconnecter' }).click();
  await expect(link(page, 'Créer un compte')).toBeVisible();
}

test('logging out reminds the ID first', async ({ page }) => {
  const { id } = await signUp(page);
  await confirmCode(page);
  await button(page, 'Se déconnecter').click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText(id);
  await dialog.getByRole('button', { name: 'Rester connecté' }).click();
  await expect(dialog).toBeHidden();
  await expect(heading(page, 'Léa')).toBeVisible();

  await logOut(page);
  await page.reload();
  await expect(link(page, 'Créer un compte')).toBeVisible();
});

test('double click creates one account', async ({ page }) => {
  const created: string[] = [];
  page.on('request', (request) => {
    if (request.url().endsWith('/v1/register/finish')) created.push(request.url());
  });
  await page.goto('/#inscription');
  await field(page, 'Ton nom').fill('Léa');
  await field(page, 'Mot de passe').fill(PASSWORD);
  await button(page, 'Créer mon compte').dblclick();
  await toWriteDown(page);
  expect(created).toHaveLength(1);
});

test('password manager receives the ID', async ({ page }) => {
  await page.addInitScript(() => {
    CredentialsContainer.prototype.store = async (credential) => {
      const { id, password } = credential as Credential & { password: string };
      const username = document.querySelector<HTMLInputElement>('[autocomplete=username]')?.value;
      Object.assign(window, { stored: { id, password, username } });
    };
  });
  const { id } = await signUp(page);
  const stored = await page.evaluate(() => (window as unknown as { stored: unknown }).stored);
  expect(stored).toEqual({ id, password: PASSWORD, username: id });
});

test('a second tab offers to take over', async ({ page, context }) => {
  await signUp(page);
  await confirmCode(page);
  const second = await context.newPage();
  await second.goto('/');
  await expect(second.getByText("L'app est déjà ouverte dans un autre onglet.")).toBeVisible();
  await button(second, 'Utiliser cet onglet').click();
  await expect(heading(second, 'Léa')).toBeVisible();
  await expect(page.getByText("L'app est déjà ouverte dans un autre onglet.")).toBeVisible();
  await button(page, 'Utiliser cet onglet').click();
  await expect(heading(page, 'Léa')).toBeVisible();
});

test('without a network, nothing typed is lost', async ({ page }) => {
  await page.goto('/#inscription');
  await page.route('**/v1/**', (route) => route.abort());
  await field(page, 'Ton nom').fill('Léa');
  await field(page, 'Mot de passe').fill(PASSWORD);
  await button(page, 'Créer mon compte').click();
  await expect(page.getByRole('alert')).toHaveText('Pas de connexion au serveur. Vérifie ta connexion et réessaie.');
  await page.unroute('**/v1/**');
  await button(page, 'Créer mon compte').click();
  await toWriteDown(page);
});

test('an app that cannot start says so', async ({ page }) => {
  await page.route('**/*.wasm', (route) => route.abort());
  await page.goto('/');
  await expect(heading(page, "L'app n'a pas pu démarrer")).toBeVisible();
  await page.unroute('**/*.wasm');
  await button(page, 'Recharger la page').click();
  await expect(link(page, 'Créer un compte')).toBeVisible();
});

test('the back button returns to the previous screen', async ({ page }) => {
  await page.goto('/');
  await link(page, "J'ai déjà un compte").click();
  await link(page, 'Mot de passe oublié ?').click();
  await expect(heading(page, 'Choisir un nouveau mot de passe')).toBeFocused();
  await page.goBack();
  await expect(heading(page, 'Se connecter')).toBeFocused();
  await page.goBack();
  await expect(link(page, 'Créer un compte')).toBeVisible();
});

test('usable at 360 px and with keyboard only', async ({ page }) => {
  const longName = 'W'.repeat(40);
  await page.setViewportSize({ width: 360, height: 740 });
  await page.goto('/');
  await tabTo(link(page, 'Créer un compte'));
  await fits(page);
  await page.keyboard.press('Enter');
  await tabTo(field(page, 'Ton nom'));
  await page.keyboard.type(longName);
  await tabTo(field(page, 'Mot de passe'));
  await page.keyboard.type('court');
  await page.keyboard.press('Enter');
  await expect(field(page, 'Mot de passe')).toBeFocused();
  await fits(page);
  await page.keyboard.press('Control+A');
  await page.keyboard.type(PASSWORD);
  await page.keyboard.press('Enter');
  await toWriteDown(page);
  await fits(page);
  await tabTo(page.getByLabel("J'ai noté mon ID et mon code de secours"));
  await page.keyboard.press('Space');
  await tabTo(button(page, 'Continuer'));
  await page.keyboard.press('Enter');
  await expect(heading(page, longName)).toBeFocused();
  await fits(page);
  await tabTo(link(page, 'Changer de mot de passe'));
  await page.keyboard.press('Enter');
  await expect(heading(page, 'Changer de mot de passe')).toBeFocused();
  await fits(page);
});

/** Avance avec Tab jusqu'à l'élément, qui doit alors se voir. */
async function tabTo(target: Locator): Promise<void> {
  await target.waitFor();
  for (let presses = 0; presses < 15; presses++) {
    await target.page().keyboard.press('Tab');
    // Le cadre d'un champ entoure aussi son bouton « Afficher ».
    const outlines = await target.evaluate((element) =>
      element === document.activeElement
        ? [element, element.parentElement!].map((e) => getComputedStyle(e).outlineStyle)
        : null,
    );
    if (outlines === null) continue;
    expect(outlines, 'le focus doit se voir').toContain('solid');
    return;
  }
  throw new Error(`${target} est inaccessible au clavier`);
}

async function fits(page: Page): Promise<void> {
  const overflowing = await page.evaluate(() =>
    [...document.querySelectorAll('main *')]
      .filter((element) => element.getBoundingClientRect().right > innerWidth)
      .map((element) => element.outerHTML.slice(0, 120)),
  );
  expect(overflowing).toEqual([]);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360);
}
