//! « Lu », « écrit… », les messages éphémères et le temps qu'on garde les siens.

import { expect, test, type Page } from './site.ts';
import {
  PASSWORD,
  button,
  choose,
  field,
  fits,
  heading,
  join,
  link,
  log,
  logIn,
  meet,
  message,
  messages,
  openAccount,
  photo,
  say,
  tabTo,
} from './steps.ts';

test.use({ actionTimeout: 15_000 });

const timer = (page: Page) => page.getByLabel('Messages éphémères');
const keep = (page: Page) => page.getByLabel('Garder mes messages');
const presence = (page: Page) => page.getByLabel("Montrer quand je lis et quand j'écris");
const read = (page: Page, text: string) => message(page, text).getByText('Lu', { exact: true });
/** Dans la discussion. La liste le dit aussi. */
const typing = (page: Page) => page.locator('header').getByText('Écrit…');

/** Quitte la discussion : ce qui arrive n'est plus lu. */
async function leave(page: Page): Promise<void> {
  await page.goto('/#accueil');
  await expect(log(page)).toHaveCount(0);
}

async function vanishAfter(page: Page, choice: string): Promise<void> {
  await link(page, 'Fiche').click();
  await timer(page).selectOption({ label: choice });
  await button(page, 'Appliquer').click();
  await expect(field(page, 'Ton message')).toBeVisible();
}

/** Les durées proposées sont longues : le serveur en reçoit une courte. */
async function hurryTimer(page: Page, seconds: number): Promise<void> {
  await page.route('**/v1/conversations/*/messages', async (route) => {
    const body = route.request().postDataJSON() as { timer?: number };
    if (body?.timer) body.timer = seconds;
    await route.continue({ postData: JSON.stringify(body) });
  });
}

test('says when a message is read', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await leave(otherPage);
  await say(page, 'un');
  await expect(otherPage.getByText('1 message non lu')).toBeAttached();
  await expect(read(page, 'un')).toHaveCount(0);
  await otherPage.getByRole('link', { name: /Léa/ }).click();
  await expect(read(page, 'un')).toBeVisible();
  // Une seule fois, sous le dernier.
  await say(page, 'deux');
  await expect(read(page, 'deux')).toBeVisible();
  await expect(read(page, 'un')).toHaveCount(0);
});

test('says when the friend is typing, then shows the message', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await field(otherPage, 'Ton message').pressSequentially('coucou');
  await expect(typing(page)).toBeVisible();
  await expect(typing(otherPage)).toHaveCount(0);
  await otherPage.keyboard.press('Enter');
  await expect(message(page, 'coucou')).toBeVisible();
  await expect(typing(page)).toHaveCount(0);
  // Sans suite, cela s'efface tout seul.
  await field(otherPage, 'Ton message').pressSequentially('euh');
  await expect(typing(page)).toBeVisible();
  await expect(typing(page)).toHaveCount(0, { timeout: 10_000 });
});

test('hides both for both once one of them turns it off', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(page, 'avant');
  await expect(read(page, 'avant')).toBeVisible();
  await leave(otherPage);
  await openAccount(otherPage, 'Zoé');
  await expect(presence(otherPage)).toBeChecked();
  await presence(otherPage).uncheck();
  await otherPage.reload();
  await expect(presence(otherPage)).not.toBeChecked();
  await expect(read(page, 'avant')).toHaveCount(0);
  await leave(otherPage);
  await otherPage.getByRole('link', { name: /Léa/ }).click();
  await field(otherPage, 'Ton message').pressSequentially('en cachette');
  await say(page, 'après');
  await expect(message(otherPage, 'après')).toBeVisible();
  await expect(read(page, 'après')).toHaveCount(0);
  await expect(typing(page)).toHaveCount(0);
});

test('messages vanish for both, with the line that says so', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(page, 'celui-ci reste');
  await hurryTimer(page, 4);
  await vanishAfter(page, '1 heure');
  for (const each of [page, otherPage]) {
    await expect(log(each).getByText('Messages éphémères : 1 heure')).toBeVisible();
    await expect(each.getByText('Messages effacés 4 secondes après lecture')).toBeVisible();
  }
  await say(page, 'celui-là part');
  await choose(page, 'Photo ou vidéo', [await photo(page, 'mer.jpg', 200, 100)]);
  await button(page, 'Envoyer').click();
  await expect(message(otherPage, 'celui-là part')).toBeVisible();
  for (const each of [page, otherPage]) {
    await expect(message(each, 'celui-là part')).toHaveCount(0);
    await expect(log(each).getByRole('img')).toHaveCount(0);
    await expect(messages(each)).toHaveCount(2);
    await expect(message(each, 'celui-ci reste')).toBeVisible();
    await each.reload();
    await expect(messages(each)).toHaveCount(2);
  }
  await otherPage.unrouteAll();
  await vanishAfter(otherPage, 'Désactivés');
  await expect(log(page).getByText('Messages éphémères désactivés')).toBeVisible();
  await expect(page.getByText('Messages effacés')).toHaveCount(0);
});

test('an unread message waits for its reader', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await hurryTimer(page, 2);
  await vanishAfter(page, '1 jour');
  await expect(log(otherPage).getByText('Messages éphémères : 1 jour')).toBeVisible();
  await leave(otherPage);
  await say(page, 'patience');
  await expect(message(page, 'patience')).toBeVisible();
  await expect(message(page, 'patience')).toHaveCount(0);
  await otherPage.getByRole('link', { name: /Léa/ }).click();
  await expect(message(otherPage, 'patience')).toBeVisible();
  await expect(message(otherPage, 'patience')).toHaveCount(0);
});

test('keeps my messages for a while, after a warning', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(page, 'récent');
  await expect(message(otherPage, 'récent')).toBeVisible();
  await leave(page);
  await openAccount(page);
  await keep(page).selectOption({ label: '7 jours' });
  await button(page, 'Appliquer').click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Garder tes messages 7 jours seulement ?');
  await button(page, 'Effacer les anciens').click();
  await expect(page.getByText("C'est fait.")).toBeVisible();
  await page.reload();
  await expect(keep(page).locator('option:checked')).toHaveText('7 jours');
  // Plus longtemps : rien à perdre, rien à confirmer.
  await keep(page).selectOption({ label: 'Toujours' });
  await button(page, 'Appliquer').click();
  await expect(page.getByText("C'est fait.")).toBeVisible();
  await expect(dialog).toBeHidden();
  await leave(page);
  await page.getByRole('link', { name: /Zoé/ }).click();
  await expect(message(page, 'récent')).toBeVisible();
});

test('another device kept everything meanwhile: warns before erasing', async ({ page, thirdPage }) => {
  const { id } = await join(page, 'Léa');
  await logIn(thirdPage, id, PASSWORD);
  for (const each of [page, thirdPage]) await openAccount(each);
  await keep(page).selectOption({ label: '7 jours' });
  await button(page, 'Appliquer').click();
  await button(page, 'Effacer les anciens').click();
  await expect(page.getByText("C'est fait.")).toBeVisible();
  // Plus long que 7 jours, mais plus court que toujours.
  await keep(page).selectOption({ label: '30 jours' });
  await thirdPage.reload();
  await keep(thirdPage).selectOption({ label: 'Toujours' });
  await button(thirdPage, 'Appliquer').click();
  await expect(thirdPage.getByText("C'est fait.")).toBeVisible();
  await button(page, 'Appliquer').click();
  await expect(page.getByRole('dialog')).toContainText('Garder tes messages 30 jours seulement ?');
  await button(page, 'Effacer les anciens').click();
  await expect(page.getByText("C'est fait.")).toBeVisible();
});

test('a setting that could not be saved goes back', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await leave(page);
  await openAccount(page);
  await expect(presence(page)).toBeChecked();
  await page.route('**/v1/account/settings', (route) => route.abort());
  await presence(page).click();
  await expect(page.getByRole('alert')).toContainText('Pas de connexion au serveur');
  await expect(presence(page)).toBeChecked();
});

test('news does not undo a choice being made', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await link(page, 'Fiche').click();
  await timer(page).selectOption({ label: '1 jour' });
  await say(otherPage, 'au fait');
  await expect(page.getByRole('link', { name: /Zoé.*au fait/ })).toBeVisible();
  await expect(timer(page).locator('option:checked')).toHaveText('1 jour');
  await expect(button(page, 'Appliquer')).toBeVisible();
});

test('a slow network never keeps a message from leaving after typing', async ({
  page,
  otherPage,
}) => {
  await meet(page, otherPage);
  // « Écrit… » ne reçoit jamais de réponse.
  await page.route('**/v1/conversations/*/signals', () => {});
  await field(page, 'Ton message').pressSequentially('vite');
  await page.keyboard.press('Enter');
  await expect(message(otherPage, 'vite')).toBeVisible({ timeout: 5_000 });
});

test('one device does not undo the setting of another', async ({ page, otherPage }) => {
  const { id } = await join(page, 'Léa');
  await logIn(otherPage, id, PASSWORD);
  await openAccount(page);
  await expect(presence(page)).toBeChecked();
  await openAccount(otherPage);
  await presence(otherPage).uncheck();
  await otherPage.reload();
  await expect(presence(otherPage)).not.toBeChecked();
  await keep(page).selectOption({ label: '30 jours' });
  await button(page, 'Appliquer').click();
  await button(page, 'Effacer les anciens').click();
  await expect(page.getByText("C'est fait.")).toBeVisible();
  await otherPage.reload();
  await expect(presence(otherPage)).not.toBeChecked();
  await expect(keep(otherPage).locator('option:checked')).toHaveText('30 jours');
});

test('usable at 360 px, with keyboard only and a screen reader', async ({ page, otherPage }) => {
  await page.setViewportSize({ width: 360, height: 640 });
  await meet(page, otherPage);
  await link(page, 'Fiche').click();
  await expect(timer(page)).toHaveAccessibleDescription(/disparaîtront pour vous deux/);
  await tabTo(timer(page));
  await page.keyboard.press('ArrowDown');
  await tabTo(button(page, 'Appliquer'));
  await fits(page);
  await page.keyboard.press('Enter');
  await expect(log(page).getByText('Messages éphémères : 1 heure')).toBeVisible();
  await say(page, 'bientôt parti');
  await expect(read(page, 'bientôt parti')).toBeVisible();
  await field(otherPage, 'Ton message').pressSequentially('je réponds');
  await expect(typing(page)).toBeVisible();
  await fits(page);
  await page.screenshot({ path: 'test-results/comfort-conversation.png' });
  await leave(page);
  await openAccount(page);
  await expect(keep(page)).toBeVisible();
  await expect(presence(page)).toHaveAccessibleDescription(/tu ne verras plus/);
  await expect(keep(page)).toHaveAccessibleDescription(/ne disparaît jamais/);
  await tabTo(presence(page));
  await page.keyboard.press('Space');
  await expect(presence(page)).not.toBeChecked();
  await tabTo(keep(page));
  await keep(page).selectOption({ label: '1 jour' });
  await fits(page);
  await page.screenshot({ path: 'test-results/comfort-account.png', fullPage: true });
  await button(page, 'Appliquer').click();
  await fits(page);
  await expect(heading(page, 'Léa')).toBeAttached();
});
