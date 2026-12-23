import { expect, test, type Page } from './site.ts';
import {
  NEW_PASSWORD,
  PASSWORD,
  atHome,
  button,
  confirmCode,
  field,
  fits,
  heading,
  join,
  link,
  logIn,
  openAccount,
  signUp,
  tabTo,
  toWriteDown,
} from './steps.ts';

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
  await atHome(page);
  await openAccount(page);
  await expect(page.getByText(id, { exact: true })).toBeVisible();
  await expect(page.getByRole('listitem')).toHaveText(/Chrome sur Linux\s*Cet appareil/);
});

test('closing before saving the code shows it again', async ({ page }) => {
  const written = await signUp(page);
  await page.reload();
  expect(await toWriteDown(page)).toEqual(written);
  await confirmCode(page);
  await page.reload();
  await atHome(page);
});

test('a full device says that it will forget the account', async ({ page }) => {
  await page.goto('/');
  await expect(link(page, 'Créer un compte')).toBeVisible();
  // Une écriture refusée, quelle qu'en soit la raison, arrive au même endroit.
  const owner = await changeOwner(page, 'un autre onglet');
  const { code } = await signUp(page);
  expect(code).toMatch(/^[2-9A-Z]{4}(-[2-9A-Z]{4}){5}$/);
  const warning = page.getByText("Cet appareil n'a plus de place. Libères-en, sinon l'app oubliera ton compte en se fermant.");
  await expect(warning).toBeVisible();

  await changeOwner(page, owner);
  await confirmCode(page);
  await atHome(page);
  await expect(warning).toBeHidden();
  await page.reload();
  await atHome(page);
});

test('log in from another browser with ID and password', async ({ page, otherPage }) => {
  const { id } = await signUp(page, 'Zoé');
  await logIn(otherPage, id.toLowerCase().replace('-', ' '), PASSWORD);
  await openAccount(otherPage, 'Zoé');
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
  await atHome(otherPage);
  await expect(otherPage.getByText('Ton mot de passe est changé.')).toBeVisible();

  await openAccount(otherPage);
  await logOut(otherPage);
  await logIn(otherPage, id, PASSWORD);
  await expect(otherPage.getByText("ID ou mot de passe incorrect. L'ID n'est pas ton nom : il ressemble à K7Q4-9MTX.")).toBeVisible();
  await field(otherPage, 'Mot de passe').fill(NEW_PASSWORD);
  await button(otherPage, 'Se connecter').click();
  await atHome(otherPage);
});

test('the password can be changed from a connected device', async ({ page }) => {
  const { id, code } = await join(page, 'Léa');
  await openAccount(page);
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
  await expect(heading(page, 'Léa')).toBeVisible();
  await expect(page.getByRole('listitem')).toHaveCount(1);
});

test('disconnecting a device sends it to login with the message', async ({ page, otherPage }) => {
  const { id } = await join(page, 'Léa');
  await logIn(otherPage, id, PASSWORD);
  await openAccount(otherPage);
  await button(otherPage, 'Déconnecter').click();
  await expect(otherPage.getByRole('listitem')).toHaveCount(1);

  // Aussitôt, sans que la personne ne fasse rien.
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
  const { id } = await join(page, 'Léa');
  await openAccount(page);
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
  await join(page, 'Léa');
  const second = await context.newPage();
  await second.goto('/');
  await expect(second.getByText("L'app est déjà ouverte dans un autre onglet.")).toBeVisible();
  await button(second, 'Utiliser cet onglet').click();
  await atHome(second);
  await expect(page.getByText("L'app est déjà ouverte dans un autre onglet.")).toBeVisible();
  await button(page, 'Utiliser cet onglet').click();
  await atHome(page);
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

test('a shown password is not changed by the keyboard', async ({ page }) => {
  await page.goto('/#connexion');
  await page.getByRole('button', { name: 'Afficher' }).click();
  const password = field(page, 'Mot de passe');
  await expect(password).toHaveAttribute('type', 'text');
  await expect(password).toHaveAttribute('autocapitalize', 'none');
  await expect(password).toHaveAttribute('autocorrect', 'off');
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
  // Il avait déjà le focus : attendre la réponse, pas seulement le focus.
  await expect(field(page, 'Mot de passe')).toHaveAttribute('aria-invalid', 'true');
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
  await expect(heading(page, 'Discussions')).toBeFocused();
  await fits(page);
  await tabTo(link(page, 'Mon compte'));
  await page.keyboard.press('Enter');
  await expect(heading(page, longName)).toBeFocused();
  await fits(page);
  await tabTo(link(page, 'Changer de mot de passe'));
  await page.keyboard.press('Enter');
  await expect(heading(page, 'Changer de mot de passe')).toBeFocused();
  await fits(page);
});

/** Dit à l'app quel onglet a écrit en dernier. Rend le précédent. */
function changeOwner(page: Page, owner: string): Promise<string> {
  return page.evaluate(async (owner) => {
    const done = <T>(request: IDBRequest<T>) =>
      new Promise<T>((resolve, reject) => {
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
      });
    const database = await done(indexedDB.open('messagerie'));
    const store = database.transaction('device', 'readwrite').objectStore('device');
    const [previous] = await Promise.all([done(store.get('owner')), done(store.put(owner, 'owner'))]);
    database.close();
    return previous;
  }, owner);
}
