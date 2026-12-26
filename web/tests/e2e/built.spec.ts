import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join as inside } from 'node:path';
import { fileURLToPath } from 'node:url';
import { freeAddress, startServer } from '../server.ts';
import { hears, talk, watch } from './calls.ts';
import { expect, test, type Page } from './site.ts';
import {
  NEW_PASSWORD,
  PASSWORD,
  act,
  atHome,
  befriend,
  button,
  choice,
  choose,
  confirmCode,
  createLink,
  field,
  heading,
  join,
  link,
  logIn,
  menu,
  message,
  messages,
  openAccount,
  photo,
  say,
} from './steps.ts';

/** Sous le Mo promis : au-delà, c'est que la compression ne marche plus. */
const LARGEST_FIRST_LOAD = 800_000;

/** Ce que personne d'autre ne doit pouvoir lire après une soirée. */
const SECRETS = [
  'Léa',
  'Zoé',
  PASSWORD,
  'coucou',
  'ça marche',
  'le port ce matin',
  'ordonnance',
  'salut toi',
  'une bêtise',
  '👩‍🚀',
  'joyeux anniversaire',
  'bon voyage',
  // De quoi joindre quelqu'un, et écouter son appel.
  'a=candidate:',
  'a=ice-ufrag:',
  'a=fingerprint:',
];

/** Écrit un message qui partira demain à 8:00. */
async function tomorrow(page: Page, text: string): Promise<void> {
  await field(page, 'Ton message').fill(text);
  await button(page, 'Joindre').click();
  await button(page, 'Programmer').click();
  await button(page, 'Demain à 8:00').click();
  await button(page, 'Programmer pour demain à 8:00').click();
  await expect(menu(page)).toHaveCount(0);
}

/**
 * Léa a deux appareils, `page` et `otherPage`. Zoé, sur `thirdPage`, s'inscrit avec
 * son lien. Elles se servent de tout ce qu'il y a dans une discussion.
 */
async function evening(page: Page, otherPage: Page, thirdPage: Page): Promise<string> {
  for (const one of [page, thirdPage]) {
    await one.context().grantPermissions(['microphone', 'camera']);
    await watch(one.context());
  }
  const { id, code } = await join(page, 'Léa');
  await logIn(otherPage, id, PASSWORD);
  await openAccount(otherPage);
  await expect(otherPage.getByRole('listitem')).toHaveCount(2);
  await otherPage.goto('/');
  await atHome(otherPage);

  await thirdPage.goto(await createLink(page));
  await link(thirdPage, 'Créer un compte').click();
  await field(thirdPage, 'Ton nom').fill('Zoé');
  await field(thirdPage, 'Mot de passe').fill(PASSWORD);
  await button(thirdPage, 'Créer mon compte').click();
  await expect(heading(page, 'Zoé')).toBeVisible();
  await confirmCode(thirdPage);
  await expect(heading(thirdPage, 'Léa')).toBeVisible();
  await expect(otherPage.getByRole('link', { name: 'Zoé' })).toBeVisible();
  await say(page, 'coucou');
  await expect(message(thirdPage, 'coucou')).toBeVisible();
  await say(thirdPage, 'ça marche !');
  await expect(message(page, 'ça marche !')).toBeVisible();

  await choose(page, 'Photo ou vidéo', [await photo(page, 'IMG_2041.jpg', 1_600, 1_200)]);
  await say(page, 'le port ce matin');
  const shown = message(thirdPage, 'le port ce matin').getByRole('button', { name: 'Ouvrir la photo' });
  const width = () => shown.locator('img').evaluate((image) => (image as HTMLImageElement).naturalWidth);
  await expect.poll(width).toBe(1_600);
  const pdf = { mimeType: 'application/pdf', buffer: Buffer.from('%PDF-1.7 ordonnance') };
  await choose(page, 'Fichier', [{ name: 'ordonnance.pdf', ...pdf }]);
  await button(page, 'Envoyer').click();
  await expect(messages(thirdPage).last()).toContainText('ordonnance.pdf');

  await button(thirdPage, 'Message vocal').click();
  // Plus court, il pourrait finir entre deux regards.
  await expect(thirdPage.getByRole('timer')).toHaveText('0:02');
  await button(thirdPage, 'Envoyer').click();
  await messages(page).getByRole('button', { name: 'Écouter' }).click();
  await expect(messages(page).getByRole('button', { name: 'Pause' })).toBeVisible();

  await act(page, 'ça marche !', 'Autre emoji');
  await menu(page).getByRole('textbox', { name: 'Un emoji de ton clavier' }).fill('👩‍🚀');
  const reaction = message(thirdPage, 'ça marche !').getByRole('button', { name: '👩‍🚀 : Léa' });
  await expect(reaction).toBeVisible();
  await act(thirdPage, 'coucou', 'Répondre');
  await say(thirdPage, 'salut toi');
  await expect(message(page, 'salut toi')).toContainText('coucou');
  await act(page, 'coucou', 'Modifier');
  await say(page, 'coucou Zoé');
  await expect(message(thirdPage, 'coucou Zoé')).toContainText('modifié');
  await say(page, 'une bêtise');
  await expect(message(thirdPage, 'une bêtise')).toBeVisible();
  await act(page, 'une bêtise', 'Supprimer');
  await choice(page, 'Pour tous').click();
  await expect(message(thirdPage, 'Message supprimé')).toBeVisible();

  for (const kind of ['Appeler', 'Visio'] as const) {
    await talk(page, thirdPage, kind);
    await Promise.all([hears(page), hears(thirdPage)]);
    if (kind === 'Visio') await hears(page, 'video');
    await button(thirdPage, 'Raccrocher').click();
    for (const one of [page, thirdPage]) await expect(one.getByRole('dialog')).toHaveCount(0);
  }

  await tomorrow(page, 'joyeux anniversaire');
  await tomorrow(page, 'bon voyage');
  await otherPage.getByRole('link', { name: 'Zoé' }).click();
  await link(otherPage, '2 messages programmés').click();
  const planned = otherPage.getByRole('listitem').filter({ hasText: 'joyeux anniversaire' });
  await planned.getByRole('button', { name: 'Envoyer maintenant' }).click();
  await expect(message(thirdPage, 'joyeux anniversaire')).toBeVisible();
  await link(otherPage, 'Retour').click();
  await expect(link(otherPage, '1 message programmé')).toBeVisible();

  // Tout le monde voit la même soirée, même après avoir rouvert l'app.
  await thirdPage.reload();
  for (const one of [page, otherPage, thirdPage]) {
    await expect(messages(one)).toContainText([
      /coucou Zoé.*modifié/s,
      /ça marche !.*👩‍🚀/s,
      'le port ce matin',
      'ordonnance.pdf',
      '0:0',
      /coucou Zoé.*salut toi/s,
      'Message supprimé',
      /Appel, \d+\ss/,
      /Visio, \d+\ss/,
      'joyeux anniversaire',
    ]);
    await expect(messages(one)).toHaveCount(10);
  }
  return code;
}

/** La soirée, puis un nouveau mot de passe, et la suppression du compte. */
async function journey(page: Page, otherPage: Page, thirdPage: Page): Promise<void> {
  const code = await evening(page, otherPage, thirdPage);
  await page.goto('/#recuperation');
  await field(page, 'Ton code de secours').fill(code);
  await field(page, 'Nouveau mot de passe').fill(NEW_PASSWORD);
  await button(page, 'Changer mon mot de passe').click();
  await expect(page.getByText('Ton mot de passe est changé')).toBeVisible();

  await page.goto('/#compte/supprimer');
  await field(page, 'Mot de passe').fill(NEW_PASSWORD);
  await button(page, 'Supprimer mon compte').click();
  await expect(link(page, 'Créer un compte')).toBeVisible();
  await expect(thirdPage.getByText("Ce compte n'existe plus.")).toBeVisible();
  await expect(message(thirdPage, 'coucou Zoé')).toBeVisible();
  await expect(message(thirdPage, 'le port ce matin')).toBeVisible();
}

test('whole journey works on the built site', async ({ page, otherPage, thirdPage }) => {
  await journey(page, otherPage, thirdPage);
});

test('no blocked content and no other server', async ({ page, otherPage, thirdPage, site }) => {
  const complaints: string[] = [];
  const hosts = new Set<string>();
  for (const context of [page.context(), otherPage.context(), thirdPage.context()]) {
    context.on('console', (message) => {
      // Ce site d'essai n'a pas d'app à proposer.
      const isAsked = message.location().url.endsWith('/annonce.txt');
      if (!isAsked) complaints.push(message.text());
    });
    context.on('weberror', ({ error }) => complaints.push(String(error())));
    context.on('request', (request) => hosts.add(new URL(request.url()).origin));
  }
  await journey(page, otherPage, thirdPage);
  expect(complaints).toEqual([]);
  expect([...hosts]).toEqual([site]);
});

/** Tout ce que le navigateur garde pour ce site, octet par octet. */
async function kept(page: Page): Promise<Buffer> {
  const base64 = await page.evaluate(async () => {
    const parts: BlobPart[] = [document.cookie];
    const add = (value: unknown): void => {
      if (value instanceof CryptoKey) {
        if (value.extractable) throw new Error('la clé peut être lue');
      } else if (value instanceof ArrayBuffer) parts.push(value);
      else if (ArrayBuffer.isView(value)) parts.push(value as Uint8Array<ArrayBuffer>);
      else if (value !== null && typeof value === 'object') Object.entries(value).flat().forEach(add);
      else parts.push(`${value} `);
    };
    for (const storage of [localStorage, sessionStorage]) add({ ...storage });
    const done = <T>(request: IDBRequest<T>) =>
      new Promise<T>((resolve, reject) => {
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
      });
    for (const { name } of await indexedDB.databases()) {
      const database = await done(indexedDB.open(name!));
      for (const store of database.objectStoreNames) {
        const objects = database.transaction(store).objectStore(store);
        const [keys, values] = [objects.getAllKeys(), objects.getAll()];
        add([await done(keys), await done(values)]);
      }
      database.close();
    }
    for (const name of await caches.keys()) {
      const cache = await caches.open(name);
      for (const request of await cache.keys()) {
        add([request.url, await (await cache.match(request))!.arrayBuffer()]);
      }
    }
    for await (const name of (await navigator.storage.getDirectory()).keys()) add(name);
    const bytes = new Uint8Array(await new Blob(parts).arrayBuffer());
    return btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(''));
  });
  return Buffer.from(base64, 'base64');
}

test('nothing readable on the disk or on the network', async ({ page, otherPage, thirdPage }) => {
  const sent: Buffer[] = [];
  const pages = [page, otherPage, thirdPage];
  for (const one of pages) {
    one.context().on('request', (request) => {
      sent.push(Buffer.from(`${request.method()} ${request.url()} `));
      sent.push(request.postDataBuffer() ?? Buffer.alloc(0));
    });
  }
  await evening(page, otherPage, thirdPage);
  const network = Buffer.concat(sent);
  // La preuve qu'on regarde au bon endroit.
  expect(network.includes('POST ')).toBe(true);
  expect(network.length).toBeGreaterThan(20_000);
  const disks = await Promise.all(pages.map(kept));
  for (const disk of disks) expect(disk.includes('owner ')).toBe(true);
  for (const place of [network, ...disks]) {
    expect(SECRETS.filter((secret) => place.includes(secret))).toEqual([]);
  }
});

test('a long evening stays fast', async ({ browser }) => {
  test.setTimeout(240_000);
  const address = await freeAddress();
  const data = await mkdtemp(inside(tmpdir(), 'soiree-'));
  const start = () =>
    startServer(address, {
      MESSAGERIE_WEB_DIR: fileURLToPath(new URL('../../dist', import.meta.url)),
      MESSAGERIE_DATA: data,
    });
  let stop = await start();
  const contexts = await Promise.all(
    [0, 1, 2].map(() => browser.newContext({ baseURL: `http://${address}` })),
  );
  try {
    const [page, otherPage, thirdPage] = await Promise.all(contexts.map((one) => one.newPage()));
    const both = [page!, otherPage!];
    const { id } = await join(page!, 'Léa');
    await join(otherPage!, 'Zoé');
    await befriend(page!, otherPage!);
    await expect(heading(page!, 'Zoé')).toBeVisible();
    // Du grain : ces photos pèsent autant que des vraies.
    const pictures = await Promise.all(
      Array.from({ length: 10 }, (_, n) => photo(page!, `IMG_${n}.jpg`, 1_600, 1_200, 4)),
    );
    for (let part = 1; part <= 5; part++) {
      await Promise.all(
        both.map(async (one) => {
          for (let n = 1; n <= 39; n++) await say(one, `${part}.${n}`);
          await choose(one, 'Photo ou vidéo', pictures);
          await say(one, `fin ${part}`);
        }),
      );
      for (const one of both) {
        await expect(message(one, `fin ${part}`)).toHaveCount(2, { timeout: 40_000 });
        await expect(one.getByText(/^Partira|^Enregistrement|^\d+ %$/)).toHaveCount(0);
      }
      // Le serveur compte les messages de chacun ; il les oublie en redémarrant.
      if (part < 5) {
        await stop();
        stop = await start();
      }
    }

    const opening = async (one: Page) => {
      await one.goto('/');
      await atHome(one);
      return one.evaluate(async () => {
        const started = performance.now();
        document.querySelector<HTMLAnchorElement>('a[href^="#discussion/"]')!.click();
        const visible = (element: Element) => {
          const { top, height } = element.getBoundingClientRect();
          return top + height / 2 > 0 && top + height / 2 < innerHeight;
        };
        // Les derniers messages, et les vraies photos à l'écran.
        const ready = () => {
          const last = [...document.querySelectorAll('.message')].at(-1);
          const images = [...document.querySelectorAll<HTMLImageElement>('.message img')];
          return (
            last?.textContent.includes('fin 5') &&
            visible(last) &&
            images.filter(visible).every((image) => image.complete && image.naturalWidth === 1_600)
          );
        };
        while (!ready()) await new Promise(requestAnimationFrame);
        return performance.now() - started;
      });
    };
    // Et sur un appareil qui n'a encore rien reçu.
    await logIn(thirdPage!, id, PASSWORD);
    await expect(thirdPage!.getByRole('link', { name: 'Zoé' })).toBeVisible();
    for (const one of [page!, thirdPage!]) {
      expect(await opening(one)).toBeLessThan(2_000);
    }

    // En remontant, on retrouve tout.
    const older = button(page!, 'Messages plus anciens');
    for (let shown = 100; shown <= 500; shown += 50) {
      await older.click();
      await expect(messages(page!)).toHaveCount(shown);
    }
    await expect(older).toBeHidden();
    await expect(message(page!, '1.1').first()).toBeVisible();
  } finally {
    await Promise.all(contexts.map((context) => context.close()));
    await stop();
    await rm(data, { recursive: true });
  }
});

test('a slow start says so', async ({ page }) => {
  const opening = page.getByText('Ouverture…');
  // D'abord la page seule, puis l'app, qui a déjà dessiné son enveloppe.
  const styled = () => page.waitForFunction(() => document.styleSheets.length > 0);
  const drawn = () => page.locator('#app svg').first().waitFor();
  for (const [slow, started] of [['**/assets/*.js', styled], ['**/*.wasm', drawn]] as const) {
    let arrive = () => {};
    const arrived = new Promise<void>((resolve) => (arrive = resolve));
    await page.route(slow, async (route) => {
      await arrived;
      await route.continue();
    });
    await page.goto('/', { waitUntil: 'commit' });
    await started();
    await expect(opening, slow).toBeVisible({ timeout: 3_000 });
    arrive();
    await expect(link(page, 'Créer un compte')).toBeVisible();
    await expect(opening, slow).toHaveCount(0);
    await page.unroute(slow);
  }
});

test('first load stays under 800 KB', async ({ page }) => {
  const sizes = new Map<string, Promise<number>>();
  page.context().on('requestfinished', (request) => {
    const size = request.sizes().then((all) => all.responseHeadersSize + all.responseBodySize);
    sizes.set(new URL(request.url()).pathname, size);
  });
  await page.goto('/');
  await expect(page.getByRole('link', { name: 'Créer un compte' })).toBeVisible();

  const loaded = await Promise.all(
    [...sizes].map(async ([path, size]) => [path, await size] as const),
  );
  expect(loaded.map(([path]) => path)).toContainEqual(expect.stringMatching(/\.wasm$/));
  const total = loaded.reduce((sum, [, size]) => sum + size, 0);
  expect(total, JSON.stringify(loaded)).toBeLessThan(LARGEST_FIRST_LOAD);
});
