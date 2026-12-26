//! Le site et l'app Android ensemble. Lancé par `android/tests.sh`, qui a installé l'app.

import { execFile } from 'node:child_process';
import { mkdir, rm, writeFile } from 'node:fs/promises';
import { join as path } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { calling, hears, ringing, timer, watch } from './calls.ts';
import { expect, test } from './site.ts';
import { atHome, button, createLink, join, message, messages, openAccount, say } from './steps.ts';

const adb = process.env.MESSAGERIE_ADB;
test.skip(!adb, "pas de téléphone virtuel : c'est `make android-test` qui lance cet essai");

// L'un après l'autre : il n'y a qu'un téléphone.
test.describe.configure({ mode: 'default' });

/** Ce que le site propose aux téléphones Android. */
const ANDROID = fileURLToPath(new URL('../../dist/android', import.meta.url));
test.afterEach(() => rm(ANDROID, { recursive: true, force: true }));

/** L'autre moitié de l'essai, dans `SiteTest.kt`. Rend ce qu'elle en dit. */
async function onPhone(half: string, baseURL: string, site: string): Promise<string> {
  // Le téléphone virtuel voit l'ordinateur à cette adresse.
  const server = baseURL.replace('127.0.0.1', '10.0.2.2');
  return tell(
    `am instrument -w -e server ${server} -e site '${site}' -e class fr.arthurp.messagerie.SiteTest#${half} ` +
      'fr.arthurp.messagerie.test/androidx.test.runner.AndroidJUnitRunner',
  );
}

/** Ce que répond le téléphone. */
async function tell(command: string): Promise<string> {
  const { stdout } = await promisify(execFile)(adb!, ['shell', command]);
  return stdout;
}

test('the Android app lets the site in by scanning its code', async ({ page, otherPage, baseURL }) => {
  test.slow();
  await page.goto('/#connexion/telephone');
  const code = await page.getByRole('img', { name: 'QR code de cet appareil' }).screenshot();
  // Ce que voit la caméra de derrière : le téléphone virtuel n'en montre que la gauche.
  await otherPage.setViewportSize({ width: 1280, height: 960 });
  await otherPage.setContent(
    `<body style="margin: 0; background: white"><img alt="" src="data:image/png;base64,${code.toString('base64')}"
      style="position: absolute; left: 50px; top: 260px; width: 440px">`,
  );
  await otherPage.screenshot({ path: process.env.MESSAGERIE_CAMERA! });

  expect(await onPhone('the_app_lets_the_site_in', baseURL!, 'code')).toContain('OK (1 test)');
  await atHome(page);
  await openAccount(page, 'Léa');
  await expect(page.getByRole('listitem')).toHaveCount(2);
});

/** Le premier des deux qui échoue arrête l'essai, et dit pourquoi. */
const together = (site: Promise<void>, phone: Promise<string>) =>
  Promise.all([site, phone.then((said) => expect(said).toContain('OK (1 test)'))]);

test('the site and the Android app call each other', async ({ page: zoe, baseURL }) => {
  test.slow();
  await zoe.context().grantPermissions(['microphone', 'camera']);
  await watch(zoe.context());
  await join(zoe, 'Zoé');
  const secret = new URL(await createLink(zoe)).hash;
  const phone = onPhone('the_app_and_the_site_call_each_other', baseURL!, secret);

  const site = async () => {
    // L'app appelle en visio.
    await expect(ringing(zoe)).toContainText("Léa t'appelle en visio", { timeout: 60_000 });
    await button(zoe, 'Répondre').click();
    await expect(timer(zoe)).toBeVisible();
    await Promise.all([hears(zoe), hears(zoe, 'video')]);
    await expect(calling(zoe, 'Léa')).toContainText('Léa a coupé son micro');
    // L'app a tout vérifié de son côté, et raccroche.
    await expect(calling(zoe, 'Léa')).toContainText('Appel terminé');
    await expect(calling(zoe, 'Léa')).toHaveCount(0);

    // Puis le site appelle.
    await button(zoe, 'Appeler').click();
    await expect(timer(zoe)).toBeVisible();
    await hears(zoe);
    await button(zoe, 'Raccrocher').click();
  };
  await together(site(), phone);
});

// L'autre moitié est dans `TrialTest.kt`. Raccourcie par R8, l'app peut perdre ce qu'il croit inutile.
test('the final app spends an evening with the site', async ({ page: zoe, baseURL }) => {
  test.slow();
  await zoe.context().grantPermissions(['microphone', 'camera']);
  await watch(zoe.context());
  await join(zoe, 'Zoé');
  const secret = new URL(await createLink(zoe)).hash;
  // Bien plus récente que celle-ci.
  await mkdir(ANDROID, { recursive: true });
  await writeFile(path(ANDROID, 'version.txt'), '2000000000');
  await promisify(execFile)(adb!, ['reverse', 'tcp:8490', `tcp:${new URL(baseURL!).port}`]);
  const phone = tell(
    `am instrument -w -e site '${secret}' fr.arthurp.messagerie.trial.test/androidx.test.runner.AndroidJUnitRunner`,
  );
  const site = async () => {
    await expect(zoe.getByText('Vous êtes amis.')).toBeVisible({ timeout: 60_000 });
    await say(zoe, 'Bienvenue');
    await expect(message(zoe, 'Bonsoir')).toBeVisible({ timeout: 60_000 });
    await expect(messages(zoe).last().locator('img')).toBeVisible({ timeout: 60_000 });
    await say(zoe, 'Belle photo');

    await expect(ringing(zoe)).toContainText("Léa t'appelle en visio", { timeout: 60_000 });
    await button(zoe, 'Répondre').click();
    await expect(timer(zoe)).toBeVisible();
    await Promise.all([hears(zoe), hears(zoe, 'video')]);
    await button(zoe, 'Raccrocher').click();
    await expect(calling(zoe, 'Léa')).toHaveCount(0);
    await button(zoe, 'Appeler').click();
    await expect(timer(zoe)).toBeVisible();
    await hears(zoe);
    await button(zoe, 'Raccrocher').click();
  };
  await together(site(), phone);
});
