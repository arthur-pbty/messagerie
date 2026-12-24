import type { BrowserContext } from '@playwright/test';
import { expect, test, type Locator, type Page } from './site.ts';
import { button, field, fits, link, meet, messages, tabTo } from './steps.ts';

const SOON = { timeout: 5_000 };
const listen = (page: Page) => messages(page).getByRole('button', { name: 'Écouter' });
const slider = (page: Page) => messages(page).getByRole('slider', { name: 'Avancer' });
const timer = (page: Page) => page.getByRole('timer');

/** Garde de quoi savoir si le micro est rendu. */
async function watchMicrophone(context: BrowserContext): Promise<void> {
  await context.addInitScript(() => {
    const devices = navigator.mediaDevices;
    const original = devices.getUserMedia.bind(devices);
    const tracks: MediaStreamTrack[] = [];
    Object.assign(window, { tracks });
    devices.getUserMedia = async (constraints) => {
      const stream = await original(constraints);
      tracks.push(...stream.getTracks());
      return stream;
    };
  });
}

/** L'état de chaque micro ouvert depuis le début. */
const microphones = (page: Page) =>
  page.evaluate(() =>
    (window as unknown as { tracks: MediaStreamTrack[] }).tracks.map(({ readyState }) => readyState),
  );

test.beforeEach(async ({ context }) => {
  await context.grantPermissions(['microphone']);
  await watchMicrophone(context);
});

async function record(page: Page, until: string): Promise<void> {
  await button(page, 'Message vocal').click();
  await expect(timer(page)).toHaveText(until);
  await button(page, 'Envoyer').click();
  await expect(timer(page)).toHaveCount(0);
}

const audio = <T>(player: Locator, read: (audio: HTMLAudioElement) => T) =>
  player.locator('audio').evaluate(read as (element: Element) => T);

test('record, send, listen', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await field(page, 'Ton message').fill('x');
  await expect(button(page, 'Message vocal')).toHaveCount(0);
  await field(page, 'Ton message').fill('');
  await record(page, '0:03');
  expect(await microphones(page)).toEqual(['ended']);
  await expect(field(page, 'Ton message')).toBeFocused();
  await expect(messages(otherPage)).toHaveCount(1);
  for (const one of [page, otherPage]) await expect(messages(one)).toContainText('0:03');

  // Le micro d'essai bipe : les barres ne sont pas toutes à la même hauteur.
  const bars = await messages(otherPage)
    .locator('.bars rect')
    .evaluateAll((all) => all.map((bar) => Number(bar.getAttribute('height'))));
  expect(bars).toHaveLength(48);
  expect(Math.max(...bars)).toBeGreaterThan(Math.min(...bars) * 3);

  await listen(otherPage).click();
  await expect(messages(otherPage).getByRole('button', { name: 'Pause' })).toBeVisible();
  await expect.poll(() => audio(messages(otherPage), ({ currentTime }) => currentTime)).toBeGreaterThan(1);
  const length = await audio(messages(otherPage), async (audio) => {
    await new Promise((resolve) => audio.addEventListener('ended', resolve, { once: true }));
    return audio.currentTime;
  });
  expect(length).toBeGreaterThan(2.5);
  expect(length).toBeLessThan(4);
  await expect(listen(otherPage)).toBeVisible();
  await expect(messages(otherPage)).toContainText('0:03');
  await page.goto('/');
  await expect(page.getByRole('listitem')).toContainText('Toi : Message vocal');
});

test('cancel leaves nothing and frees the microphone', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await button(page, 'Message vocal').click();
  await expect(timer(page)).toHaveText('0:01');
  expect(await microphones(page)).toEqual(['live']);
  await button(page, 'Annuler').click();
  await expect(timer(page)).toHaveCount(0);
  await expect.poll(() => microphones(page), SOON).toEqual(['ended']);
  await expect(field(page, 'Ton message')).toBeFocused();
  await expect(messages(page)).toHaveCount(0);
  await field(page, 'Ton message').fill('plutôt par écrit');
  await button(page, 'Envoyer').click();
  await expect(messages(otherPage)).toHaveCount(1);
});

test('leaving the conversation frees the microphone', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await button(page, 'Message vocal').click();
  await expect(timer(page)).toHaveText('0:01');
  await link(page, 'Fiche').click();
  await expect(field(page, 'Surnom')).toBeVisible();
  await expect.poll(() => microphones(page), SOON).toEqual(['ended']);
  await page.goBack();
  await expect(field(page, 'Ton message')).toBeVisible();
  await expect(messages(page)).toHaveCount(0);
  await page.getByRole('button', { name: /^Retirer vocal/ }).click();

  // Même si la personne part pendant que le navigateur demande l'autorisation.
  await page.evaluate(() => {
    const devices = navigator.mediaDevices;
    const original = devices.getUserMedia.bind(devices);
    devices.getUserMedia = async (constraints) => {
      await new Promise((resolve) => setTimeout(resolve, 1_000));
      return original(constraints);
    };
  });
  await button(page, 'Message vocal').click();
  await link(page, 'Fiche').click();
  await expect.poll(() => microphones(page), SOON).toEqual(['ended', 'ended']);
});

test('a refused microphone is explained, and the reply stays', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await field(otherPage, 'Ton message').fill('ça va ?');
  await otherPage.keyboard.press('Enter');
  await messages(page).hover();
  await button(page, 'Actions').click();
  await button(page, 'Répondre').click();

  await page.context().clearPermissions();
  await button(page, 'Message vocal').click();
  await expect(page.getByRole('alert')).toHaveText(
    "L'app n'a pas accès au micro. Autorise-le dans les réglages du navigateur, puis réessaie.",
  );
  await expect(page.getByText('Réponse à Zoé', { exact: true })).toBeVisible();
  await expect(timer(page)).toHaveCount(0);

  await page.evaluate(() => {
    const devices = navigator.mediaDevices;
    const original = devices.getUserMedia;
    devices.getUserMedia = async () => {
      devices.getUserMedia = original;
      throw new DOMException('', 'NotFoundError');
    };
  });
  await button(page, 'Message vocal').click();
  await expect(page.getByRole('alert')).toHaveText('Aucun micro trouvé sur cet appareil.');

  await page.context().grantPermissions(['microphone']);
  await record(page, '0:01');
  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(messages(otherPage).last()).toContainText('ça va ?');
  await expect(messages(otherPage).last().getByRole('slider')).toBeVisible();
  await expect(page.getByText('Réponse à Zoé', { exact: true })).toBeHidden();
});

// Un micro occupé ou en panne s'ouvre parfois, mais ne donne rien.
test('an empty recording is never sent', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await page.evaluate(() => {
    window.MediaRecorder = class extends MediaRecorder {
      override set ondataavailable(listener: (event: BlobEvent) => void) {
        super.ondataavailable = () => listener(new BlobEvent('dataavailable', { data: new Blob() }));
      }
    };
  });
  await record(page, '0:01');
  await expect(page.getByRole('alert')).toContainText('micro');
  await expect(field(page, 'Ton message')).toBeVisible();
  await expect(messages(page)).toHaveCount(0);
  expect(await microphones(page)).toEqual(['ended']);
});

test('fifteen minutes at most, then it waits', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await page.clock.install();
  await button(page, 'Message vocal').click();
  await page.clock.runFor(2_000);
  await expect(timer(page)).toHaveText('0:02');
  // L'horloge de la page est fausse, mais le micro a besoin d'un vrai moment.
  await new Promise((resolve) => setTimeout(resolve, 1_000));
  await page.clock.fastForward('15:00');
  await expect(timer(page)).toHaveText('15:00');
  await expect(page.getByText("15 minutes, c'est le maximum.")).toBeVisible();
  await expect.poll(() => microphones(page), SOON).toEqual(['ended']);
  await expect(messages(page)).toHaveCount(0);
  await button(page, 'Envoyer').click();
  await expect(messages(otherPage)).toContainText('15:00');
});

test('move forward, change speed, one at a time', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await record(page, '0:04');
  await record(page, '0:04');
  await expect(messages(otherPage)).toHaveCount(2);
  const [first, second] = [messages(otherPage).first(), messages(otherPage).last()];
  // Avancer d'abord, écouter ensuite.
  await slider(otherPage).first().fill('2');
  await expect(first).toContainText('0:02');
  await expect(slider(otherPage).first()).toHaveAttribute('aria-valuetext', '0:02 sur 0:04');
  await first.getByRole('button', { name: 'Vitesse 1×' }).click();
  await expect(second.getByRole('button', { name: 'Vitesse 1,5×' })).toBeVisible();
  await first.getByRole('button', { name: 'Vitesse 1,5×' }).click();
  await first.getByRole('button', { name: 'Vitesse 2×' }).click();
  await first.getByRole('button', { name: 'Vitesse 1×' }).click();
  await listen(otherPage).first().click();
  await expect.poll(() => audio(first, ({ currentTime }) => currentTime)).toBeGreaterThan(2);
  expect(await audio(first, ({ playbackRate }) => playbackRate)).toBe(1.5);

  await listen(otherPage).last().click();
  await expect.poll(() => audio(second, ({ paused }) => paused)).toBe(false);
  await expect.poll(() => audio(first, ({ paused }) => paused)).toBe(true);
  expect(await audio(second, ({ playbackRate }) => playbackRate)).toBe(1.5);

  // Se taire en partant, et en enregistrant.
  await otherPage.evaluate(() => {
    const [playing] = [...document.querySelectorAll('audio')].filter(({ paused }) => !paused);
    Object.assign(window, { playing });
  });
  await link(otherPage, 'Fiche').click();
  await expect(field(otherPage, 'Surnom')).toBeVisible();
  const silent = () =>
    otherPage.evaluate(() => (window as unknown as { playing: HTMLAudioElement }).playing.paused);
  await expect.poll(silent).toBe(true);
});

test('usable with a keyboard and a screen reader', async ({ page, otherPage }) => {
  await page.setViewportSize({ width: 360, height: 640 });
  await meet(page, otherPage);
  await expect(field(page, 'Ton message')).toBeFocused();
  await tabTo(button(page, 'Message vocal'));
  await page.keyboard.press('Enter');
  await expect(button(page, 'Envoyer')).toBeFocused();
  await expect(page.getByRole('status').filter({ hasText: 'Enregistrement' })).toBeAttached();
  await fits(page);
  await expect(timer(page)).toHaveText('0:02');
  await page.keyboard.press('Enter');
  await expect(messages(page)).toHaveCount(1);
  await fits(page);
  await expect(messages(page).getByRole('button', { name: 'Actions' })).toHaveAccessibleDescription(
    /Message vocal/,
  );
  await expect(listen(page)).toBeVisible();
  await listen(page).focus();
  await page.keyboard.press('Tab');
  await expect(slider(page)).toBeFocused();
  await page.keyboard.press('End');
  await expect(slider(page)).toHaveAttribute('aria-valuetext', '0:02 sur 0:02');
  await page.keyboard.press('Home');
  await expect(slider(page)).toHaveAttribute('aria-valuetext', '0:00 sur 0:02');

  // Pendant l'envoi, la durée et « Annuler » tiennent chacun sur une ligne.
  await page.route('**/v1/files/**', async () => {});
  await record(page, '0:02');
  const leaving = messages(page).last();
  for (const words of [leaving.getByText('0:02'), leaving.getByRole('button', { name: 'Annuler' })]) {
    const lines = await words.evaluate((element) => {
      const range = document.createRange();
      range.selectNodeContents(element);
      return new Set([...range.getClientRects()].map(({ top }) => Math.round(top))).size;
    });
    expect(lines).toBe(1);
  }
  await fits(page);
});

test('pressing twice sends once', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await button(page, 'Message vocal').click();
  await expect(timer(page)).toHaveText('0:01');
  await button(page, 'Envoyer').evaluate((send: HTMLElement) => (send.click(), send.click()));
  await expect(messages(otherPage)).toHaveCount(1);
  await field(page, 'Ton message').fill('fin');
  await page.keyboard.press('Enter');
  await expect(messages(otherPage)).toHaveCount(2);
});

test('leaving the screen keeps what was recorded', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await button(page, 'Message vocal').click();
  await expect(timer(page)).toHaveText('0:02');
  const asking = page.waitForEvent('dialog');
  await page.close({ runBeforeUnload: true });
  await (await asking).dismiss();

  await link(page, 'Fiche').click();
  await expect(field(page, 'Surnom')).toBeVisible();
  await expect.poll(() => microphones(page)).toEqual(['ended']);
  await page.goBack();
  const chosen = page.getByRole('list', { name: 'À envoyer' }).getByRole('listitem');
  await expect(chosen).toContainText('vocal');
  await expect(messages(otherPage)).toHaveCount(0);
  await button(page, 'Envoyer').click();
  await listen(otherPage).click();
  await expect(messages(otherPage).getByRole('button', { name: 'Pause' })).toBeVisible();
});
