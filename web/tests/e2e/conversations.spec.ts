import { expect, test, type Locator, type Page } from './site.ts';
import {
  PASSWORD,
  atHome,
  befriend,
  button,
  createLink,
  field,
  fits,
  heading,
  join,
  link,
  log,
  logIn,
  meet,
  openAccount,
  say,
  tabTo,
} from './steps.ts';

const SERVER = '**/v1/**';
const WAITING = 'Partira dès que la connexion revient';

const row = (page: Page, name: string) => page.getByRole('listitem').filter({ hasText: name });
const top = async (message: Locator) => (await message.boundingBox())!.y;

async function cut(page: Page): Promise<void> {
  await page.route(SERVER, (route) => route.abort());
}

async function restore(page: Page): Promise<void> {
  await page.unroute(SERVER);
  await page.evaluate(() => dispatchEvent(new Event('online')));
}

/** Occupe le disque de l'app : rien ne s'enregistre avant d'appeler ce qui est rendu. */
async function busyDisk(page: Page): Promise<() => Promise<void>> {
  await page.evaluate(
    () =>
      new Promise<void>((busy) => {
        const opening = indexedDB.open('messagerie');
        opening.onsuccess = () => {
          const store = opening.result.transaction('device', 'readwrite').objectStore('device');
          const occupy = () => {
            if ('free' in window) opening.result.close();
            else store.count().onsuccess = occupy;
            busy();
          };
          occupy();
        };
      }),
  );
  return () => page.evaluate(() => void Object.assign(window, { free: true }));
}

/** `count` messages, le dernier étant « message {count} ». */
async function sayMany(page: Page, other: Page, count: number): Promise<void> {
  for (let i = 1; i <= count; i++) await say(page, `message ${i}`);
  await expect(log(other).getByText(`message ${count}`, { exact: true })).toBeVisible();
}

test('two people talk live', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await expect(page.getByText('Vous êtes amis. Écris le premier message.')).toBeVisible();
  await say(page, 'coucou');
  await expect(field(page, 'Ton message')).toHaveValue('');
  await expect(log(otherPage).getByText('coucou')).toBeVisible({ timeout: 3_000 });
  await expect(page.getByText('Vous êtes amis.')).toBeHidden();
  await say(otherPage, 'Ça va ?');
  await expect(log(page).getByText('Ça va ?')).toBeVisible({ timeout: 3_000 });
  await expect(log(page).getByText('coucou')).toHaveCount(1);
  await expect(log(page).getByText("Aujourd'hui")).toBeVisible();
  await expect(log(page).getByText(/^\d\d:\d\d$/).first()).toBeVisible();
  await expect(page.getByText(WAITING)).toBeHidden();

  await page.reload();
  await expect(log(page).getByText(/coucou|Ça va/)).toHaveText(['coucou', 'Ça va ?']);
  await say(page, 'très bien');
  await page.goto('/');
  await expect(row(page, 'Zoé')).toContainText('Toi : très bien');
});

test('a conversation opens on the last message, older ones on demand', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await sayMany(page, otherPage, 60);
  // L'enveloppe se referme aussitôt : les hauteurs ne bougent plus.
  await otherPage.emulateMedia({ reducedMotion: 'reduce' });
  await otherPage.reload();
  const message = (count: number) => log(otherPage).getByText(`message ${count}`, { exact: true });
  await expect(message(60)).toBeInViewport();
  await expect(message(1)).toHaveCount(0);

  const older = button(otherPage, 'Messages plus anciens');
  await older.scrollIntoViewIfNeeded();
  const first = log(otherPage).getByText(/^message \d+$/).first();
  const known = log(otherPage).getByText((await first.innerText()).trim(), { exact: true });
  const before = await top(known);
  await older.click();
  await expect(message(1)).toHaveCount(1);
  expect(Math.abs((await top(known)) - before)).toBeLessThan(2);
  await expect(older).toBeHidden();
  await expect(log(otherPage).getByText(/^message \d+$/)).toHaveCount(60);
  // Écrits d'affilée : une seule heure pour tous.
  await expect(log(otherPage).getByText(/^\d\d:\d\d$/)).toHaveCount(1);
});

test('waiting and refused messages look different', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(page, 'avant');
  await expect(log(otherPage).getByText('avant')).toBeVisible();
  await cut(page);
  await say(page, 'dans le tunnel');
  await expect(log(page).getByText('dans le tunnel')).toBeVisible();
  await expect(log(page).getByText(WAITING)).toBeVisible();
  await expect(page.getByText('Pas de connexion', { exact: true }).first()).toBeVisible();
  await restore(page);
  await expect(log(otherPage).getByText('dans le tunnel')).toBeVisible();
  await expect(log(page).getByText(WAITING)).toBeHidden();
  await expect(page.getByText('Pas de connexion', { exact: true })).toHaveCount(0);

  await cut(page);
  await link(otherPage, 'Fiche').click();
  await button(otherPage, 'Retirer Léa').click();
  await otherPage.getByRole('dialog').getByRole('button', { name: 'Retirer' }).click();
  await atHome(otherPage);
  await say(page, 'trop tard');
  await say(page, 'vraiment');
  await restore(page);
  await expect(log(page).getByText("Pas envoyé : vous n'êtes plus amis.")).toHaveCount(2);
  await button(page, 'Effacer').first().click();
  await expect(log(page).getByText('trop tard')).toHaveCount(0);
  await expect(log(page).getByText('vraiment')).toBeVisible();
  await page.goto('/');
  await expect(row(page, 'Zoé')).toContainText('Message pas envoyé');
});

test('nothing is promised before it is saved', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(page, 'avant');
  await expect(log(otherPage).getByText('avant')).toBeVisible();
  const free = await busyDisk(page);
  await say(page, 'doucement');
  await expect(log(page).getByText('doucement')).toBeVisible();
  await expect(log(page).getByText('Enregistrement…')).toBeVisible();
  await expect(log(page).getByText(WAITING)).toHaveCount(0);
  await free();
  await expect(log(otherPage).getByText('doucement')).toBeVisible();
  await expect(log(page).getByText('Enregistrement…')).toHaveCount(0);
  await expect(log(page).getByText('doucement')).toHaveCount(1);
});

test('unread messages are counted, in the list and in the tab title', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await page.goto('/');
  await atHome(page);
  await expect(page).toHaveTitle('Messagerie');
  await say(otherPage, 'un');
  await say(otherPage, 'deux');
  await expect(row(page, 'Zoé').getByText('2 messages non lus')).toBeVisible();
  await expect(row(page, 'Zoé')).toContainText('deux');
  await expect(page).toHaveTitle('(2) Messagerie');

  await row(page, 'Zoé').getByRole('link').click();
  await expect(log(page).getByText('deux')).toBeVisible();
  await expect(page).toHaveTitle('Messagerie');
  await expect(page.getByText('messages non lus')).toHaveCount(0);

  // Affichée, mais dans un onglet que personne ne regarde.
  const look = (state: DocumentVisibilityState) =>
    page.evaluate((state) => {
      Object.defineProperty(document, 'visibilityState', { value: state, configurable: true });
      document.dispatchEvent(new Event('visibilitychange'));
    }, state);
  await look('hidden');
  await say(otherPage, 'trois');
  await expect(log(page).getByText('trois')).toHaveCount(1);
  await expect(page).toHaveTitle('(1) Messagerie');
  await say(otherPage, 'quatre');
  await expect(page).toHaveTitle('(2) Messagerie');
  await look('visible');
  await expect(page).toHaveTitle('Messagerie');
});

test('what was read on screen stays read', async ({ page, otherPage, thirdPage }) => {
  await meet(page, otherPage);
  await join(thirdPage, 'Max');
  await page.goto('/');
  await befriend(page, thirdPage);
  await expect(heading(page, 'Max')).toBeVisible();
  // Au réveil, l'app peut commencer par l'une ou l'autre des deux discussions.
  for (const [open, other, written] of [['Zoé', 'Max', 'un'], ['Max', 'Zoé', 'deux']] as const) {
    await page.goto('/');
    await row(page, open).getByRole('link').click();
    await expect(heading(page, open)).toBeVisible();
    await cut(page);
    for (const friend of [otherPage, thirdPage]) {
      await say(friend, written);
      await expect(log(friend).getByText(written)).toBeVisible();
    }
    await expect(page.getByText('Pas de connexion', { exact: true }).first()).toBeVisible();
    await restore(page);
    await expect(log(page).getByText(written)).toBeVisible();
    await expect(page).toHaveTitle(/^\(1\)/);

    await page.goto('/');
    await expect(row(page, other).getByText('1 message non lu')).toBeVisible();
    await expect(page.getByText('1 message non lu')).toHaveCount(1);
    await row(page, other).getByRole('link').click();
    await expect(page).toHaveTitle('Messagerie');
  }
});

test('two friends with the same name can be told apart', async ({ page, otherPage, thirdPage }) => {
  await meet(page, otherPage, ['Léa', 'Marie']);
  await expect(page.getByText(/^[2-9A-Z]{4}-[2-9A-Z]{4}$/)).toHaveCount(0);
  const { id } = await join(thirdPage, 'Marie');
  await page.goto('/');
  await befriend(page, thirdPage);
  await expect(page.locator('header').getByText(id)).toBeVisible();
  await page.goto('/');
  await expect(row(page, 'Marie')).toHaveCount(2);
  await expect(row(page, 'Marie').getByText(/^[2-9A-Z]{4}-[2-9A-Z]{4}$/)).toHaveCount(2);
  await expect(row(page, id)).toHaveCount(1);
});

test('Enter sends, Shift+Enter starts a new line', async ({ page, otherPage, browser, baseURL }) => {
  await join(otherPage, 'Zoé');
  const { id } = await join(page, 'Léa');
  await befriend(page, otherPage);
  const message = field(page, 'Ton message');
  await message.pressSequentially('un');
  await page.keyboard.press('Shift+Enter');
  await message.pressSequentially('deux');
  await expect(message).toHaveValue('un\ndeux');
  // Entrée valide d'abord un caractère en cours de composition.
  await message.dispatchEvent('keydown', { key: 'Enter', isComposing: true });
  await expect(message).toHaveValue('un\ndeux');
  await page.keyboard.press('Enter');
  await expect(message).toHaveValue('');
  await page.keyboard.press('Enter');
  await expect(log(otherPage).getByText('un')).toHaveText('un\ndeux', { useInnerText: true });
  await expect(log(otherPage).getByText('un')).toHaveCount(1);

  // Sur un téléphone, la touche Entrée du clavier va à la ligne.
  const phone = await browser.newContext({
    baseURL,
    extraHTTPHeaders: { 'x-forwarded-for': '198.51.100.7' },
    viewport: { width: 390, height: 740 },
    hasTouch: true,
    isMobile: true,
  });
  const mobile = await phone.newPage();
  await logIn(mobile, id, PASSWORD);
  await row(mobile, 'Zoé').getByRole('link').tap();
  await field(mobile, 'Ton message').tap();
  await mobile.keyboard.type('trois');
  await mobile.keyboard.press('Enter');
  await mobile.keyboard.type('quatre');
  await expect(field(mobile, 'Ton message')).toHaveValue('trois\nquatre');
  await button(mobile, 'Envoyer').tap();
  await expect(log(otherPage).getByText('trois')).toBeVisible();
  // Le clavier reste ouvert pour la suite.
  await expect(field(mobile, 'Ton message')).toBeFocused();
  await phone.close();
});

test('text appears exactly as written', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await otherPage.setViewportSize({ width: 360, height: 740 });
  const written = '<b>gras</b> & « demain »\n\n  deux   espaces 👨‍👩‍👧';
  await say(page, written);
  const shown = log(otherPage).getByText('<b>gras</b>');
  await expect(shown).toBeVisible();
  expect(await shown.evaluate((element) => (element as HTMLElement).innerText)).toBe(written);
  const address = `https://exemple.fr/${'a'.repeat(300)}`;
  await say(page, address);
  await expect(log(otherPage).getByText(address)).toBeVisible();
  await fits(otherPage);
  await otherPage.goto('/');
  await expect(row(otherPage, 'Léa')).toContainText('https://exemple.fr/');
  await fits(otherPage);
});

test('reading older messages is not interrupted', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await sayMany(page, otherPage, 40);
  const read = log(otherPage).getByText('message 5', { exact: true });
  await read.scrollIntoViewIfNeeded();
  await expect(button(otherPage, 'Revenir en bas')).toBeVisible();
  const before = await top(read);
  await say(page, 'du nouveau\nsur\nplusieurs\nlignes');
  const arrived = button(otherPage, 'Nouveau message');
  await expect(arrived).toBeVisible();
  expect(Math.abs((await top(read)) - before)).toBeLessThan(2);
  await arrived.click();
  await expect(log(otherPage).getByText('du nouveau')).toBeInViewport();
  await expect(arrived).toBeHidden();
  await expect(button(otherPage, 'Revenir en bas')).toBeHidden();

  // En bas, le message suivant se montre tout seul ; et le sien, toujours.
  await say(page, 'encore');
  await expect(log(otherPage).getByText('encore')).toBeInViewport();
  await read.scrollIntoViewIfNeeded();
  await say(otherPage, 'je réponds');
  await expect(log(otherPage).getByText('je réponds')).toBeInViewport();
});

test('a removed friend sees why writing is impossible', async ({ page, otherPage, thirdPage }) => {
  await meet(page, otherPage);
  await say(otherPage, 'à bientôt');
  await expect(log(page).getByText('à bientôt')).toBeVisible();
  await link(otherPage, 'Fiche').click();
  await button(otherPage, 'Retirer Léa').click();
  await otherPage.getByRole('dialog').getByRole('button', { name: 'Retirer' }).click();
  await expect(page.getByText("Vous n'êtes plus amis. Tu peux relire la discussion, mais plus y écrire.")).toBeVisible();
  await expect(field(page, 'Ton message')).toHaveCount(0);
  await expect(log(page).getByText('à bientôt')).toBeVisible();

  await join(thirdPage, 'Max');
  await page.goto('/');
  await befriend(page, thirdPage);
  await expect(heading(page, 'Max')).toBeVisible();
  await thirdPage.goto('/#compte/supprimer');
  await field(thirdPage, 'Mot de passe').fill(PASSWORD);
  await button(thirdPage, 'Supprimer mon compte').click();
  await expect(page.getByText("Ce compte n'existe plus. Tu peux relire la discussion, mais plus y écrire.")).toBeVisible();
  await page.reload();
  await expect(page.getByText("Ce compte n'existe plus.")).toBeVisible();
});

test('nothing written is lost', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const message = field(page, 'Ton message');
  await message.fill('un début');
  await link(page, 'Fiche').click();
  await expect(field(page, 'Surnom')).toBeVisible();
  await page.goBack();
  await expect(message).toHaveValue('un début');

  await say(page, 'é'.repeat(4_001));
  await expect(page.getByText('Un message fait de 1 à 4 000 caractères.')).toBeVisible();
  await expect(message).toHaveValue('é'.repeat(4_001));
  await expect(log(page).getByText('ééé')).toHaveCount(0);
  await say(page, 'plus court');
  await expect(log(otherPage).getByText('plus court')).toBeVisible();
  await expect(page.getByText('Un message fait de')).toBeHidden();
});

test('what was being written goes away with the account', async ({ page, otherPage, thirdPage }) => {
  await join(otherPage, 'Zoé');
  const { id } = await join(page, 'Léa');
  await befriend(page, otherPage);
  const message = field(page, 'Ton message');
  await message.fill('un secret');

  // Le téléphone perdu, déconnecté depuis un autre appareil.
  await logIn(thirdPage, id, PASSWORD);
  await openAccount(thirdPage);
  await button(thirdPage, 'Déconnecter').click();
  await expect(page.getByText('Cet appareil a été déconnecté.')).toBeVisible();
  await field(page, 'Ton ID').fill(id);
  await field(page, 'Mot de passe').fill(PASSWORD);
  await button(page, 'Se connecter').click();
  await row(page, 'Zoé').getByRole('link').click();
  await expect(message).toHaveValue('');
});

test('a conversation that cannot be read can be tried again', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(otherPage, 'coucou');
  await expect(log(page).getByText('coucou')).toBeVisible();
  await page.goto('/');
  await page.route('**/messages*', (route) => route.abort());
  await row(page, 'Zoé').getByRole('link').click();
  await expect(page.getByRole('alert')).toContainText('Pas de connexion au serveur.');
  await page.unroute('**/messages*');
  await button(page, 'Réessayer').click();
  await expect(log(page).getByText('coucou')).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('a conversation opened without network fills in by itself', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(otherPage, 'coucou');
  await expect(log(page).getByText('coucou')).toBeVisible();
  await page.goto('/');
  await atHome(page);
  await cut(page);
  await row(page, 'Zoé').getByRole('link').click();
  await expect(page.getByRole('alert')).toContainText('Pas de connexion au serveur.');
  await expect(page.getByText('Pas de connexion', { exact: true }).first()).toBeVisible();
  await restore(page);
  await expect(log(page).getByText('coucou')).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('a long absence leaves no hole', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await say(otherPage, 'avant');
  await expect(log(page).getByText('avant')).toBeVisible();
  await cut(page);
  await say(page, 'dans le tunnel');
  await expect(log(page).getByText(WAITING)).toBeVisible();
  for (let i = 1; i <= 60; i++) await say(otherPage, `message ${i}`);
  await expect(log(otherPage).getByText(WAITING)).toHaveCount(0);
  await restore(page);
  const message = (count: number) => log(page).getByText(`message ${count}`, { exact: true });
  await expect(message(60)).toBeVisible();
  // Tout ce qui est affiché se suit.
  const shown = await log(page).getByText(/^message \d+$/).allInnerTexts();
  const numbers = shown.map((text) => Number(text.replace('message ', '')));
  expect(numbers).toEqual(numbers.map((_, index) => numbers[0]! + index));
});

test('usable at 360 px, with keyboard only and a screen reader', async ({ page, otherPage }) => {
  const longName = 'W'.repeat(40);
  await page.setViewportSize({ width: 360, height: 640 });
  await meet(page, otherPage, ['Léa', longName]);
  await expect(field(page, 'Ton message')).toBeFocused();
  await fits(page);
  await page.keyboard.type('bonjour');
  await tabTo(button(page, 'Envoyer'));
  await page.keyboard.press('Enter');
  await expect(log(otherPage).getByText('bonjour')).toBeVisible();
  await expect(log(page)).toHaveAccessibleName('Messages');
  await expect(log(page)).toHaveAttribute('aria-live', 'polite');
  await sayMany(otherPage, page, 20);
  await expect(log(page).getByText(`${longName} :`).first()).toBeAttached();
  await fits(page);

  // Le champ reste à l'écran, et la page elle-même ne défile pas.
  await expect(field(page, 'Ton message')).toBeInViewport({ ratio: 1 });
  expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBe(640);
  await tabTo(log(page));
  await page.keyboard.press('Home');
  await expect(log(page).getByText('bonjour')).toBeInViewport();
  await tabTo(button(page, 'Revenir en bas'));
  await page.keyboard.press('Enter');
  await expect(log(page).getByText('message 20')).toBeInViewport();
  await tabTo(link(page, 'Retour'));
  await page.keyboard.press('Enter');
  await atHome(page);
  await fits(page);
});

test('the list stays beside the conversation on a wide screen', async ({ page, otherPage, thirdPage }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await meet(page, otherPage);
  await join(thirdPage, 'Max');
  await thirdPage.goto(await createLink(page));
  await button(thirdPage, 'Accepter').click();
  await expect(heading(page, 'Max')).toBeVisible();
  await expect(link(page, 'Retour')).toBeHidden();
  await expect(row(page, 'Max').getByRole('link')).toHaveAttribute('aria-current', 'page');
  await row(page, 'Zoé').getByRole('link').click();
  await expect(heading(page, 'Zoé')).toBeVisible();
  await say(otherPage, 'coucou');
  await expect(log(page).getByText('coucou')).toBeVisible();
  await expect(row(page, 'Zoé')).toContainText('coucou');
  await fits(page);
});
