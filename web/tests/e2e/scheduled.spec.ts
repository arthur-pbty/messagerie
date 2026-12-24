import { expect, test, type Page } from './site.ts';
import {
  PASSWORD,
  atHome,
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
  tabTo,
} from './steps.ts';

const SERVER = '**/v1/**';
/** Le temps qu'un message programmé arrive, une fois son heure venue. */
const SOON = { timeout: 5_000 };

const messages = (page: Page) => log(page).locator('.message');
const dialog = (page: Page) => page.getByRole('dialog', { name: 'Programmer' });
const when = (page: Page) => dialog(page).getByLabel('Date et heure');
const planned = (page: Page) => page.getByRole('region', { name: 'Messages programmés' });
const items = (page: Page) => planned(page).getByRole('listitem');
const item = (page: Page, text: string) => items(page).filter({ hasText: text });

/** L'heure qu'il sera, comme l'écrit le champ. */
const inSeconds = (page: Page, seconds: number) =>
  page.evaluate((seconds) => {
    const at = new Date(Date.now() + 1_000 * seconds);
    const local = new Date(at.getTime() - 60_000 * at.getTimezoneOffset()).toISOString();
    // Le navigateur n'écrit pas « :00 ».
    return local.slice(0, 19).replace(/:00$/, '');
  }, seconds);

async function openSchedule(page: Page, text?: string): Promise<void> {
  if (text !== undefined) await field(page, 'Ton message').fill(text);
  await button(page, 'Joindre').click();
  await button(page, 'Programmer').click();
}

const confirm = (page: Page) => dialog(page).getByRole('button', { name: /^Programmer pour / });

/** Programme ce qui est écrit, dans `seconds` secondes. */
async function schedule(page: Page, seconds: number, text?: string): Promise<void> {
  await openSchedule(page, text);
  await when(page).fill(await inSeconds(page, seconds));
  await confirm(page).click();
  await expect(dialog(page)).toHaveCount(0);
}

async function tomorrow(page: Page, text: string): Promise<void> {
  await openSchedule(page, text);
  await button(page, 'Demain à 8:00').click();
  await button(page, 'Programmer pour demain à 8:00').click();
  await expect(dialog(page)).toHaveCount(0);
}

test('write now, arrive later, with the app closed', async ({ page, otherPage, context }) => {
  await meet(page, otherPage);
  await expect(page.getByRole('link', { name: /programmé/ })).toHaveCount(0);
  await openSchedule(page, 'Bon anniversaire !');
  await expect(when(page)).not.toHaveValue('');
  await when(page).fill(await inSeconds(page, 8));
  const at = Date.now() + 7_000;
  await expect(confirm(page)).toHaveText(/^Programmer pour (aujourd'hui|demain) à\s\d{1,2}:\d\d$/);
  await confirm(page).click();
  await expect(link(page, '1 message programmé')).toBeVisible();
  await expect(field(page, 'Ton message')).toHaveValue('');
  await expect(field(page, 'Ton message')).toBeFocused();
  await expect(messages(page)).toHaveCount(0);
  await page.close();

  await expect(messages(otherPage)).toHaveText(/Bon anniversaire !/, { timeout: 15_000 });
  expect(Date.now(), 'pas avant son heure').toBeGreaterThanOrEqual(at);
  // Rien ne lui dit qu'il était programmé.
  await expect(log(otherPage)).not.toContainText(/programm/i);
  await expect(otherPage.getByRole('link', { name: /programm/i })).toHaveCount(0);

  const reopened = await context.newPage();
  await reopened.goto('/');
  await reopened.getByRole('link', { name: /Zoé/ }).click();
  await expect(messages(reopened)).toHaveText(/Bon anniversaire !/);
  await expect(reopened.getByRole('link', { name: /programmé/ })).toHaveCount(0);
});

test('change the text, the hour, send now, delete', async ({ page, otherPage, thirdPage }) => {
  const { id } = await join(page, 'Léa');
  await join(otherPage, 'Zoé');
  await befriend(page, otherPage);
  await expect(heading(page, 'Zoé')).toBeVisible();
  await tomorrow(page, 'premier');
  await tomorrow(page, 'deuxième');
  await tomorrow(page, 'troisième');
  await field(page, 'Ton message').fill('commencé');
  await link(page, '3 messages programmés').click();
  await expect(heading(page, 'Messages programmés')).toBeFocused();
  await expect(items(page)).toHaveCount(3);
  for (const text of ['premier', 'deuxième', 'troisième']) {
    await expect(item(page, text)).toContainText('Demain à 8:00');
  }

  // Un autre appareil de la même personne voit et change la même liste.
  await logIn(thirdPage, id, PASSWORD);
  await atHome(thirdPage);
  await thirdPage.getByRole('link', { name: /Zoé/ }).click();
  await link(thirdPage, '3 messages programmés').click();
  await expect(items(thirdPage)).toHaveCount(3);

  await item(page, 'premier').getByRole('button', { name: 'Modifier' }).click();
  const written = dialog(page).getByRole('textbox', { name: 'Message', exact: true });
  await expect(written).toHaveValue('premier');
  await expect(button(page, 'Programmer pour demain à 8:00')).toBeVisible();
  await written.fill('premier, corrigé');
  await when(page).fill((await inSeconds(page, 3 * 86_400)).slice(0, 11) + '18:30');
  await confirm(page).click();
  for (const one of [page, thirdPage]) {
    await expect(item(one, 'premier, corrigé')).toContainText(/Le \S+ \d+ .+ à\s18:30/);
    await expect(items(one).last(), 'par heure').toContainText('premier, corrigé');
  }

  await item(page, 'deuxième').getByRole('button', { name: 'Envoyer maintenant' }).click();
  await expect(messages(otherPage)).toHaveText([/deuxième/], SOON);
  for (const one of [page, thirdPage]) await expect(items(one)).toHaveCount(2);
  await expect(page.getByRole('status').filter({ hasText: 'Envoyé.' })).toBeVisible();

  await item(thirdPage, 'troisième').getByRole('button', { name: 'Supprimer' }).click();
  const sure = thirdPage.getByRole('dialog', { name: 'Supprimer ce message programmé ?' });
  await sure.getByRole('button', { name: 'Supprimer' }).click();
  for (const one of [page, thirdPage]) await expect(items(one)).toHaveCount(1);

  await item(page, 'premier').getByRole('button', { name: 'Supprimer' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Supprimer' }).click();
  await expect(page.getByText('Aucun message programmé.')).toBeVisible();
  await expect(thirdPage.getByText('Aucun message programmé.')).toBeVisible();
  await link(page, 'Retour').click();
  await expect(field(page, 'Ton message')).toHaveValue('commencé');
  await expect(messages(page)).toHaveText([/deuxième/]);
  await expect(messages(otherPage)).toHaveCount(1);
});

test('too late to change it', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await schedule(page, 9, 'trop tard');
  await link(page, '1 message programmé').click();
  await item(page, 'trop tard').getByRole('button', { name: 'Modifier' }).click();
  await dialog(page).getByRole('textbox', { name: 'Message', exact: true }).fill('jamais');
  await expect(messages(otherPage)).toHaveText(/trop tard/, { timeout: 15_000 });
  await button(page, 'Demain à 8:00').click();
  await button(page, 'Programmer pour demain à 8:00').click();
  await expect(page.getByRole('status').filter({ hasText: 'Il vient de partir.' })).toBeVisible();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByText('Aucun message programmé.')).toBeVisible();
  await expect(messages(otherPage)).toHaveText([/trop tard/]);
});

test('a past hour is refused', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await openSchedule(page);
  const failure = page.getByRole('alert');
  await expect(failure).toHaveText("Écris d'abord ton message.");
  await expect(field(page, 'Ton message')).toBeFocused();

  await openSchedule(page, 'coucou');
  await when(page).fill(await inSeconds(page, -60));
  await confirm(page).click();
  await expect(failure).toHaveText('Choisis une heure à venir.');
  await when(page).fill('');
  await dialog(page).getByRole('button', { name: 'Programmer', exact: true }).click();
  await expect(failure).toHaveText('Choisis une date et une heure.');
  await when(page).fill(await inSeconds(page, 367 * 86_400));
  await confirm(page).click();
  await expect(failure).toHaveText("Un an à l'avance, c'est le maximum.");
  await when(page).fill(await inSeconds(page, 86_400));
  await expect(failure).toHaveCount(0);

  await page.keyboard.press('Escape');
  await expect(dialog(page)).toHaveCount(0);
  await expect(field(page, 'Ton message')).toHaveValue('coucou');
  await expect(page.getByRole('link', { name: /programmé/ })).toHaveCount(0);
});

/** Une petite image, en couleurs. */
async function picture(page: Page): Promise<Buffer> {
  const base64 = await page.evaluate(async () => {
    const canvas = new OffscreenCanvas(300, 200);
    const context = canvas.getContext('2d')!;
    context.fillStyle = '#0b6e8a';
    context.fillRect(0, 0, 300, 200);
    const blob = await canvas.convertToBlob({ type: 'image/jpeg' });
    return btoa(String.fromCharCode(...new Uint8Array(await blob.arrayBuffer())));
  });
  return Buffer.from(base64, 'base64');
}

async function choose(page: Page, names: string[]): Promise<void> {
  const buffer = await picture(page);
  await button(page, 'Joindre').click();
  const choosing = page.waitForEvent('filechooser');
  await button(page, 'Photo ou vidéo').click();
  const files = names.map((name) => ({ name, mimeType: 'image/jpeg', buffer }));
  await (await choosing).setFiles(files);
  const chosen = page.getByRole('list', { name: 'À envoyer' }).getByRole('listitem');
  await expect(chosen).toHaveCount(names.length);
}

test('a photo can be scheduled', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await choose(page, ['un.jpg']);
  await tomorrow(page, 'La plage');
  await link(page, '1 message programmé').click();
  await expect(item(page, 'La plage').getByRole('button', { name: 'Ouvrir la photo' })).toBeVisible();
  await item(page, 'La plage').getByRole('button', { name: 'Modifier' }).click();
  await dialog(page).getByRole('textbox', { name: 'Message', exact: true }).fill('La mer');
  await confirm(page).click();
  await expect(dialog(page)).toHaveCount(0);
  await item(page, 'La mer').getByRole('button', { name: 'Envoyer maintenant' }).click();
  await expect(messages(otherPage)).toHaveText(/La mer/, SOON);
  await expect(messages(otherPage).getByRole('button', { name: 'Ouvrir la photo' })).toBeVisible();

  // Plusieurs, puis le texte : ils partent ensemble, dans l'ordre.
  await link(page, 'Retour').click();
  await choose(page, ['deux.jpg', 'trois.jpg']);
  await schedule(page, 10, 'Et voilà');
  await expect(link(page, '3 messages programmés')).toBeVisible();
  await expect(messages(page)).toHaveCount(1);
  await expect(messages(otherPage)).toHaveCount(4, { timeout: 15_000 });
  await expect(messages(otherPage).last()).toContainText('Et voilà');
  await expect(messages(page)).toHaveCount(4);
});

test('a photo still leaving says when it will arrive', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  let release!: () => void;
  const released = new Promise<void>((resolve) => (release = resolve));
  await page.route('**/v1/files/**', async (route) => {
    await released;
    await route.continue();
  });
  await choose(page, ['un.jpg']);
  await openSchedule(page, 'La plage');
  await button(page, 'Demain à 8:00').click();
  await button(page, 'Programmer pour demain à 8:00').click();
  await expect(messages(page)).toContainText('Partira demain à 8:00');
  await expect(messages(page).getByRole('button', { name: 'Annuler' })).toBeVisible();
  release();
  await expect(link(page, '1 message programmé')).toBeVisible();
  await expect(messages(page)).toHaveCount(0);
});

test('scheduled offline, leaves when the network is back', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await page.route(SERVER, (route) => route.abort());
  await schedule(page, 3, 'depuis le train');
  await tomorrow(page, 'pour demain');
  await link(page, '2 messages programmés').click();
  await expect(items(page)).toHaveCount(2);
  await expect(item(page, 'demain')).toContainText('Sera programmé au retour du réseau.');
  await item(page, 'demain').getByRole('button', { name: 'Envoyer maintenant' }).click();
  await expect(page.getByRole('alert')).toContainText('Pas de connexion au serveur.');
  await page.waitForTimeout(3_000);
  await expect(messages(otherPage)).toHaveCount(0);

  await page.unroute(SERVER);
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(messages(otherPage)).toHaveText(/depuis le train/, { timeout: 10_000 });
  await expect(items(page)).toHaveCount(1);
  await expect(item(page, 'demain')).not.toContainText('au retour du réseau');
});

test('no longer friends at the hour', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await schedule(page, 12, 'trop tard');
  await link(otherPage, 'Fiche').click();
  await button(otherPage, 'Retirer Léa').click();
  await otherPage.getByRole('dialog').getByRole('button', { name: 'Retirer' }).click();
  await expect(page.getByText("Vous n'êtes plus amis.")).toBeVisible();
  await link(page, '1 message programmé').click();
  await expect(items(page)).toContainText("N'est pas parti : vous n'étiez plus amis.", {
    timeout: 20_000,
  });
  await expect(items(page).getByRole('button')).toHaveText(['Supprimer']);
  await button(page, 'Supprimer').click();
  await page.getByRole('dialog').getByRole('button', { name: 'Supprimer' }).click();
  await expect(page.getByText('Aucun message programmé.')).toBeVisible();
});

test('a hundred at most', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await tomorrow(page, 'le premier');
  await expect(link(page, '1 message programmé')).toBeVisible();
  // Le serveur en annonce autant que permis.
  await page.route('**/v1/changes?*', async (route) => {
    const response = await route.fetch();
    const body = (await response.text()).replace(/"scheduled":1\b/, '"scheduled":99');
    await route.fulfill({ response, body });
  });
  await page.reload();
  await expect(link(page, '99 messages programmés')).toBeVisible();
  await choose(page, ['un.jpg', 'deux.jpg']);
  await openSchedule(page);
  await confirm(page).click();
  await expect(page.getByRole('alert')).toHaveText(
    'Tu peux programmer 100 messages à la fois, pas plus.',
  );
  await page.keyboard.press('Escape');
  await expect(page.getByRole('list', { name: 'À envoyer' }).getByRole('listitem')).toHaveCount(2);
});

test('usable at 360 px, with keyboard only and a screen reader', async ({ page, otherPage }) => {
  await page.setViewportSize({ width: 360, height: 640 });
  await meet(page, otherPage);
  await field(page, 'Ton message').fill('au clavier');
  await page.keyboard.press('Shift+Tab');
  await page.keyboard.press('Enter');
  await tabTo(button(page, 'Programmer'));
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toBeInViewport({ ratio: 1 });
  await fits(page);
  // La première proposition a le clavier.
  await expect(dialog(page).getByRole('button', { pressed: true })).toBeFocused();
  await tabTo(button(page, 'Demain à 8:00'));
  await page.keyboard.press('Enter');
  await expect(button(page, 'Demain à 8:00')).toHaveAttribute('aria-pressed', 'true');
  await tabTo(confirm(page));
  await page.keyboard.press('Enter');
  await expect(field(page, 'Ton message')).toBeFocused();

  const long = 'très-long-mot-'.repeat(20);
  await tomorrow(page, long);
  await tabTo(link(page, '2 messages programmés'));
  await page.keyboard.press('Enter');
  await expect(heading(page, 'Messages programmés')).toBeFocused();
  await expect(items(page)).toHaveCount(2);
  await fits(page);
  const send = item(page, 'au clavier').getByRole('button', { name: 'Envoyer maintenant' });
  await expect(send).toHaveAccessibleDescription(/au clavier/);
  await tabTo(send);
  await page.keyboard.press('Enter');
  await expect(items(page)).toHaveCount(1);
  // Le bouton est parti avec le message : le clavier reste dans la liste.
  await expect(planned(page)).toBeFocused();
  await expect(messages(otherPage)).toHaveText(/au clavier/, SOON);
});
