import { expect, test, type Page } from './site.ts';
import {
  NEW_PASSWORD,
  PASSWORD,
  atHome,
  befriend,
  button,
  confirmCode,
  createLink,
  field,
  fits,
  heading,
  join,
  link,
  logIn,
  meet,
  openAccount,
  tabTo,
  toWriteDown,
} from './steps.ts';

const USED_OR_EXPIRED =
  "Ce lien ne marche plus : il a déjà servi, ou ses 10 minutes sont passées. Demande un nouveau lien à la personne qui te l'a envoyé.";
const NOBODY = "Il n'y a encore personne ici. Ajoute quelqu'un pour commencer à discuter.";

/** Remplit l'inscription déjà ouverte. */
async function fillSignUp(page: Page, name: string): Promise<void> {
  await field(page, 'Ton nom').fill(name);
  await field(page, 'Mot de passe').fill(PASSWORD);
  await button(page, 'Créer mon compte').click();
  await toWriteDown(page);
}

const friend = (page: Page, name: string) => page.getByRole('listitem').filter({ hasText: name });

/** La fiche de l'ami, depuis l'accueil. */
async function openCard(page: Page, name: string): Promise<void> {
  await page.goto('/');
  await friend(page, name).getByRole('link').click();
  await link(page, 'Fiche').click();
  await expect(heading(page, name)).toBeVisible();
}

test('a link makes two people friends', async ({ page, otherPage }) => {
  const lea = await join(page, 'Léa');
  await expect(page.getByText(NOBODY)).toBeVisible();
  await join(otherPage, 'Zoé');

  const url = await createLink(page);
  await expect(page.getByText('Envoie ce lien à une seule personne. Il marche une fois, pendant 10 minutes.')).toBeVisible();
  await expect(page.getByRole('img', { name: 'QR code du lien' })).toBeVisible();
  await expect(page.getByText(/^Encore (10 min|9 min \d+ s)$/)).toBeVisible();
  await otherPage.goto(url);
  await expect(heading(otherPage, "Léa t'invite à discuter.")).toBeVisible();
  await expect(otherPage.getByText(lea.id)).toBeVisible();
  await button(otherPage, 'Accepter').click();

  // Chacun voit l'autre, sans recharger.
  await expect(heading(otherPage, 'Léa')).toBeVisible();
  await expect(heading(page, 'Zoé')).toBeVisible();
  for (const [person, other] of [[page, 'Zoé'], [otherPage, 'Léa']] as const) {
    await person.setViewportSize({ width: 390, height: 740 });
    await link(person, 'Retour').click();
    await atHome(person);
    await expect(friend(person, other)).toBeVisible();
    await expect(person.getByText(NOBODY)).toBeHidden();
  }
});

test('an expired link can be replaced', async ({ page }) => {
  await page.clock.install();
  await join(page, 'Léa');
  const url = await createLink(page);
  await page.clock.fastForward('09:30');
  await expect(page.getByText(/^Encore \d+ s$/)).toBeVisible();
  await page.clock.fastForward('00:31');
  await expect(page.getByText('Ce lien a expiré.')).toBeVisible();
  await expect(field(page, 'Ton lien')).toBeHidden();
  await button(page, 'Créer un autre lien').click();
  await expect(field(page, 'Ton lien')).toHaveValue(/#ami\//);
  await expect(field(page, 'Ton lien')).not.toHaveValue(url);
});

test('coming back to a link waits for the new friend, not an old one', async ({ page, otherPage, thirdPage }) => {
  await meet(page, otherPage);
  await join(thirdPage, 'Max');
  await page.goto('/');
  await createLink(page);
  // Le téléphone a fermé la page pendant que la personne envoyait son lien. La
  // liste des amis arrive après l'écran.
  await page.route('**/v1/changes?*', async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 500));
    await route.continue();
  });
  await page.reload();
  await expect(field(page, 'Ton lien')).toHaveValue(/#ami\//);
  await thirdPage.goto(await field(page, 'Ton lien').inputValue());
  await button(thirdPage, 'Accepter').click();
  await expect(heading(page, 'Max')).toBeVisible();
});

test("sharing goes through the device's own menu", async ({ page }) => {
  await page.addInitScript(() => {
    navigator.share = async (data) => void Object.assign(window, { shared: data });
  });
  await join(page, 'Léa');
  const url = await createLink(page);
  await button(page, 'Partager').click();
  const shared = await page.evaluate(() => (window as unknown as { shared: ShareData }).shared);
  expect(shared.url).toBe(url);
});

test('someone without an account signs up and is added', async ({ page, otherPage }) => {
  await join(page, 'Léa');
  await otherPage.goto(await createLink(page));
  await expect(heading(otherPage, "Léa t'invite à discuter.")).toBeVisible();
  await expect(otherPage.getByText('Crée ton compte et vous serez amis.')).toBeVisible();
  await link(otherPage, 'Créer un compte').click();
  await fillSignUp(otherPage, 'Zoé');

  // Avant même d'avoir noté le code : ce temps ne compte pas dans les 10 minutes.
  await expect(heading(page, 'Zoé')).toBeVisible();
  await confirmCode(otherPage);
  await expect(heading(otherPage, 'Léa')).toBeVisible();
});

test('someone who already has an account logs in and is added', async ({ page, otherPage }) => {
  await join(page, 'Léa');
  const zoe = await join(otherPage, 'Zoé');
  await openAccount(otherPage, 'Zoé');
  await button(otherPage, 'Se déconnecter').click();
  await otherPage.getByRole('dialog').getByRole('button', { name: 'Se déconnecter' }).click();

  await otherPage.goto(await createLink(page));
  await link(otherPage, "J'ai déjà un compte").click();
  await field(otherPage, 'Ton ID').fill(zoe.id);
  await field(otherPage, 'Mot de passe').fill(PASSWORD);
  await button(otherPage, 'Se connecter').click();
  await expect(heading(otherPage, 'Léa')).toBeVisible();
  await expect(heading(page, 'Zoé')).toBeVisible();
});

test('reloading during sign-up keeps the invitation', async ({ page, otherPage }) => {
  await join(page, 'Léa');
  await otherPage.goto(await createLink(page));
  await link(otherPage, 'Créer un compte').click();
  await otherPage.reload();
  // Le compte est créé, mais le réseau coupe juste avant l'ajout.
  await otherPage.route('**/accept', (route) => route.abort());
  const cut = otherPage.waitForEvent('requestfailed', (request) => request.url().endsWith('/accept'));
  await fillSignUp(otherPage, 'Zoé');
  await cut;
  await otherPage.unroute('**/accept');
  await otherPage.reload();
  await confirmCode(otherPage);
  await button(otherPage, 'Accepter').click();
  await expect(heading(otherPage, 'Léa')).toBeVisible();
  await expect(heading(page, 'Zoé')).toBeVisible();
});

test('a link opened in a second tab takes over by itself', async ({ page, context, otherPage }) => {
  await join(page, 'Léa');
  await join(otherPage, 'Zoé');
  const second = await context.newPage();
  await second.goto(await createLink(otherPage));
  await expect(heading(second, "Zoé t'invite à discuter.")).toBeVisible();
  await expect(page.getByText("L'app est déjà ouverte dans un autre onglet.")).toBeVisible();
  await button(second, 'Accepter').click();
  await expect(heading(second, 'Zoé')).toBeVisible();
});

test('refusing a link leaves it usable', async ({ page, otherPage }) => {
  await join(page, 'Léa');
  await join(otherPage, 'Zoé');
  const url = await createLink(page);
  await otherPage.goto(url);
  await button(otherPage, 'Refuser').click();
  await atHome(otherPage);
  await expect(otherPage.getByText(NOBODY)).toBeVisible();
  await otherPage.reload();
  await atHome(otherPage);

  await otherPage.goto(url);
  await button(otherPage, 'Accepter').click();
  await expect(heading(otherPage, 'Léa')).toBeVisible();
});

test('refusing a link at launch, before it is checked, is the last word', async ({ page, otherPage }) => {
  await join(page, 'Léa');
  await join(otherPage, 'Zoé');
  await otherPage.goto(await createLink(page));
  await expect(button(otherPage, 'Refuser')).toBeVisible();

  // Au lancement, l'app vérifie que le lien marche encore.
  let answer!: () => void;
  const slow = new Promise<void>((resolve) => (answer = resolve));
  await otherPage.route('**/v1/invitations/*', async (route) => {
    await slow;
    await route.continue();
  });
  await otherPage.reload();
  await button(otherPage, 'Refuser').click();
  await atHome(otherPage);
  const checked = otherPage.waitForResponse('**/v1/invitations/*');
  // Assez pour que le refus passe devant, s'il le pouvait.
  await otherPage.waitForTimeout(1_000);
  answer();
  await checked;
  await otherPage.waitForTimeout(500);
  await atHome(otherPage);
  await otherPage.reload();
  await atHome(otherPage);
  await otherPage.waitForTimeout(500);
  await atHome(otherPage);
});

test('a used, expired or own link is explained', async ({ page, otherPage, thirdPage }) => {
  await join(page, 'Léa');
  const url = await createLink(page);
  await page.goto(url);
  await expect(page.getByText("C'est ton propre lien. Envoie-le à la personne que tu veux ajouter.")).toBeVisible();
  await button(page, 'Continuer').click();
  await atHome(page);

  // Max l'ouvre sans compte ; Zoé s'en sert avant qu'il ait fini de s'inscrire.
  await thirdPage.goto(url);
  await link(thirdPage, 'Créer un compte').click();
  await join(otherPage, 'Zoé');
  await otherPage.goto(url);
  await button(otherPage, 'Accepter').click();
  await expect(heading(otherPage, 'Léa')).toBeVisible();
  await fillSignUp(thirdPage, 'Max');
  const sorry = thirdPage.getByText("Ton compte est prêt, mais le lien de Léa n'était plus valable. Demande-lui un nouveau lien.");
  await expect(sorry).toBeVisible();
  await confirmCode(thirdPage);
  await atHome(thirdPage);
  await expect(sorry).toBeVisible();
  await thirdPage.reload();
  await atHome(thirdPage);

  await thirdPage.goto(url);
  await expect(thirdPage.getByText(USED_OR_EXPIRED)).toBeVisible();
  await button(thirdPage, 'Continuer').click();
  await atHome(thirdPage);
  await thirdPage.goto('/#ami/nimportequoi');
  await expect(thirdPage.getByText(USED_OR_EXPIRED)).toBeVisible();

  // Déjà amis : autant ouvrir la discussion.
  await otherPage.goto('/');
  await otherPage.goto(await createLink(page));
  await expect(heading(otherPage, 'Léa')).toBeVisible();
  await expect(otherPage.getByText('Vous êtes déjà amis.')).toBeVisible();
});

test('without a network, a link can be tried again', async ({ page, otherPage }) => {
  await join(page, 'Léa');
  await join(otherPage, 'Zoé');
  const url = await createLink(page);
  await otherPage.route('**/v1/invitations/**', (route) => route.abort());
  await otherPage.goto(url);
  await expect(otherPage.getByText('Pas de connexion au serveur.')).toBeVisible();
  await otherPage.unroute('**/v1/invitations/**');
  await button(otherPage, 'Réessayer').click();
  await expect(heading(otherPage, "Léa t'invite à discuter.")).toBeVisible();

  await otherPage.route('**/accept', (route) => route.abort());
  await button(otherPage, 'Accepter').click();
  await expect(otherPage.getByRole('alert')).toContainText('Pas de connexion au serveur.');
  await otherPage.unroute('**/accept');
  await button(otherPage, 'Accepter').click();
  await expect(heading(otherPage, 'Léa')).toBeVisible();
});

test('a waiting invitation is never accepted by surprise', async ({ page, otherPage, thirdPage }) => {
  await join(page, 'Léa');
  const { id, code } = await join(otherPage, 'Zoé');
  const url = await createLink(page);
  await otherPage.goto(url);
  await expect(button(otherPage, 'Accepter')).toBeVisible();

  await otherPage.goto('/#recuperation');
  await expect(field(otherPage, 'Ton ID')).toHaveValue(id);
  await field(otherPage, 'Ton code de secours').fill(code);
  await field(otherPage, 'Nouveau mot de passe').fill(NEW_PASSWORD);
  await button(otherPage, 'Changer mon mot de passe').click();
  await expect(heading(otherPage, 'Zoé')).toBeVisible();
  await otherPage.goto('/');
  await expect(button(otherPage, 'Accepter')).toBeVisible();

  // Quelqu'un d'autre s'en sert : au lancement suivant, plus un mot.
  await join(thirdPage, 'Max');
  await thirdPage.goto(url);
  await button(thirdPage, 'Accepter').click();
  await expect(heading(thirdPage, 'Léa')).toBeVisible();
  await otherPage.reload();
  await atHome(otherPage);
  await expect(otherPage.getByText(USED_OR_EXPIRED)).toBeHidden();
});

test('no secret in the address, no name in the tab title', async ({ page, otherPage }) => {
  await join(page, 'Capucine');
  await join(otherPage, 'Barnabé');
  const url = await createLink(page);
  const secret = url.split('/').at(-1)!;
  const titles: string[] = [];
  const look = async (person: Page) => {
    expect(person.url()).not.toContain(secret);
    titles.push(await person.title());
  };
  await look(page);
  await otherPage.goto(url);
  await expect(button(otherPage, 'Accepter')).toBeVisible();
  await look(otherPage);
  await button(otherPage, 'Accepter').click();
  await expect(heading(otherPage, 'Capucine')).toBeVisible();
  await look(otherPage);
  await otherPage.goto('/');
  await openAccount(otherPage, 'Barnabé');
  await look(otherPage);
  await otherPage.goBack();
  await look(otherPage);
  expect(titles).toHaveLength(5);
  for (const title of titles) expect(title).not.toMatch(/Capucine|Barnabé/);
});

test('a nickname replaces the name', async ({ page, otherPage }) => {
  await join(page, 'Léa');
  const zoe = await join(otherPage, 'Zoé');
  await befriend(page, otherPage);
  await expect(heading(page, 'Zoé')).toBeVisible();
  await openCard(page, 'Zoé');
  await expect(page.getByText(zoe.id)).toBeVisible();
  await field(page, 'Surnom').fill('Ma sœur');
  await button(page, 'Enregistrer').click();
  await expect(heading(page, 'Ma sœur')).toBeVisible();
  await expect(page.getByText('Zoé', { exact: true })).toBeVisible();
  await page.reload();
  await expect(field(page, 'Surnom')).toHaveValue('Ma sœur');
  await field(page, 'Surnom').fill('');
  await button(page, 'Enregistrer').click();
  await expect(heading(page, 'Zoé')).toBeVisible();

  const digits = async (person: Page) =>
    (await person.locator('.digits').innerText()).trim().split(/\s+/);
  const code = await digits(page);
  expect(code).toHaveLength(12);
  await openCard(otherPage, 'Léa');
  expect(await digits(otherPage)).toEqual(code);
  await expect(otherPage.getByText("Compare ces chiffres avec ceux de Léa, côte à côte ou de vive voix. S'ils sont identiques, personne ne s'est glissé entre vous.")).toBeVisible();
});

test('removing a friend asks first', async ({ page, otherPage }) => {
  await join(page, 'Léa');
  await join(otherPage, 'Zoé');
  await befriend(page, otherPage);
  await expect(heading(page, 'Zoé')).toBeVisible();
  await openCard(page, 'Zoé');
  await button(page, 'Retirer Zoé').click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText("Retirer Zoé ?");
  await expect(dialog).toContainText("La discussion disparaîtra de tous tes appareils. Zoé gardera la sienne, mais ne pourra plus t'écrire.");
  await dialog.getByRole('button', { name: 'Annuler' }).click();
  await expect(heading(page, 'Zoé')).toBeVisible();
  await button(page, 'Retirer Zoé').click();
  await dialog.getByRole('button', { name: 'Retirer' }).click();
  await atHome(page);
  await expect(page.getByText(NOBODY)).toBeVisible();

  await openCard(otherPage, 'Léa');
  await button(otherPage, 'Supprimer la discussion').click();
  const other = otherPage.getByRole('dialog');
  await expect(other).toContainText('Supprimer la discussion avec Léa ?');
  await expect(other).toContainText('Elle disparaîtra de tous tes appareils.');
  await other.getByRole('button', { name: 'Supprimer' }).click();
  await expect(otherPage.getByText(NOBODY)).toBeVisible();
});

test('a new recovery code replaces the old one', async ({ page, otherPage }) => {
  const { id, code: old } = await join(page, 'Léa');
  await openAccount(page);
  await link(page, 'Refaire mon code de secours').click();
  await expect(page.getByText('Ton ancien code de secours ne marchera plus.')).toBeVisible();
  await field(page, 'Mot de passe').fill('trois chats dormaient');
  await button(page, 'Faire un nouveau code').click();
  await expect(page.getByText('Mot de passe incorrect.')).toBeVisible();
  await expect(field(page, 'Mot de passe')).toBeFocused();

  // La réponse se perd : le code affiché plus tôt ne vaut peut-être plus rien.
  await page.route('**/v1/account/recovery', (route) => route.abort());
  await field(page, 'Mot de passe').fill(PASSWORD);
  await button(page, 'Faire un nouveau code').click();
  await expect(page.getByRole('alert').filter({ hasText: 'Pas de connexion' })).toBeVisible();
  await page.unroute('**/v1/account/recovery');
  await page.goto('/');
  await page.reload();
  const doubt = page.getByText("Le changement de code de secours a été coupé : l'ancien ne marche peut-être plus. Refais-en un maintenant.");
  await expect(doubt).toBeVisible();
  await link(page, 'Refaire mon code de secours').click();
  await field(page, 'Mot de passe').fill(PASSWORD);
  await button(page, 'Faire un nouveau code').click();
  const { code } = await toWriteDown(page);
  expect(code).not.toBe(old);
  await confirmCode(page);
  await expect(heading(page, 'Léa')).toBeVisible();
  await expect(doubt).toBeHidden();

  await otherPage.goto('/#recuperation');
  await field(otherPage, 'Ton ID').fill(id);
  await field(otherPage, 'Ton code de secours').fill(old);
  await field(otherPage, 'Nouveau mot de passe').fill(NEW_PASSWORD);
  await button(otherPage, 'Changer mon mot de passe').click();
  await expect(otherPage.getByText('ID ou code de secours incorrect.')).toBeVisible();
  await field(otherPage, 'Ton code de secours').fill(code);
  await button(otherPage, 'Changer mon mot de passe').click();
  await atHome(otherPage);
});

test('deleting the account needs the password', async ({ page, otherPage }) => {
  const { id } = await join(page, 'Léa');
  await join(otherPage, 'Zoé');
  await befriend(page, otherPage);
  await expect(heading(page, 'Zoé')).toBeVisible();
  await page.goto('/');
  await openAccount(page);
  await link(page, 'Supprimer mon compte').click();
  await expect(page.getByText("Ton compte, tes discussions et ta liste d'amis seront effacés pour toujours. Tes amis garderont les messages que tu leur as envoyés.")).toBeVisible();
  await field(page, 'Mot de passe').fill('trois chats dormaient');
  await button(page, 'Supprimer mon compte').click();
  await expect(page.getByText('Mot de passe incorrect.')).toBeVisible();
  await field(page, 'Mot de passe').fill(PASSWORD);
  await button(page, 'Supprimer mon compte').click();
  await expect(page.getByText('Ton compte est supprimé.')).toBeVisible();
  await expect(link(page, 'Créer un compte')).toBeVisible();

  await logIn(page, id, PASSWORD);
  await expect(page.getByText('ID ou mot de passe incorrect.')).toBeVisible();
  await openCard(otherPage, 'Léa');
  await expect(button(otherPage, 'Supprimer la discussion')).toBeVisible();
});

test('usable at 360 px and with keyboard only', async ({ page, otherPage }) => {
  const longName = 'W'.repeat(40);
  await page.setViewportSize({ width: 360, height: 740 });
  await otherPage.setViewportSize({ width: 360, height: 740 });
  await join(page, longName);
  await join(otherPage, 'Zoé');

  await tabTo(link(page, 'Ajouter un ami'));
  await page.keyboard.press('Enter');
  await expect(field(page, 'Ton lien')).toHaveValue(/#ami\//);
  await fits(page);
  await tabTo(button(page, 'Copier'));

  await otherPage.goto(await field(page, 'Ton lien').inputValue());
  await expect(heading(otherPage, `${longName} t'invite à discuter.`)).toBeFocused();
  await fits(otherPage);
  await tabTo(button(otherPage, 'Accepter'));
  await otherPage.keyboard.press('Enter');
  await expect(heading(otherPage, longName)).toBeVisible();
  await expect(field(otherPage, 'Ton message')).toBeFocused();
  await expect(field(page, 'Ton message')).toBeFocused();
  await otherPage.goto('/');
  await expect(friend(otherPage, longName)).toBeVisible();
  await fits(otherPage);
  await tabTo(friend(otherPage, longName).getByRole('link'));
  await otherPage.keyboard.press('Enter');
  await expect(field(otherPage, 'Ton message')).toBeFocused();
  await fits(otherPage);
  await tabTo(link(otherPage, 'Fiche'));
  await otherPage.keyboard.press('Enter');
  await expect(heading(otherPage, longName)).toBeFocused();
  await fits(otherPage);

  await tabTo(button(otherPage, `Retirer ${longName}`));
  await otherPage.keyboard.press('Enter');
  await expect(otherPage.getByRole('dialog')).toBeVisible();
  await fits(otherPage);
  await otherPage.keyboard.press('Escape');
  await expect(otherPage.getByRole('dialog')).toBeHidden();
  for (const [name, title] of [
    ['Refaire mon code de secours', 'Refaire ton code de secours'],
    ['Supprimer mon compte', 'Supprimer ton compte'],
  ] as const) {
    await otherPage.goto('/#compte');
    await tabTo(link(otherPage, name));
    await otherPage.keyboard.press('Enter');
    await expect(heading(otherPage, title)).toBeFocused();
    await fits(otherPage);
  }
});
