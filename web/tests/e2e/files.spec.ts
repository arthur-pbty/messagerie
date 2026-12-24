import { randomBytes } from 'node:crypto';
import { mkdtemp, open, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join as inside } from 'node:path';
import { fileURLToPath } from 'node:url';
import { freeAddress, startServer } from '../server.ts';
import { expect, test, type Locator, type Page } from './site.ts';
import {
  type Payload,
  PASSWORD,
  befriend,
  button,
  choose,
  field,
  fits,
  join,
  link,
  log,
  logIn,
  meet,
  messages,
  openAccount,
  phone,
  photo,
  say,
  tabTo,
} from './steps.ts';

const SOON = { timeout: 5_000 };
const FILES = '**/v1/files/**';
const SERVER = '**/v1/**';

const chosen = (page: Page) => page.getByRole('list', { name: 'À envoyer' }).getByRole('listitem');
const opener = (page: Page) => button(page, 'Ouvrir la photo');
const viewer = (page: Page) => page.getByRole('dialog', { name: 'Photo' });

/** Les largeurs des photos entièrement arrivées, dans l'ordre. */
const widths = (page: Page) =>
  opener(page)
    .locator('img')
    .evaluateAll((images) => images.map((image) => (image as HTMLImageElement).naturalWidth));

async function content(page: Page, act: () => Promise<void>): Promise<[string, Buffer]> {
  const downloading = page.waitForEvent('download');
  await act();
  const download = await downloading;
  return [download.suggestedFilename(), await readFile(await download.path())];
}

/** Retient les morceaux de fichiers. Rend de quoi les laisser passer. */
async function hold(page: Page): Promise<() => Promise<void>> {
  let release!: () => void;
  const released = new Promise<void>((resolve) => (release = resolve));
  await page.route(FILES, async (route) => {
    await released;
    await route.continue().catch(() => {});
  });
  return async () => {
    release();
    await page.unroute(FILES);
  };
}

test('send a photo, see it, open it, save it', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await choose(page, 'Photo ou vidéo', [await photo(page, 'IMG_1.jpg', 1_600, 1_200)]);
  await expect(chosen(page)).toHaveCount(1);
  await expect(field(page, 'Ton message')).toBeFocused();
  await say(page, 'le port');
  await expect(chosen(page)).toHaveCount(0);
  for (const one of [page, otherPage]) {
    await expect.poll(() => widths(one), SOON).toEqual([1_600]);
    await expect(messages(one)).toHaveCount(1);
    await expect(messages(one)).toContainText('le port');
  }

  await opener(otherPage).click();
  await expect(viewer(otherPage)).toBeVisible();
  await expect(viewer(otherPage).getByRole('img', { name: 'le port' })).toBeInViewport({ ratio: 1 });
  const [name, saved] = await content(otherPage, () => button(otherPage, 'Enregistrer').click());
  expect(name).toBe('photo.jpg');
  expect(saved.subarray(0, 2).toString('hex')).toBe('ffd8');
  await button(otherPage, 'Fermer').click();
  await expect(viewer(otherPage)).toHaveCount(0);
  await expect(opener(otherPage)).toBeFocused();

  await messages(otherPage).hover();
  await button(otherPage, 'Actions').click();
  await button(otherPage, 'Répondre').click();
  await say(otherPage, 'magnifique');
  await expect(messages(page).last()).toContainText('Photo : le port');
  await page.reload();
  await expect.poll(() => widths(page), SOON).toEqual([1_600]);
  await page.goto('/');
  await say(otherPage, 'encore');
  await expect(page.getByRole('listitem')).toContainText('encore');
});

test('several photos and a text arrive in order', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const files = await Promise.all(
    [100, 200, 300, 400].map((width) => photo(page, `IMG_${width}.jpg`, width, 300)),
  );
  // La première est la plus lente.
  let first = true;
  await page.route(FILES, async (route) => {
    if (first) {
      first = false;
      await new Promise((resolve) => setTimeout(resolve, 1_500));
    }
    await route.continue();
  });
  await choose(page, 'Photo ou vidéo', files);
  await expect(chosen(page)).toHaveCount(4);
  await button(page, 'Retirer IMG_300.jpg').click();
  await expect(chosen(page)).toHaveCount(3);
  await say(page, 'nos vacances');
  await say(page, 'un autre message');
  await expect(messages(otherPage)).toHaveCount(5);
  await expect.poll(() => widths(otherPage), SOON).toEqual([100, 200, 400]);
  await expect(messages(otherPage).last()).toContainText('nos vacances');
  await expect(messages(page)).toHaveCount(5);
  // Celle du haut, hors de l'écran, attend d'être regardée.
  await messages(page).first().scrollIntoViewIfNeeded();
  await expect.poll(() => widths(page), SOON).toEqual([100, 200, 400]);

  await choose(page, 'Fichier', Array.from({ length: 12 }, (_, n) => text(`${n}.txt`, `${n}`)));
  await expect(page.getByRole('alert')).toHaveText('10 fichiers à la fois, pas plus.');
  await expect(chosen(page)).toHaveCount(10);
});

const text = (name: string, content: string): Payload => ({
  name,
  mimeType: 'text/plain',
  buffer: Buffer.from(content),
});

test('paste a picture, drop a file', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const { buffer } = await photo(page, 'x', 320, 200);
  const carrying = (name: string, type: string, base64: string) =>
    page.evaluateHandle(
      ([name, type, base64]) => {
        const data = new DataTransfer();
        const bytes = Uint8Array.from(atob(base64), (letter) => letter.charCodeAt(0));
        data.items.add(new File([bytes], name, { type }));
        return data;
      },
      [name, type, base64] as const,
    );
  const picture = await carrying('image.png', 'image/png', buffer.toString('base64'));
  await field(page, 'Ton message').evaluate((field, clipboardData) => {
    field.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }));
  }, picture);
  await expect(chosen(page)).toHaveCount(1);

  const dataTransfer = await carrying('notes.txt', 'text/plain', btoa('des notes'));
  await log(page).dispatchEvent('dragenter', { dataTransfer });
  await expect(page.getByText('Dépose tes fichiers ici')).toBeVisible();
  await log(page).dispatchEvent('drop', { dataTransfer });
  await expect(page.getByText('Dépose tes fichiers ici')).toBeHidden();
  await expect(chosen(page)).toHaveCount(2);

  // Ce qui est choisi reste en changeant d'écran.
  await link(page, 'Fiche').click();
  await expect(field(page, 'Surnom')).toBeVisible();
  await page.goBack();
  await expect(chosen(page)).toHaveCount(2);
  await button(page, 'Envoyer').click();
  await expect.poll(() => widths(otherPage), SOON).toEqual([320]);
  await expect(messages(otherPage).last()).toContainText('notes.txt');
});

test('a file comes back identical, with its name', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const buffer = randomBytes(2_411_725);
  const asked: string[] = [];
  otherPage.on('request', (request) => {
    if (request.url().includes('/v1/files/')) asked.push(request.url());
  });
  await choose(page, 'Fichier', [{ name: 'été à Sète.pdf', mimeType: 'application/pdf', buffer }]);
  await expect(chosen(page)).toContainText('été à Sète.pdf');
  await button(page, 'Envoyer').click();
  const file = otherPage.getByRole('button', { name: 'Enregistrer été à Sète.pdf, 2,3 Mo' });
  await expect(file).toBeVisible();
  // Rien n'est téléchargé avant de toucher.
  expect(asked).toEqual([]);
  const [name, saved] = await content(otherPage, () => file.click());
  expect(name).toBe('été à Sète.pdf');
  expect(saved.equals(buffer)).toBe(true);
  expect(asked).toHaveLength(3);
  await otherPage.goto('/');
  await expect(otherPage.getByRole('listitem')).toContainText('été à Sète.pdf');

  await openAccount(page);
  await expect(page.getByText(/^Tes photos et fichiers prennent 2,[3-5]\sMo sur 5\sGo\.$/)).toBeVisible();
});

test('a web page named photo.jpg never runs', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const trap = '<script>top.trapped = true</script><h1>piège</h1>';
  const drawing = `<svg xmlns="http://www.w3.org/2000/svg" onload="top.trapped = true"/>`;
  await choose(page, 'Photo ou vidéo', [
    { name: 'photo.jpg', mimeType: 'image/jpeg', buffer: Buffer.from(trap) },
    { name: 'photo.svg', mimeType: 'image/svg+xml', buffer: Buffer.from(drawing) },
  ]);
  await button(page, 'Envoyer').click();
  const opened: string[] = [];
  otherPage.on('popup', (popup) => opened.push(popup.url()));
  const address = otherPage.url();
  for (const [name, expected] of [['photo.jpg', trap], ['photo.svg', drawing]] as const) {
    const file = otherPage.getByRole('button', { name: `Enregistrer ${name}` });
    const [saved, bytes] = await content(otherPage, () => file.click());
    expect([saved, bytes.toString()]).toEqual([name, expected]);
  }
  await expect(opener(otherPage)).toHaveCount(0);
  expect(opened).toEqual([]);
  expect(otherPage.url()).toBe(address);
  for (const one of [page, otherPage]) {
    expect(await one.evaluate(() => 'trapped' in window)).toBe(false);
  }
});

test('too big, or no room left, says so and keeps the text', async ({ browser }) => {
  const address = await freeAddress();
  const stop = await startServer(address, {
    MESSAGERIE_WEB_DIR: fileURLToPath(new URL('../../dist', import.meta.url)),
    MESSAGERIE_ACCOUNT_BYTES: '3000000',
  });
  const folder = await mkdtemp(inside(tmpdir(), 'lourd-'));
  const contexts = await Promise.all(
    [0, 1].map(() => browser.newContext({ baseURL: `http://${address}` })),
  );
  try {
    const [page, otherPage] = await Promise.all(contexts.map((context) => context.newPage()));
    await meet(page!, otherPage!);
    const huge = inside(folder, 'film.mkv');
    const file = await open(huge, 'w');
    await file.truncate(101 * 1024 * 1024);
    await file.close();
    await field(page!, 'Ton message').fill('regarde');
    await choose(page!, 'Fichier', huge);
    await expect(page!.getByRole('alert')).toHaveText(
      'Ce fichier est trop lourd. Le maximum est de 100 Mo.',
    );
    await expect(chosen(page!)).toHaveCount(0);
    await expect(field(page!, 'Ton message')).toHaveValue('regarde');
    await field(page!, 'Ton message').fill('');

    const heavy = (name: string) => ({
      name,
      mimeType: 'application/zip',
      buffer: randomBytes(2_000_000),
    });
    await choose(page!, 'Fichier', [heavy('un.zip')]);
    await button(page!, 'Envoyer').click();
    await expect(messages(otherPage!)).toContainText(['un.zip']);
    await choose(page!, 'Fichier', [heavy('deux.zip')]);
    await say(page!, 'et ça');
    const refused = messages(page!).last();
    await expect(refused).toContainText("Tu n'as plus de place.");
    await expect(refused).toContainText('et ça');
    await expect(messages(otherPage!)).toHaveCount(1);

    await messages(page!).first().hover();
    await messages(page!).first().getByRole('button', { name: 'Actions' }).click();
    await button(page!, 'Supprimer').click();
    await button(page!, 'Pour tous').click();
    await expect(messages(otherPage!)).toContainText(['Message supprimé']);
    await refused.getByRole('button', { name: 'Réessayer' }).click();
    await expect(messages(otherPage!).last()).toContainText('deux.zip');
    await expect(messages(otherPage!).last()).toContainText('et ça');
    await expect(page!.getByText("Tu n'as plus de place.")).toHaveCount(0);
  } finally {
    await Promise.all(contexts.map((context) => context.close()));
    await rm(folder, { recursive: true });
    await stop();
  }
});

test('cancel an upload', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const release = await hold(page);
  await choose(page, 'Photo ou vidéo', [await photo(page, 'IMG.jpg', 800, 600)]);
  await say(page, 'non, pas celle-là');
  await expect(messages(page).getByRole('progressbar')).toHaveText('0 %');
  await button(page, 'Annuler').click();
  await expect(messages(page)).toHaveCount(0);
  await expect(field(page, 'Ton message')).toHaveValue('non, pas celle-là');
  await release();
  await button(page, 'Envoyer').click();
  await expect(messages(otherPage)).toHaveCount(1);
  await expect(messages(otherPage)).toContainText('non, pas celle-là');
  await expect(opener(otherPage)).toHaveCount(0);
});

test('closing during an upload asks first', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const release = await hold(page);
  await choose(page, 'Photo ou vidéo', [await photo(page, 'IMG.jpg', 800, 600)]);
  await button(page, 'Envoyer').click();
  await expect(messages(page).getByRole('progressbar')).toBeVisible();

  // Changer d'écran n'arrête rien.
  await link(page, 'Fiche').click();
  await expect(field(page, 'Surnom')).toBeVisible();
  await page.goBack();
  await expect(messages(page).getByRole('progressbar')).toBeVisible();

  const asking = page.waitForEvent('dialog');
  await page.close({ runBeforeUnload: true });
  const question = await asking;
  expect(question.type()).toBe('beforeunload');
  await question.dismiss();
  await release();
  await expect.poll(() => widths(otherPage), SOON).toEqual([800]);
  await expect(messages(page).getByRole('progressbar')).toHaveCount(0);
  const closed = page.waitForEvent('close');
  await page.close({ runBeforeUnload: true });
  await closed;
});

test('a photo sent without network leaves when it comes back', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const picture = await photo(page, 'IMG.jpg', 640, 480);
  await page.route(SERVER, (route) => route.abort());
  await choose(page, 'Photo ou vidéo', [picture]);
  await say(page, 'dans le tunnel');
  await expect(messages(page)).toContainText('Partira dès que la connexion revient');
  await page.unroute(SERVER);
  await expect.poll(() => widths(otherPage), { timeout: 40_000 }).toEqual([640]);
  await expect(messages(otherPage)).toContainText('dans le tunnel');
  await expect(messages(page)).not.toContainText('Partira');
});

test('nothing jumps when photos appear', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const sizes = [[900, 600], [300, 1_200], [2_000, 200], [40, 30], [1_000, 1_000]] as const;
  for (const [index, [width, height]] of sizes.entries()) {
    await choose(page, 'Photo ou vidéo', [await photo(page, 'IMG.jpg', width, height)]);
    await say(page, `photo ${index}`);
  }
  await expect(messages(otherPage)).toHaveCount(5);
  const release = await hold(otherPage);
  await otherPage.reload();
  await expect(messages(otherPage)).toHaveCount(5);
  // « Annuler » tient sur une ligne, même sur la plus petite.
  const small = messages(otherPage).nth(3);
  await small.scrollIntoViewIfNeeded();
  const cancel = small.getByRole('button', { name: 'Annuler' });
  await expect(cancel).toBeVisible();
  expect((await cancel.boundingBox())!.width).toBeGreaterThan(50);
  await otherPage.evaluate(() => document.fonts.ready);
  const heights = () =>
    messages(otherPage).evaluateAll((all) => all.map((one) => one.getBoundingClientRect().height));
  const before = await heights();
  await release();
  for (const message of await messages(otherPage).all()) {
    await message.scrollIntoViewIfNeeded();
    await expect(message.getByRole('button', { name: 'Ouvrir la photo' })).toBeVisible();
  }
  await expect.poll(() => widths(otherPage), SOON).toEqual(sizes.map(([width]) => width));
  expect(await heights()).toEqual(before);
});

/** Une seconde de vidéo, filmée par le navigateur. */
async function video(page: Page): Promise<Payload> {
  const base64 = await page.evaluate(async () => {
    const canvas = document.createElement('canvas');
    [canvas.width, canvas.height] = [320, 180];
    const context = canvas.getContext('2d')!;
    const paint = (turn: number) => {
      context.fillStyle = `hsl(${turn * 6} 80% 50%)`;
      context.fillRect(0, 0, 320, 180);
    };
    paint(0);
    const recorder = new MediaRecorder(canvas.captureStream(30), { mimeType: 'video/webm' });
    const parts: Blob[] = [];
    recorder.ondataavailable = ({ data }) => void parts.push(data);
    const stopped = new Promise((resolve) => (recorder.onstop = resolve));
    recorder.start();
    for (let turn = 0; turn < 60; turn++) {
      paint(turn);
      await new Promise(requestAnimationFrame);
    }
    recorder.stop();
    await stopped;
    const bytes = new Uint8Array(await new Blob(parts).arrayBuffer());
    return btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(''));
  });
  return { name: 'plage.webm', mimeType: 'video/webm', buffer: Buffer.from(base64, 'base64') };
}

test('a video plays, or can at least be saved', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const film = await video(page);
  await choose(page, 'Photo ou vidéo', [film]);
  await button(page, 'Envoyer').click();
  const asked: string[] = [];
  otherPage.on('request', (request) => {
    if (request.url().includes('/v1/files/')) asked.push(request.url());
  });
  const play = otherPage.getByRole('button', { name: /^Regarder la vidéo, [\d,]+\sKo$/ });
  await expect(play).toBeVisible();
  expect(asked).toEqual([]);
  const { height } = (await messages(otherPage).locator('.picture').boundingBox())!;
  await play.click();
  const player = messages(otherPage).locator('video');
  await expect.poll(() => player.evaluate((video: HTMLVideoElement) => video.currentTime)).toBeGreaterThan(0);
  expect((await messages(otherPage).locator('.picture').boundingBox())!.height).toBe(height);

  // Un navigateur qui ne connaît pas ce format.
  await player.evaluate((video) => video.dispatchEvent(new Event('error')));
  await expect(messages(otherPage)).toContainText('Ce navigateur ne sait pas lire cette vidéo.');
  const save = messages(otherPage).getByRole('button', { name: 'Enregistrer' });
  const [name, saved] = await content(otherPage, () => save.click());
  expect(name).toBe('plage.webm');
  expect(saved.equals(film.buffer)).toBe(true);
});

test('a finger opens the photo, or its menu', async ({ page, otherPage, browser, baseURL }) => {
  await join(otherPage, 'Zoé');
  const { id } = await join(page, 'Léa');
  await befriend(page, otherPage);
  await choose(otherPage, 'Photo ou vidéo', [await photo(otherPage, 'IMG.jpg', 900, 1_600)]);
  await button(otherPage, 'Envoyer').click();
  const mobile = await phone(browser, baseURL);
  await logIn(mobile, id, PASSWORD);
  await mobile.getByRole('listitem').getByRole('link').tap();
  await expect.poll(() => widths(mobile), SOON).toEqual([900]);
  await opener(mobile).tap();
  await expect(viewer(mobile)).toBeVisible();
  await expect(viewer(mobile).getByRole('img')).toBeInViewport({ ratio: 1 });
  // Toucher la photo ne fait rien d'autre.
  await viewer(mobile).getByRole('img').tap();
  await expect(mobile.getByRole('dialog', { name: 'Actions' })).toHaveCount(0);
  await button(mobile, 'Fermer').tap();
  await expect(viewer(mobile)).toHaveCount(0);
  await button(mobile, 'Actions').tap();
  await button(mobile, '😂').tap();
  await expect(messages(otherPage).getByRole('button', { name: '😂 : Léa' })).toBeVisible(SOON);
  await fits(mobile);
  await mobile.context().close();
});

test('usable at 360 px, with keyboard only and a screen reader', async ({ page, otherPage }) => {
  await page.setViewportSize({ width: 360, height: 640 });
  await meet(page, otherPage);
  const files = [
    await photo(page, 'IMG.jpg', 1_000, 700),
    text(`${'très-long-nom-de-fichier-'.repeat(6)}.txt`, 'bonjour'),
  ];
  await expect(field(page, 'Ton message')).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(button(page, 'Joindre')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(button(page, 'Photo ou vidéo')).toBeInViewport({ ratio: 1 });
  await fits(page);
  await page.keyboard.press('Escape');
  await expect(button(page, 'Photo ou vidéo')).toBeHidden();
  await page.keyboard.press('Enter');
  await tabTo(button(page, 'Photo ou vidéo'));
  const choosing = page.waitForEvent('filechooser');
  await page.keyboard.press('Enter');
  await (await choosing).setFiles(files);
  await expect(chosen(page)).toHaveCount(2);
  await expect(field(page, 'Ton message')).toBeInViewport({ ratio: 1 });
  await expect(field(page, 'Ton message')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(messages(otherPage)).toHaveCount(2);
  await fits(page);

  await expect(opener(page)).toBeVisible();
  const actions = messages(page).first().getByRole('button', { name: 'Actions' });
  await expect(actions).toHaveAccessibleDescription(/^Ouvrir la photo/);
  await opener(page).focus();
  await page.keyboard.press('Enter');
  await expect(viewer(page)).toBeVisible();
  await fits(page);
  const within = (target: Locator) => target.evaluate((dialog) => dialog.contains(document.activeElement));
  expect(await within(viewer(page))).toBe(true);
  await page.keyboard.press('Escape');
  await expect(viewer(page)).toHaveCount(0);
  await expect(opener(page)).toBeFocused();
});

test('a photo sent as a file arrives untouched', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const original = await photo(page, 'scan.jpg', 3_000, 400);
  await choose(page, 'Fichier', [original]);
  await button(page, 'Envoyer').click();
  const save = messages(otherPage).getByRole('button', { name: /^Enregistrer scan\.jpg/ });
  const [name, saved] = await content(otherPage, () => save.click());
  expect(name).toBe('scan.jpg');
  expect(saved.equals(original.buffer)).toBe(true);
});

test('a photo this browser cannot read never leaves without a warning', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  const unreadable = { name: 'IMG_7.heic', mimeType: 'image/heic', buffer: Buffer.from('pas lisible') };
  await field(page, 'Ton message').fill('la plage');
  await choose(page, 'Photo ou vidéo', [unreadable]);
  const warning = page.getByRole('alert');
  await expect(warning).toContainText('IMG_7.heic');
  await expect(warning).toContainText('avec le lieu');
  await expect(field(page, 'Ton message')).toHaveValue('la plage');
  await expect(chosen(page)).toHaveCount(1);
  // Prévenue, la personne peut l'envoyer quand même.
  await button(page, 'Envoyer').click();
  await expect(messages(otherPage)).toContainText('IMG_7.heic');

  // Envoyée avant que l'app ait pu regarder : l'app s'arrête et prévient.
  await field(page, 'Ton message').fill('la mer');
  await button(page, 'Envoyer').evaluate(async (send: HTMLElement) => {
    const files = new DataTransfer();
    files.items.add(new File(['pas lisible'], 'IMG_8.heic', { type: 'image/heic' }));
    const input = document.querySelector<HTMLInputElement>('input[type=file][accept]')!;
    input.files = files.files;
    input.dispatchEvent(new Event('change', { bubbles: true }));
    send.click();
  });
  await expect(warning).toContainText('IMG_8.heic');
  await expect(messages(otherPage)).toHaveCount(1);
  await expect(field(page, 'Ton message')).toHaveValue('la mer');
  await button(page, 'Retirer IMG_8.heic').click();
  await expect(warning).toHaveCount(0);

  // Un fichier choisi comme fichier part tel quel, la personne le sait déjà.
  await choose(page, 'Fichier', [{ ...unreadable, name: 'IMG_9.heic' }]);
  await expect(chosen(page)).toHaveCount(1);
  await expect(warning).toHaveCount(0);
});

test('a photo lost with the page says so, and gives its text back', async ({ page, otherPage }) => {
  await meet(page, otherPage);
  await hold(page);
  await choose(page, 'Photo ou vidéo', [await photo(page, 'IMG.jpg', 800, 600)]);
  await say(page, 'le port ce matin');
  await expect(messages(page).getByRole('progressbar')).toBeVisible();

  // Le téléphone ferme la page sans rien demander.
  const address = page.url();
  const again = await page.context().newPage();
  page.on('dialog', (dialog) => void dialog.accept());
  await page.close();
  await again.goto('/');
  await expect(again.getByRole('listitem')).toContainText('Message pas envoyé');
  await again.goto(address);
  await expect(again.getByRole('alert')).toContainText("Pas parti, car l'app s'est fermée");
  await expect(again.getByRole('alert')).toContainText('une photo');
  await expect(field(again, 'Ton message')).toHaveValue('le port ce matin');

  // Dit une seule fois, et rien ne reste d'un envoi réussi.
  await choose(again, 'Photo ou vidéo', [await photo(again, 'IMG.jpg', 800, 600)]);
  await button(again, 'Envoyer').click();
  await expect.poll(() => widths(otherPage), SOON).toEqual([800]);
  await expect(messages(again).getByRole('progressbar')).toHaveCount(0);
  await again.reload();
  await expect(messages(again)).toHaveCount(1);
  await expect(again.getByRole('alert')).toHaveCount(0);
});
