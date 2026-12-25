//! Le site et l'app Android ensemble. Lancé par `android/tests.sh`, qui a installé l'app.

import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { calling, hears, ringing, timer, watch } from './calls.ts';
import { expect, test } from './site.ts';
import { atHome, button, createLink, join, openAccount } from './steps.ts';

const adb = process.env.MESSAGERIE_ADB;
test.skip(!adb, "pas de téléphone virtuel : c'est `make android-test` qui lance cet essai");

// L'un après l'autre : il n'y a qu'un téléphone.
test.describe.configure({ mode: 'default' });

/** L'autre moitié de l'essai, dans `SiteTest.kt`. Rend ce qu'elle en dit. */
async function onPhone(half: string, baseURL: string, site: string): Promise<string> {
  // Le téléphone virtuel voit l'ordinateur à cette adresse.
  const server = baseURL.replace('127.0.0.1', '10.0.2.2');
  const { stdout } = await promisify(execFile)(adb!, [
    'shell',
    `am instrument -w -e server ${server} -e site '${site}' -e class fr.arthurp.messagerie.SiteTest#${half} ` +
      'fr.arthurp.messagerie.test/androidx.test.runner.AndroidJUnitRunner',
  ]);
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

test('the site and the Android app call each other', async ({ page: zoe, baseURL }) => {
  test.slow();
  await zoe.context().grantPermissions(['microphone', 'camera']);
  await watch(zoe.context());
  await join(zoe, 'Zoé');
  const secret = new URL(await createLink(zoe)).hash;
  const phone = onPhone('the_app_and_the_site_call_each_other', baseURL!, secret);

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
  expect(await phone).toContain('OK (1 test)');
});
