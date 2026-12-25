//! Être prévenu quand l'app est fermée. Le service de notification est remplacé par un
//! faux : rien ne sort de l'ordinateur.

import type { BrowserContext, Worker } from '@playwright/test';
import { once } from 'node:events';
import { createServer, type AddressInfo } from 'node:net';
import { fileURLToPath } from 'node:url';
import { APP_NAME } from '../../src/lib/app.ts';
import { freeAddress, startServer } from '../server.ts';
import { test as base, expect, type Page } from './site.ts';
import { atHome, befriend, button, join, link, meet, openAccount, say } from './steps.ts';

const MESSAGERIE_WEB_DIR = fileURLToPath(new URL('../../dist', import.meta.url));

/** Ce que le serveur a voulu joindre, par un proxy qui ne laisse rien passer. */
const test = base.extend<object, { called: string[]; site: string }>({
  called: [({}, use) => use([]), { scope: 'worker' }],
  site: [
    async ({ called }, use) => {
      const proxy = createServer((socket) => {
        socket.on('error', () => {});
        let asked = '';
        // La demande peut arriver en plusieurs fois.
        socket.on('data', (part) => {
          asked += part;
          if (!asked.endsWith('\r\n\r\n')) return;
          called.push(asked.split('\r\n')[0]!);
          socket.end('HTTP/1.1 502 Bad Gateway\r\n\r\n');
        });
      }).listen(0, '127.0.0.1');
      await once(proxy, 'listening');
      const address = await freeAddress();
      const stop = await startServer(address, {
        MESSAGERIE_WEB_DIR,
        MESSAGERIE_TRUST_PROXY: 'oui',
        MESSAGERIE_SITE: 'https://messagerie.example',
        HTTPS_PROXY: `http://127.0.0.1:${(proxy.address() as AddressInfo).port}`,
      });
      await use(`http://${address}`);
      await stop();
      proxy.close();
    },
    { scope: 'worker' },
  ],
});

const CALLED = 'CONNECT fcm.googleapis.com:443 HTTP/1.1';
const TURN_ON = 'Me prévenir sur cet appareil';
const TURN_OFF = 'Ne plus me prévenir';

/** Le navigateur accepte, et son abonnement survit au rechargement de la page. */
async function canSubscribe(context: BrowserContext, endpoint: string): Promise<void> {
  await context.grantPermissions(['notifications']);
  await context.addInitScript((endpoint) => {
    const NAME = 'faux-abonnement';
    const read = () => {
      const key = localStorage.getItem(NAME);
      if (key === null) return null;
      const applicationServerKey = Uint8Array.from(JSON.parse(key)).buffer;
      return {
        toJSON: () => ({ endpoint, keys: { auth: 'secret' } }),
        options: { applicationServerKey },
        unsubscribe: async () => (localStorage.removeItem(NAME), true),
      } as unknown as PushSubscription;
    };
    PushManager.prototype.getSubscription = async () => read();
    PushManager.prototype.subscribe = async (options) => {
      const key = options!.applicationServerKey as Uint8Array;
      localStorage.setItem(NAME, JSON.stringify([...key]));
      return read()!;
    };
    // Accordé par l'essai, mais pas encore demandé.
    if (!localStorage.getItem('deja-demande')) {
      let answer: NotificationPermission = 'default';
      Object.defineProperty(Notification, 'permission', { get: () => answer });
      Notification.requestPermission = async () => {
        localStorage.setItem('deja-demande', 'oui');
        return (answer = 'granted');
      };
    }
  }, endpoint);
}

/** Réveille l'app fermée, comme le ferait le service de notification. */
async function wake(page: Page, worker: Worker): Promise<{ title: string; tag: string }[]> {
  const { origin } = new URL(worker.url());
  const devtools = await page.context().newCDPSession(page);
  const found = new Promise<string>((resolve) =>
    devtools.on('ServiceWorker.workerRegistrationUpdated', ({ registrations }) => {
      const ours = registrations.find((one) => one.scopeURL.startsWith(origin));
      if (ours) resolve(ours.registrationId);
    }),
  );
  await devtools.send('ServiceWorker.enable');
  const registrationId = await found;
  await devtools.send('ServiceWorker.deliverPushMessage', { origin, registrationId, data: '' });
  await devtools.detach();
  await page.waitForTimeout(500);
  return shown(worker);
}

const shown = (worker: Worker) =>
  worker.evaluate(async () => {
    const { registration } = self as unknown as { registration: ServiceWorkerRegistration };
    return (await registration.getNotifications()).map(({ title, tag }) => ({ title, tag }));
  });

test('proposé une fois après le premier ami, puis un message prévient', async ({
  page,
  otherPage,
  called,
}) => {
  await canSubscribe(otherPage.context(), 'https://fcm.googleapis.com/fcm/send/zoe');
  await join(page, 'Léa');
  await join(otherPage, 'Zoé');
  await expect(button(otherPage, TURN_ON)).toHaveCount(0);
  await befriend(page, otherPage);
  await otherPage.goto('/#accueil');
  await button(otherPage, TURN_ON).click();
  await expect(button(otherPage, TURN_ON)).toHaveCount(0);

  called.length = 0;
  await say(page, 'coucou');
  await expect.poll(() => called).toEqual([CALLED]);

  // Toujours vrai en rouvrant l'app, jusqu'à ce que la personne n'en veuille plus.
  await otherPage.reload();
  await openAccount(otherPage, 'Zoé');
  await button(otherPage, TURN_OFF).click();
  await expect(button(otherPage, TURN_ON)).toBeVisible();
  called.length = 0;
  await say(page, 'encore');
  await otherPage.waitForTimeout(2_500);
  expect(called).toEqual([]);
  await otherPage.goto('/#accueil');
  await expect(button(otherPage, TURN_ON)).toHaveCount(0);
});

test('« Plus tard » ne redemande pas', async ({ page, otherPage }) => {
  await canSubscribe(page.context(), 'https://fcm.googleapis.com/fcm/send/plus-tard');
  await meet(page, otherPage);
  await page.goto('/#accueil');
  await button(page, 'Plus tard').click();
  await expect(button(page, TURN_ON)).toHaveCount(0);
  await page.reload();
  await atHome(page);
  await expect(link(page, 'Mon compte')).toBeVisible();
  await expect(button(page, TURN_ON)).toHaveCount(0);
  await openAccount(page);
  await expect(button(page, TURN_ON)).toBeVisible();
});

test("app fermée : dit si c'est un message ou un appel, et rien d'autre", async ({ page }) => {
  const endpoint = 'https://fcm.googleapis.com/fcm/send/reveil';
  await canSubscribe(page.context(), endpoint);
  await join(page, 'Léa');
  await openAccount(page);
  await button(page, TURN_ON).click();
  await expect(button(page, TURN_OFF)).toBeVisible();
  const [worker] = page.context().serviceWorkers();
  await worker!.evaluate((endpoint) => {
    PushManager.prototype.getSubscription = async () => 
      ({ toJSON: () => ({ endpoint, keys: { auth: 'secret' } }) }) as unknown as PushSubscription;
  }, endpoint);

  expect(await wake(page, worker!), "l'app est sous les yeux").toEqual([]);

  await page.goto('about:blank');
  expect(await wake(page, worker!)).toEqual([{ title: 'Nouveau message', tag: 'message' }]);
  let call = true;
  await page.context().route('**/v1/push/why', (route) => {
    expect(route.request().postDataJSON()).toEqual({ endpoint, auth: 'secret' });
    return route.fulfill({ json: { call } });
  });
  expect(await wake(page, worker!)).toContainEqual({ title: 'Appel entrant', tag: 'call' });
  call = false;
  expect(await wake(page, worker!), "l'appel est fini").toEqual([
    { title: 'Nouveau message', tag: 'message' },
  ]);

  // Revenir dans l'app suffit : il n'y a plus rien à annoncer.
  await page.goto('/');
  await expect.poll(() => shown(worker!)).toEqual([]);
});

test('se déconnecter arrête les notifications', async ({ page }) => {
  await canSubscribe(page.context(), 'https://fcm.googleapis.com/fcm/send/sortie');
  await join(page, 'Léa');
  await openAccount(page);
  await button(page, TURN_ON).click();
  await expect(button(page, TURN_OFF)).toBeVisible();
  await button(page, 'Se déconnecter').click();
  await page.getByRole('dialog').getByRole('button', { name: 'Se déconnecter' }).click();
  await expect(link(page, 'Créer un compte')).toBeVisible();
  await expect.poll(() => page.evaluate(() => localStorage.getItem('faux-abonnement'))).toBe(null);
});

test.describe('sur iPhone', () => {
  test.use({
    userAgent:
      'Mozilla/5.0 (iPhone; CPU iPhone OS 26_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1',
  });
  test("dit d'ajouter l'app à l'écran d'accueil", async ({ page }) => {
    await page.addInitScript(() => Reflect.deleteProperty(window, 'PushManager'));
    await join(page, 'Léa');
    await openAccount(page);
    await expect(page.getByText("Sur l'écran d'accueil")).toBeVisible();
    await expect(button(page, TURN_ON)).toHaveCount(0);
  });
});

test("un refus du navigateur s'explique", async ({ page }) => {
  await page.addInitScript(() =>
    Object.defineProperty(Notification, 'permission', { get: () => 'denied' }),
  );
  await join(page, 'Léa');
  await openAccount(page);
  await expect(page.getByText('Ton navigateur bloque les notifications')).toBeVisible();
});

test("l'app peut s'installer", async ({ page, request }) => {
  await page.goto('/');
  const address = await page.locator('link[rel=manifest]').getAttribute('href');
  const manifest = await (await request.get(address!)).json();
  expect(manifest).toMatchObject({ name: APP_NAME, start_url: '/', display: 'standalone' });
  const touch = await page.locator('link[rel=apple-touch-icon]').getAttribute('href');
  for (const src of [touch, ...manifest.icons.map((icon: { src: string }) => icon.src)]) {
    const icon = await request.get(src);
    expect(icon.headers()['content-type'], src).toMatch(/^image\//);
  }
});
