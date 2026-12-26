//! Le site et l'app Windows ensemble. Lancé par `windows/run.sh site`, qui a compilé l'app.

import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { calling, hears, ringing, timer, watch } from './calls.ts';
import { expect, test } from './site.ts';
import { button, createLink, join } from './steps.ts';

const run = process.env.MESSAGERIE_WINDOWS;
test.skip(!run, "pas de machine Windows : c'est `windows/run.sh site` qui lance cet essai");

test('the site and the Windows app call each other', async ({ page: zoe, baseURL }) => {
  test.slow();
  await zoe.context().grantPermissions(['microphone', 'camera']);
  await watch(zoe.context());
  await join(zoe, 'Zoé');
  const secret = new URL(await createLink(zoe)).hash.replace('#ami/', '');
  // L'autre moitié est dans `SiteTest.cs`. Son échec porte ce qu'elle a écrit.
  const app = promisify(execFile)(run!, ['half', 'TheyCallEachOther', new URL(baseURL!).port, secret]);

  const site = async () => {
    // L'app appelle en visio.
    await expect(ringing(zoe)).toContainText("Léa t'appelle en visio", { timeout: 60_000 });
    await button(zoe, 'Répondre').click();
    await expect(timer(zoe)).toBeVisible();
    await Promise.all([hears(zoe), hears(zoe, 'video')]);
    await expect(calling(zoe, 'Léa')).toContainText('Léa a coupé son micro', { timeout: 30_000 });
    // L'app a tout vérifié de son côté, et raccroche.
    await expect(calling(zoe, 'Léa')).toContainText('Appel terminé', { timeout: 30_000 });
    await expect(calling(zoe, 'Léa')).toHaveCount(0);

    // Puis le site appelle.
    await button(zoe, 'Appeler').click();
    await expect(timer(zoe)).toBeVisible({ timeout: 30_000 });
    await hears(zoe);
    await button(zoe, 'Raccrocher').click();
  };
  await Promise.all([site(), app]);
});
