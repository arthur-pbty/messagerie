import type { Browser } from '@playwright/test';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { expect, test, type Locator, type Page } from './site.ts';
import {
  PASSWORD,
  befriend,
  button,
  field,
  fits,
  heading,
  join,
  link,
  log,
  logIn,
  meet,
  say,
  tabTo,
} from './steps.ts';

const SOON = { timeout: 3_000 };

/** Le message lui-même, pas ceux qui le citent. */
const message = (page: Page, text: string) =>
  log(page).locator('.message').filter({ has: page.locator('.said', { hasText: text }) });
const menu = (page: Page) => page.getByRole('dialog');
const choice = (page: Page, name: string) => menu(page).getByRole('button', { name, exact: true });

async function openMenu(page: Page, text: string): Promise<void> {
  const target = message(page, text).last();
  await target.hover();
  await target.getByRole('button', { name: 'Actions' }).click();
  await expect(menu(page)).toBeVisible();
}

async function act(page: Page, text: string, name: string): Promise<void> {
  await openMenu(page, text);
  await choice(page, name).click();
}

async function received(page: Page, text: string): Promise<Locator> {
  const found = message(page, text).last();
  await expect(found).toBeVisible(SOON);
  return found;
}

test('react, change and remove', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(page, 'on y va ?');
  await received(otherPage, 'on y va ?');
  await act(otherPage, 'on y va ?', '👍');
  await expect(menu(otherPage)).toHaveCount(0);
  const chip = (on: Page, name: string) => message(on, 'on y va ?').getByRole('button', { name });
  await expect(chip(otherPage, '👍 : toi')).toBeVisible();
  await expect(chip(page, '👍 : Zoé')).toBeVisible(SOON);

  // Toucher celle de l'autre met la même ; la sienne, l'enlève.
  await chip(page, '👍 : Zoé').click();
  await expect(chip(otherPage, '👍 : Léa et toi')).toBeVisible(SOON);
  await chip(otherPage, '👍 : Léa et toi').click();
  await expect(chip(page, '👍 : toi')).toBeVisible(SOON);

  await act(otherPage, 'on y va ?', '❤️');
  await expect(chip(page, '❤️ : Zoé')).toBeVisible(SOON);
  await openMenu(otherPage, 'on y va ?');
  await expect(choice(otherPage, '❤️')).toHaveAttribute('aria-pressed', 'true');
  await choice(otherPage, 'Autre emoji').click();
  const other = menu(otherPage).getByRole('textbox', { name: 'Un emoji de ton clavier' });
  await expect(other).toBeFocused();
  await otherPage.keyboard.insertText('bof');
  await otherPage.keyboard.press('Enter');
  await expect(menu(otherPage).getByRole('alert')).toHaveText('Il faut un emoji, et un seul.');
  await other.fill('🦖');
  await expect(menu(otherPage)).toHaveCount(0);
  await expect(chip(page, '🦖 : Zoé')).toBeVisible(SOON);
  await expect(chip(page, '❤️')).toHaveCount(0);

  await page.reload();
  await expect(chip(page, '🦖 : Zoé')).toBeVisible();
  await expect(chip(page, '👍 : toi')).toBeVisible();
});

test('reply, and follow the quote to an old message', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(page, 'On mange quoi ?');
  await received(otherPage, 'On mange quoi ?');
  await act(otherPage, 'On mange quoi ?', 'Répondre');
  await expect(field(otherPage, 'Ton message')).toBeFocused();
  await expect(otherPage.getByText('Réponse à Léa', { exact: true })).toBeVisible();
  await otherPage.keyboard.press('Escape');
  await expect(otherPage.getByText('Réponse à Léa', { exact: true })).toBeHidden();

  await act(otherPage, 'On mange quoi ?', 'Répondre');
  // Ce qui est commencé, et ce à quoi on répond, restent en changeant d'écran.
  await field(otherPage, 'Ton message').fill('Des');
  await link(otherPage, 'Fiche').click();
  await expect(field(otherPage, 'Surnom')).toBeVisible();
  await otherPage.goBack();
  await expect(otherPage.getByText('Réponse à Léa', { exact: true })).toBeVisible();
  await say(otherPage, 'Des pâtes');
  await expect(otherPage.getByText('Réponse à Léa', { exact: true })).toBeHidden();
  const quote = (await received(page, 'Des pâtes')).getByRole('button', { name: /^En réponse à Toi/ });
  await expect(quote).toContainText('On mange quoi ?');

  for (let i = 1; i <= 60; i++) await say(page, `message ${i}`);
  await received(otherPage, 'message 60');
  await act(otherPage, 'message 60', 'Répondre');
  await say(otherPage, 'tu en fais trop');
  await received(page, 'tu en fais trop');
  await say(otherPage, 'je répète');
  await received(page, 'je répète');
  await page.reload();
  await expect(message(page, 'je répète')).toBeInViewport();
  await expect(message(page, 'On mange quoi ?')).toHaveCount(0);

  // Une réponse à un message d'il y a longtemps.
  await act(otherPage, 'On mange quoi ?', 'Répondre');
  await say(otherPage, 'alors ?');
  const old = (await received(page, 'alors ?')).getByRole('button', { name: /^En réponse à Toi/ });
  await expect(old).toContainText('On mange quoi ?');
  await old.click();
  await expect(message(page, 'On mange quoi ?').first()).toBeInViewport();
  await expect(message(page, 'On mange quoi ?').first()).toBeFocused();

  // Supprimé ensuite : la citation le dit.
  await act(page, 'On mange quoi ?', 'Supprimer');
  await choice(page, 'Pour tous').click();
  await expect(menu(page)).toHaveCount(0);
  await expect(message(otherPage, 'alors ?')).toContainText('Message supprimé', SOON);
  await expect(message(page, 'alors ?')).toContainText('Message supprimé');
  await page.reload();
  await expect(message(page, 'alors ?')).toContainText('Message supprimé');
});

test('edit keeps the unfinished text', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(page, 'à demian');
  await say(otherPage, 'quoi ?');
  await received(page, 'quoi ?');
  await openMenu(page, 'quoi ?');
  await expect(choice(page, 'Modifier')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(menu(page)).toHaveCount(0);

  await field(page, 'Ton message').fill('pas fini');
  await act(page, 'à demian', 'Modifier');
  await expect(field(page, 'Ton message')).toHaveValue('à demian');
  await expect(field(page, 'Ton message')).toBeFocused();
  await expect(page.getByText('Modifier ton message')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(field(page, 'Ton message')).toHaveValue('pas fini');

  await act(page, 'à demian', 'Modifier');
  // Même en changeant d'écran au milieu d'une modification.
  await link(page, 'Fiche').click();
  await expect(field(page, 'Surnom')).toBeVisible();
  await page.goBack();
  await expect(field(page, 'Ton message')).toHaveValue('pas fini');

  await act(page, 'à demian', 'Modifier');
  await say(page, 'à demain');
  await expect(field(page, 'Ton message')).toHaveValue('pas fini');
  await expect(await received(otherPage, 'à demain')).toContainText('modifié');
  await expect(message(page, 'à demain')).toContainText('modifié');
  await expect(message(otherPage, 'demian')).toHaveCount(0);
  await otherPage.reload();
  await expect(message(otherPage, 'à demain')).toContainText('modifié');

  // Trop long : rien n'est perdu.
  await act(page, 'à demain', 'Modifier');
  await say(page, 'é'.repeat(4_001));
  await expect(page.getByRole('alert')).toHaveText('Un message fait de 1 à 4 000 caractères.');
  await expect(field(page, 'Ton message')).toHaveValue('é'.repeat(4_001));
  await expect(page.getByText('Modifier ton message')).toBeVisible();
  await expect(message(page, 'à demain')).toBeVisible();
});

test('delete for me, delete for all', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(page, 'un');
  await say(page, 'deux');
  await say(otherPage, 'trois');
  await received(page, 'trois');
  await received(otherPage, 'deux');

  await act(page, 'un', 'Supprimer');
  await expect(menu(page)).toContainText('Pour tous : il disparaît aussi chez Zoé, qui a pu le lire avant.');
  await choice(page, 'Annuler').click();
  await expect(message(page, 'un')).toBeVisible();
  await act(page, 'un', 'Supprimer');
  await choice(page, 'Pour tous').click();
  await expect(menu(page)).toHaveCount(0);
  await expect(message(otherPage, 'Message supprimé')).toBeVisible(SOON);
  await expect(message(page, 'Message supprimé')).toBeVisible();
  await expect(message(otherPage, 'un')).toHaveCount(0);
  await otherPage.reload();
  await expect(message(otherPage, 'Message supprimé')).toBeVisible();

  await act(otherPage, 'deux', 'Supprimer');
  await expect(choice(otherPage, 'Pour tous')).toHaveCount(0);
  await otherPage.route('**/v1/**', (route) => route.abort());
  await choice(otherPage, 'Pour moi').click();
  await expect(menu(otherPage).getByRole('alert')).toContainText('Pas de connexion au serveur.');
  await otherPage.unroute('**/v1/**');
  await choice(otherPage, 'Pour moi').click();
  await expect(menu(otherPage)).toHaveCount(0);
  await expect(message(otherPage, 'deux')).toHaveCount(0);
  await act(otherPage, 'trois', 'Supprimer');
  await choice(otherPage, 'Pour moi').click();
  await expect(message(otherPage, 'trois')).toHaveCount(0);
  await otherPage.goto('/');
  await expect(otherPage.getByRole('listitem')).toContainText('Message supprimé');
  await expect(message(page, 'deux')).toBeVisible();
  await expect(message(page, 'trois')).toBeVisible();
});

test('a removed friend can only copy and delete', async ({ page, otherPage, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await meet(page, otherPage);
  await say(page, 'un  souvenir\nà garder');
  await received(otherPage, 'un');
  await act(otherPage, 'un', '👍');
  await expect(message(page, 'un').getByRole('button', { name: '👍 : Zoé' })).toBeVisible(SOON);
  await link(otherPage, 'Fiche').click();
  await button(otherPage, 'Retirer Léa').click();
  await choice(otherPage, 'Retirer').click();
  await expect(page.getByText("Vous n'êtes plus amis.")).toBeVisible();
  await expect(message(page, 'un').getByRole('button', { name: '👍' })).toBeDisabled();
  await openMenu(page, 'un');
  await expect(menu(page).getByRole('button')).toHaveText(['Copier', 'Supprimer']);
  await choice(page, 'Copier').click();
  await expect(menu(page)).toHaveCount(0);
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('un  souvenir\nà garder');
  await act(page, 'un', 'Supprimer');
  await expect(choice(page, 'Pour tous')).toHaveCount(0);
  await choice(page, 'Pour moi').click();
  await expect(message(page, 'un')).toHaveCount(0);
});

async function phone(browser: Browser, baseURL: string | undefined): Promise<Page> {
  const context = await browser.newContext({
    baseURL,
    extraHTTPHeaders: { 'x-forwarded-for': '198.51.100.8' },
    viewport: { width: 390, height: 740 },
    hasTouch: true,
    isMobile: true,
  });
  return context.newPage();
}

test('actions work with a finger', async ({ page, otherPage, browser, baseURL }) => {
  await join(otherPage, 'Zoé');
  const { id } = await join(page, 'Léa');
  await befriend(page, otherPage);
  await say(otherPage, 'regarde https://exemple.fr/chat');
  const mobile = await phone(browser, baseURL);
  await logIn(mobile, id, PASSWORD);
  await mobile.getByRole('listitem').getByRole('link').tap();
  const bubble = message(mobile, 'regarde');
  await expect(bubble.getByRole('button', { name: 'Actions' })).toBeAttached();
  await bubble.getByText('regarde').tap({ position: { x: 12, y: 12 } });
  await expect(menu(mobile)).toBeVisible();
  // En bas de l'écran, à portée du pouce.
  const box = (await menu(mobile).boundingBox())!;
  expect(box.x).toBe(0);
  expect(box.width).toBe(390);
  expect(Math.round(box.y + box.height)).toBe(740);
  await fits(mobile);
  // Toucher à côté la referme, sans rien faire d'autre.
  await mobile.touchscreen.tap(200, 100);
  await expect(menu(mobile)).toHaveCount(0);

  await bubble.getByText('regarde').tap({ position: { x: 12, y: 12 } });
  await choice(mobile, '😂').tap();
  await expect(message(otherPage, 'regarde').getByRole('button', { name: '😂 : Léa' })).toBeVisible(SOON);
  await bubble.getByText('regarde').tap({ position: { x: 12, y: 12 } });
  await choice(mobile, 'Répondre').tap();
  await expect(field(mobile, 'Ton message')).toBeFocused();
  await mobile.keyboard.type('mignon');
  await button(mobile, 'Envoyer').tap();
  await expect(await received(otherPage, 'mignon')).toContainText('regarde');
  await mobile.context().close();
});

test('actions work with a keyboard and a screen reader', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  for (const text of ['un', 'deux', 'trois']) await say(otherPage, text);
  await received(page, 'trois');
  await expect(field(page, 'Ton message')).toBeFocused();
  // Un seul arrêt pour toute la discussion : le dernier message. Les flèches font le reste.
  await page.keyboard.press('Shift+Tab');
  const actions = (text: string) => message(page, text).getByRole('button', { name: 'Actions' });
  await expect(actions('trois')).toBeFocused();
  await expect(actions('trois')).toHaveAccessibleDescription('trois');
  await expect(actions('trois')).toBeInViewport();
  expect(await actions('trois').evaluate((element) => getComputedStyle(element).opacity)).toBe('1');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('ArrowUp');
  await expect(actions('un')).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(actions('deux')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(menu(page)).toHaveAccessibleName('Actions');
  await page.keyboard.press('Escape');
  await expect(actions('deux')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(menu(page)).toBeVisible();
  // Refermé et rouvert dans le même geste.
  await page.evaluate(() => {
    document.querySelector('dialog')!.close();
    (document.activeElement as HTMLElement).click();
  });
  await expect(menu(page)).toBeVisible();
  await tabTo(choice(page, 'Supprimer'));
  await page.keyboard.press('Enter');
  await expect(menu(page)).toHaveAccessibleName('Supprimer ce message ?');
  await tabTo(choice(page, 'Pour moi'));
  await page.keyboard.press('Enter');
  await expect(message(page, 'deux')).toHaveCount(0);
  await expect(log(page)).toBeFocused();
});

test('a link opens elsewhere without a trace', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const visits: (string | undefined)[] = [];
  const site = createServer((request, response) => {
    if (request.url === '/chat') visits.push(request.headers.referer);
    response.setHeader('content-type', 'text/html');
    response.end('<title>un chat</title>');
  });
  await new Promise<void>((ready) => site.listen(0, '127.0.0.1', ready));
  const address = `http://127.0.0.1:${(site.address() as AddressInfo).port}/chat`;
  await say(page, `regarde (${address}).`);
  await received(otherPage, 'regarde');
  await expect(message(otherPage, 'regarde')).toContainText(`regarde (${address}).`);
  const opening = otherPage.waitForEvent('popup');
  await link(otherPage, address).click();
  const opened = await opening;
  await expect(opened).toHaveTitle('un chat');
  expect(await opened.evaluate(() => [window.opener, document.referrer])).toEqual([null, '']);
  expect(visits).toEqual([undefined]);
  await expect(heading(otherPage, 'Léa')).toBeVisible();
  await expect(menu(otherPage)).toHaveCount(0);
  await new Promise((closed) => site.close(closed));
});

test('long names, many reactions, 360 px', async ({ page, otherPage }) => {
  const longName = 'W'.repeat(40);
  await page.setViewportSize({ width: 360, height: 640 });
  await meet(page, otherPage, ['Léa', longName]);
  await say(otherPage, 'x');
  await say(otherPage, 'mot '.repeat(400));
  await received(page, 'mot');
  await act(page, 'x', '👍');
  await act(otherPage, 'x', '👍');
  await expect(message(page, 'x').getByRole('button', { name: /👍/ })).toContainText('2');
  await act(page, 'mot', 'Répondre');
  await fits(page);
  await expect(field(page, 'Ton message')).toBeInViewport({ ratio: 1 });
  await say(page, 'a'.repeat(300));
  await expect(message(page, 'aaa').last()).toBeVisible();
  await fits(page);
  await openMenu(page, 'mot');
  await fits(page);
  await expect(choice(page, 'Supprimer')).toBeInViewport({ ratio: 1 });
  await choice(page, 'Supprimer').click();
  await fits(page);
  await expect(choice(page, 'Annuler')).toBeInViewport({ ratio: 1 });
});
