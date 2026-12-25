//! Le site et l'app Android s'appellent. Lancé par `android/tests.sh`, qui a installé l'app.

import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { calling, hears, ringing, timer, watch } from './calls.ts';
import { expect, test } from './site.ts';
import { button, createLink, join } from './steps.ts';

const adb = process.env.MESSAGERIE_ADB;
test.skip(!adb, "pas de téléphone virtuel : c'est `make android-test` qui lance cet essai");

test('the site and the Android app call each other', async ({ page: zoe, baseURL }) => {
  test.slow();
  await zoe.context().grantPermissions(['microphone', 'camera']);
  await watch(zoe.context());
  await join(zoe, 'Zoé');
  const secret = new URL(await createLink(zoe)).hash;
  // Le téléphone virtuel voit l'ordinateur à cette adresse.
  const server = baseURL!.replace('127.0.0.1', '10.0.2.2');
  const phone = promisify(execFile)(adb!, [
    'shell',
    `am instrument -w -e server ${server} -e site '${secret}' -e class fr.arthurp.messagerie.SiteTest ` +
      'fr.arthurp.messagerie.test/androidx.test.runner.AndroidJUnitRunner',
  ]);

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
  expect((await phone).stdout).toContain('OK (1 test)');
});
