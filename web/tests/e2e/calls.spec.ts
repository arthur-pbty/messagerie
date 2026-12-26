import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join as inside } from 'node:path';
import { fileURLToPath } from 'node:url';
import { freeAddress, startServer } from '../server.ts';
import { calling, hears, open, received, ringing, talk, timer, watch } from './calls.ts';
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
  menu,
  message,
  messages,
  openAccount,
  openMenu,
  say,
  tabTo,
} from './steps.ts';

test.beforeEach(async ({ page, otherPage, thirdPage }) => {
  for (const one of [page, otherPage, thirdPage]) {
    await one.context().grantPermissions(['microphone', 'camera']);
    await watch(one.context());
  }
});

test('call a friend, talk, hang up', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await button(lea, 'Appeler').click();
  await expect(calling(lea, 'Zoé')).toContainText('Appel…');
  await expect(ringing(zoe)).toContainText("Léa t'appelle");
  await expect(zoe).toHaveTitle(/^Appel entrant - /);
  expect(await open(zoe)).toBe(0);
  await button(zoe, 'Répondre').click();
  await expect(timer(lea)).toHaveText('0:02');
  await Promise.all([hears(lea), hears(zoe)]);
  expect([await open(lea), await open(zoe)]).toEqual([1, 1]);
  await expect(zoe).not.toHaveTitle(/Appel entrant/);

  await button(zoe, 'Raccrocher').click();
  await expect(calling(lea, 'Zoé')).toContainText('Appel terminé');
  expect([await open(lea), await open(zoe)]).toEqual([0, 0]);
  await button(lea, 'Fermer').click();
  await expect(calling(lea, 'Zoé')).toHaveCount(0);
  await expect(button(lea, 'Appeler')).toBeFocused();
  for (const page of [lea, zoe]) {
    await expect(messages(page)).toHaveCount(1);
    await expect(messages(page)).toContainText(/Appel, \d+\ss/);
    // Il se ferme tout seul.
    await expect(page.getByRole('dialog')).toHaveCount(0);
  }
  await lea.reload();
  await expect(messages(lea)).toContainText(/Appel, \d+\ss/);

  // On peut l'effacer, mais ni le citer ni le modifier.
  await messages(lea).hover();
  await messages(lea).getByRole('button', { name: 'Actions' }).click();
  await expect(menu(lea).getByRole('button')).toHaveText(['Supprimer']);
  await menu(lea).getByRole('button', { name: 'Supprimer' }).click();
  await menu(lea).getByRole('button', { name: 'Pour tous' }).click();
  await expect(messages(zoe)).toContainText('Message supprimé');
});

test('decline and miss', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await link(zoe, 'Fiche').click();
  await button(lea, 'Appeler').click();
  await button(zoe, 'Refuser').click();
  // L'appelant n'apprend pas qu'on a refusé.
  await expect(calling(lea, 'Zoé')).toContainText('Pas de réponse');
  await expect(messages(lea)).toContainText('Pas de réponse');
  expect(await open(lea)).toBe(0);
  await expect(calling(lea, 'Zoé')).toHaveCount(0);

  await button(lea, 'Visio').click();
  await expect(ringing(zoe)).toBeVisible();
  await button(lea, 'Raccrocher').click();
  await expect(ringing(zoe)).toHaveCount(0);
  await expect(zoe).toHaveTitle(/^\(2\)/);
  await link(zoe, 'Retour').click();
  await expect(messages(zoe)).toHaveText([/Appel refusé/, /Visio manquée/]);
  await messages(zoe).last().getByRole('button', { name: 'Rappeler' }).click();
  await expect(ringing(lea)).toContainText("Zoé t'appelle en visio");
  await button(lea, 'Répondre').click();
  await expect(timer(zoe)).toBeVisible();
  await button(lea, 'Raccrocher').click();
  await expect(messages(zoe).last()).toContainText(/Visio, \d+\ss/);
});

test('a call rings on every screen of the app', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await say(lea, 'coucou');
  await expect(message(zoe, 'coucou')).toBeVisible();
  const ringOnce = async () => {
    await button(lea, 'Appeler').click();
    await expect(ringing(zoe)).toBeVisible();
    await button(zoe, 'Refuser').click();
    await expect(ringing(zoe)).toHaveCount(0);
    await button(lea, 'Fermer').click();
  };
  for (const route of ['#compte', '#ajouter', '#compte/code', '']) {
    await zoe.evaluate((route) => void (location.hash = route), route);
    await ringOnce();
  }
  // Même derrière une boîte ouverte.
  await zoe.getByRole('link', { name: /Léa/ }).click();
  await openMenu(zoe, 'coucou');
  await ringOnce();
  await zoe.keyboard.press('Escape');
  await expect(menu(zoe)).toHaveCount(0);

  // Ce que la personne écrit ne répond pas à sa place.
  await field(zoe, 'Ton message').focus();
  await button(lea, 'Appeler').click();
  await expect(ringing(zoe)).toBeVisible();
  await zoe.keyboard.type('un mot ');
  await expect(field(zoe, 'Ton message')).toHaveValue('un mot ');
  await expect(ringing(zoe)).toBeVisible();
});

test('answering from an open menu leaves the keyboard working', async ({
  page: lea,
  otherPage: zoe,
}) => {
  await meet(lea, zoe);
  await say(lea, 'coucou');
  await openMenu(zoe, 'coucou');
  await button(lea, 'Appeler').click();
  // Le menu a aussi un bouton « Répondre ».
  await ringing(zoe).getByRole('button', { name: 'Répondre' }).click();
  await expect(timer(zoe)).toBeVisible();
  await button(zoe, 'Raccrocher').click();
  await button(zoe, 'Fermer').click();
  await zoe.keyboard.press('Escape');
  await expect(menu(zoe)).toHaveCount(0);
  await field(zoe, 'Ton message').focus();
  await zoe.keyboard.type('un mot');
  await expect(field(zoe, 'Ton message')).toHaveValue('un mot');
});

test('mute is shown to the friend', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await talk(lea, zoe);
  await button(lea, 'Couper le micro').click();
  await expect(calling(zoe, 'Léa')).toContainText('Léa a coupé son micro');
  const before = await received(zoe, 'audio');
  await zoe.waitForTimeout(600);
  expect((await received(zoe, 'audio')) - before).toBeLessThan(200);
  await button(lea, 'Rallumer le micro').click();
  await expect(calling(zoe, 'Léa')).not.toContainText('a coupé son micro');
  await hears(zoe);
});

test('a refused microphone says what to do', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await lea.context().clearPermissions();
  await button(lea, 'Appeler').click();
  await expect(calling(lea, 'Zoé').getByRole('alert')).toContainText("L'app n'a pas accès au micro.");
  await lea.waitForTimeout(500);
  await expect(ringing(zoe)).toHaveCount(0);
  await button(lea, 'Fermer').click();
  await expect(messages(lea)).toHaveCount(0);

  // Chez l'appelé, ça sonne encore.
  await button(zoe, 'Appeler').click();
  await button(lea, 'Répondre').click();
  await expect(ringing(lea)).toContainText("L'app n'a pas accès au micro.");
  await lea.context().grantPermissions(['microphone']);
  await button(lea, 'Répondre').click();
  await expect(timer(lea)).toBeVisible();
});

test('calling is impossible once no longer friends', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await talk(lea, zoe);
  await button(zoe, 'Raccrocher').click();
  await link(zoe, 'Fiche').click();
  await button(zoe, 'Retirer Léa').click();
  await zoe.getByRole('dialog').getByRole('button', { name: 'Retirer', exact: true }).click();
  await expect(lea.getByText("Vous n'êtes plus amis.")).toBeVisible();
  await expect(button(lea, 'Appeler')).toHaveCount(0);
  await expect(button(lea, 'Visio')).toHaveCount(0);
});

test('a voice message being recorded is kept', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await button(zoe, 'Message vocal').click();
  await expect(timer(zoe)).toHaveText('0:01');
  await button(lea, 'Appeler').click();
  await button(zoe, 'Répondre').click();
  await expect(timer(lea)).toBeVisible();
  await button(zoe, 'Raccrocher').click();
  await button(zoe, 'Fermer').click();
  await expect(zoe.getByRole('list', { name: 'À envoyer' })).toContainText('vocal');
  expect(await open(zoe)).toBe(0);
  await button(zoe, 'Envoyer').click();
  await expect(messages(lea).last().getByRole('button', { name: 'Écouter' })).toBeVisible();
});

const picture = (page: Page, name: string) =>
  page.getByLabel(name).evaluate((video) => (video as HTMLVideoElement).videoWidth);

test('a video call shows both people', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await button(lea, 'Visio').click();
  await expect(lea.getByLabel('Ton image')).toBeVisible();
  await expect(ringing(zoe)).toContainText("Léa t'appelle en visio");
  await button(zoe, 'Répondre').click();
  await expect.poll(() => picture(lea, 'Image de Zoé')).toBeGreaterThan(0);
  await expect.poll(() => picture(zoe, 'Image de Léa')).toBeGreaterThan(0);
  await Promise.all([hears(lea), hears(zoe), hears(lea, 'video'), hears(zoe, 'video')]);
  expect([await open(lea), await open(zoe)]).toEqual([2, 2]);
  await button(lea, 'Raccrocher').click();
  await expect(messages(zoe)).toContainText(/Visio, \d+\ss/);
  expect([await open(lea), await open(zoe)]).toEqual([0, 0]);
});

test('the camera turns on during an audio call, and off again', async ({
  page: lea,
  otherPage: zoe,
}) => {
  await meet(lea, zoe);
  await talk(lea, zoe);
  await button(zoe, 'Allumer la caméra').click();
  await expect.poll(() => picture(lea, 'Image de Zoé')).toBeGreaterThan(0);
  expect(await open(zoe)).toBe(2);
  await button(zoe, 'Éteindre la caméra').click();
  await expect(lea.getByLabel('Image de Zoé')).toHaveCount(0);
  await expect(zoe.getByLabel('Ton image')).toHaveCount(0);
  expect(await open(zoe)).toBe(1);
  await hears(lea);
});

test('switch between two cameras', async ({ page: lea, otherPage: zoe }) => {
  await lea.addInitScript(() => {
    const devices = navigator.mediaDevices;
    const camera = { kind: 'videoinput', deviceId: '', label: '', groupId: '' } as MediaDeviceInfo;
    devices.enumerateDevices = async () => [camera, camera];
  });
  await meet(lea, zoe);
  await talk(lea, zoe, 'Visio');
  await expect(button(zoe, 'Changer de caméra')).toHaveCount(0);
  await button(lea, 'Changer de caméra').click();
  await expect(button(lea, 'Changer de caméra')).toBeVisible();
  await expect.poll(() => open(lea)).toBe(2);
  await hears(zoe, 'video');
});

test('answer without a camera', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await button(lea, 'Visio').click();
  await button(zoe, 'Répondre sans caméra').click();
  await expect.poll(() => picture(zoe, 'Image de Léa')).toBeGreaterThan(0);
  expect(await open(zoe)).toBe(1);
  await expect(lea.getByLabel('Image de Zoé')).toHaveCount(0);
});

test('a refused camera leaves the call going', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await zoe.context().clearPermissions();
  await zoe.context().grantPermissions(['microphone']);
  await button(lea, 'Visio').click();
  await button(zoe, 'Répondre').click();
  await expect(timer(zoe)).toBeVisible();
  await expect(calling(zoe, 'Léa').getByRole('alert')).toContainText("L'app n'a pas accès à la caméra");
  await Promise.all([hears(lea), hears(zoe)]);
});

test('write a message during a call', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await link(zoe, 'Fiche').click();
  await talk(lea, zoe);
  await link(zoe, 'Revenir à la discussion').click();
  await expect(heading(zoe, 'Léa')).toBeVisible();
  await say(zoe, "je t'entends mal");
  await expect(message(lea, "je t'entends mal")).toHaveCount(1);
  const bar = zoe.getByRole('region', { name: 'Appel avec Léa' });
  await expect(bar).toContainText(/\d:\d\d/);
  await hears(zoe);
  await bar.getByRole('button', { name: 'Revenir' }).click();
  await expect(calling(zoe, 'Léa')).toBeVisible();
  await zoe.keyboard.press('Escape');
  await expect(calling(zoe, 'Léa')).toHaveCount(0);
  await bar.getByRole('button', { name: 'Raccrocher' }).click();
  await expect(calling(lea, 'Zoé')).toContainText('Appel terminé');
  await expect(bar).toHaveCount(0);
});

test('a message that comes under the call is not read yet', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await talk(lea, zoe);
  await lea.keyboard.press('Escape');
  await say(lea, 'tu me vois ?');
  await expect(message(lea, 'tu me vois ?')).toBeVisible();
  const read = message(lea, 'tu me vois ?').getByText('Lu', { exact: true });
  await expect(message(zoe, 'tu me vois ?')).toHaveCount(1);
  await lea.waitForTimeout(1_500);
  await expect(read).toHaveCount(0);
  await zoe.keyboard.press('Escape');
  await expect(read).toBeVisible();
});

test('usable at 360 px, with keyboard only and a screen reader', async ({
  page: lea,
  otherPage: zoe,
}) => {
  for (const page of [lea, zoe]) await page.setViewportSize({ width: 360, height: 640 });
  await meet(lea, zoe, ['Léa', 'Zoé-Marguerite de Montmorency-Laval']);
  await fits(lea);
  await log(lea).focus();
  await button(lea, 'Visio').focus();
  await lea.keyboard.press('Enter');
  await expect(ringing(zoe)).toBeVisible();
  const inside = (page: Page) =>
    page.evaluate(() =>
      [...document.querySelectorAll('dialog[open] :is(button, a, p, h2, video)')]
        .filter((element) => element.checkVisibility())
        .filter((element) => {
          const { left, right, top, bottom } = element.getBoundingClientRect();
          return left < 0 || right > innerWidth || top < 0 || bottom > innerHeight;
        })
        .map((element) => element.outerHTML.slice(0, 100)),
    );
  expect(await inside(zoe)).toEqual([]);
  await button(zoe, 'Répondre').focus();
  await zoe.keyboard.press('Enter');
  await expect(timer(zoe)).toBeVisible();
  for (const [width, height] of [
    [360, 640],
    [640, 360],
  ] as const) {
    for (const page of [lea, zoe]) {
      await page.setViewportSize({ width, height });
      expect(await inside(page)).toEqual([]);
    }
  }
  await tabTo(button(zoe, 'Couper le micro'));
  await zoe.keyboard.press('Space');
  await expect(button(zoe, 'Rallumer le micro')).toBeFocused();
  await expect(calling(zoe, 'Léa').getByRole('status')).toBeAttached();
  await tabTo(button(zoe, 'Raccrocher'));
  await zoe.keyboard.press('Enter');
  await expect(calling(lea, 'Zoé-Marguerite de Montmorency-Laval')).toContainText('Appel terminé');
});

test('closing the page ends the call for the friend', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await talk(lea, zoe);
  const asked = zoe.waitForEvent('dialog');
  const closing = zoe.close({ runBeforeUnload: true });
  expect((await asked).type()).toBe('beforeunload');
  await (await asked).dismiss();
  await closing;
  await hears(lea);

  // Fermée pour de bon.
  await zoe.close();
  await expect(calling(lea, 'Zoé')).toContainText('Appel terminé', { timeout: 2_000 });
  expect(await open(lea)).toBe(0);
});

test('two devices ring, one answers, the other stops', async ({
  page: lea,
  otherPage: zoe,
  thirdPage: tablet,
}) => {
  await join(lea, 'Léa');
  const { id } = await join(zoe, 'Zoé');
  await befriend(lea, zoe);
  await expect(button(lea, 'Appeler')).toBeVisible();
  await logIn(tablet, id, PASSWORD);
  await atHome(tablet);
  await button(lea, 'Appeler').click();
  await expect(ringing(zoe)).toBeVisible();
  await button(tablet, 'Répondre').click();
  await expect(ringing(zoe)).toHaveCount(0);
  await expect(zoe.getByRole('dialog')).toHaveCount(0);
  await Promise.all([hears(lea), hears(tablet)]);
  await button(tablet, 'Raccrocher').click();
  await expect(calling(lea, 'Zoé')).toContainText('Appel terminé');
});

test('the call ends when the account moves to another tab', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await talk(lea, zoe);
  const tab = await zoe.context().newPage();
  await tab.goto('/');
  await button(tab, 'Utiliser cet onglet').click();
  await expect(calling(lea, 'Zoé')).toContainText('Appel terminé');
  await expect(zoe.getByRole('dialog')).toHaveCount(0);
  // L'appel fini ne sonne pas dans le nouvel onglet.
  await atHome(tab);
  await tab.waitForTimeout(1_000);
  await expect(ringing(tab)).toHaveCount(0);
  expect([await open(lea), await open(zoe)]).toEqual([0, 0]);
});

test('logging out ends the call', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await talk(lea, zoe);
  await link(zoe, 'Revenir à la discussion').click();
  await openAccount(zoe, 'Zoé');
  await button(zoe, 'Se déconnecter').click();
  await menu(zoe).getByRole('button', { name: 'Se déconnecter' }).click();
  await expect(calling(lea, 'Zoé')).toContainText('Appel terminé');
  expect([await open(lea), await open(zoe)]).toEqual([0, 0]);
});

test('the server restarts during a call', async ({ browser }) => {
  const address = await freeAddress();
  const data = await mkdtemp(inside(tmpdir(), 'appel-'));
  const start = () =>
    startServer(address, {
      MESSAGERIE_WEB_DIR: fileURLToPath(new URL('../../dist', import.meta.url)),
      MESSAGERIE_DATA: data,
    });
  let stop = await start();
  const contexts = await Promise.all(
    [0, 1].map(() => browser.newContext({ baseURL: `http://${address}` })),
  );
  try {
    for (const context of contexts) {
      await context.grantPermissions(['microphone']);
      await watch(context);
    }
    const [lea, zoe] = (await Promise.all(contexts.map((one) => one.newPage()))) as [Page, Page];
    await meet(lea, zoe);
    await talk(lea, zoe);
    await stop();
    await Promise.all([hears(lea), hears(zoe)]);
    // Raccrocher passe par la liaison : le serveur n'y est pour rien.
    await button(zoe, 'Raccrocher').click();
    await expect(calling(lea, 'Zoé')).toContainText('Appel terminé');
    expect([await open(lea), await open(zoe)]).toEqual([0, 0]);
    stop = await start();
    for (const page of [lea, zoe]) await expect(messages(page)).toContainText(/Appel, \d+\ss/);
    await expect(messages(lea)).toHaveCount(1);
  } finally {
    await Promise.all(contexts.map((one) => one.close()));
    await stop();
    await rm(data, { recursive: true });
  }
});

test('removing the friend from another device ends the call', async ({
  page: lea,
  otherPage: zoe,
  thirdPage: phone,
}) => {
  await join(lea, 'Léa');
  const { id } = await join(zoe, 'Zoé');
  await befriend(lea, zoe);
  await expect(button(lea, 'Appeler')).toBeVisible();
  await logIn(phone, id, PASSWORD);
  await atHome(phone);
  await talk(lea, zoe);
  await phone.getByRole('link', { name: /Léa/ }).click();
  await link(phone, 'Fiche').click();
  await button(phone, 'Retirer Léa').click();
  await menu(phone).getByRole('button', { name: 'Retirer', exact: true }).click();
  await expect.poll(() => open(zoe)).toBe(0);
  await expect.poll(() => open(lea)).toBe(0);
  await expect(zoe.getByRole('dialog')).toHaveCount(0);
});

test('a folded call can be closed once over', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await zoe.context().clearPermissions();
  await zoe.evaluate(() => {
    navigator.mediaDevices.getUserMedia = () =>
      new Promise((_, reject) => {
        window.addEventListener('non', () => reject(new DOMException('', 'NotAllowedError')));
      });
  });
  await button(zoe, 'Appeler').click();
  await link(zoe, 'Revenir à la discussion').click();
  await zoe.evaluate(() => window.dispatchEvent(new Event('non')));
  const bar = zoe.getByRole('region', { name: 'Appel avec Léa' });
  await expect(bar).toContainText("L'app n'a pas accès au micro.");
  await bar.getByRole('button', { name: 'Fermer' }).click();
  await expect(bar).toHaveCount(0);
});
