//! Les appels par le relais, comme entre deux réseaux qui ne se joignent pas. Couper le
//! relais, c'est couper le réseau.

import { fileURLToPath } from 'node:url';
import { hasRelay, Relay } from '../relay.ts';
import { freeAddress, startServer } from '../server.ts';
import { expect, test as base, type Page } from './site.ts';
import { calling, hears, open, talk, watch } from './calls.ts';
import { button, meet, messages } from './steps.ts';

const test = base.extend<{}, { relay: Relay }>({
  relay: [
    async ({}, use) => {
      const relay = await Relay.start();
      await use(relay);
      await relay.stop();
    },
    { scope: 'worker' },
  ],
  site: [
    async ({ relay }, use) => {
      const address = await freeAddress();
      const stop = await startServer(address, {
        MESSAGERIE_WEB_DIR: fileURLToPath(new URL('../../dist', import.meta.url)),
        MESSAGERIE_TRUST_PROXY: 'oui',
        MESSAGERIE_RELAY: relay.url,
        MESSAGERIE_RELAY_SECRET: relay.secret,
      });
      await use(`http://${address}`);
      await stop();
    },
    { scope: 'worker' },
  ],
});

test.skip(!hasRelay, "le relais n'est pas là : `make relay` le télécharge");
// Un seul relais, que ces essais coupent.
test.describe.configure({ mode: 'serial' });

test.beforeEach(async ({ page, otherPage }) => {
  for (const one of [page, otherPage]) {
    await one.context().grantPermissions(['microphone', 'camera']);
    await watch(one.context(), 'relay');
  }
});

const interrupted = async (...pages: Page[]) => {
  for (const page of pages) {
    await expect(page.getByRole('status').getByText('Connexion coupée')).toBeVisible();
  }
};

test('the call goes through the relay', async ({ page: lea, otherPage: zoe }) => {
  await meet(lea, zoe);
  await talk(lea, zoe, 'Visio');
  await Promise.all([hears(lea), hears(zoe), hears(lea, 'video'), hears(zoe, 'video')]);
});

test('the relay refuses a stranger', async ({ page, relay }) => {
  await page.goto('/');
  const passes = (server: RTCIceServer) =>
    page.evaluate(async (server) => {
      const link = new RTCPeerConnection({ iceServers: [server], iceTransportPolicy: 'relay' });
      link.createDataChannel('');
      const found: unknown[] = [];
      const searched = new Promise<void>((resolve) => {
        link.onicecandidate = ({ candidate }) => {
          if (candidate?.candidate) found.push(candidate);
          else resolve();
        };
      });
      await link.setLocalDescription();
      await searched;
      link.close();
      return found.length > 0;
    }, server);
  const now = Math.floor(Date.now() / 1_000);
  expect(await passes(relay.access(now + 60))).toBe(true);
  expect(await passes(relay.access(now - 60))).toBe(false);
  expect(await passes({ ...relay.access(now + 60), credential: 'autre' })).toBe(false);
  expect(await passes({ ...relay.access(now + 60), username: `${now + 9_999}:essai` })).toBe(false);
});

test('the relay is no door to the home network', async ({ relay }) => {
  const home = ['10.10.0.1', '192.168.1.1', '172.16.0.1', '127.0.0.2', '169.254.169.254', '100.64.0.1'];
  const refused = Object.fromEntries(home.map((address) => [address, 403]));
  // Une adresse d'Internet passe. Elle n'appartient à personne, et rien ne part.
  const outside = '203.0.113.77';
  expect(await relay.permits([...home, outside])).toEqual({ ...refused, [outside]: 0 });
});

test('a lost network comes back, and the call goes on', async ({
  page: lea,
  otherPage: zoe,
  relay,
}) => {
  await meet(lea, zoe);
  await talk(lea, zoe);
  await relay.cut();
  await interrupted(lea, zoe);
  await relay.resume();
  for (const page of [lea, zoe]) await expect(page.getByText('Connexion coupée')).toHaveCount(0);
  await Promise.all([hears(lea), hears(zoe)]);
  await button(lea, 'Couper le micro').click();
  await expect(calling(zoe, 'Léa')).toContainText('Léa a coupé son micro');
  await button(zoe, 'Raccrocher').click();
  await expect(calling(lea, 'Zoé')).toContainText('Appel terminé');
});

test('a network lost for good ends the call on both sides', async ({
  page: lea,
  otherPage: zoe,
  relay,
}) => {
  await meet(lea, zoe);
  await talk(lea, zoe);
  await relay.cut();
  await interrupted(lea, zoe);
  for (const [page, name] of [[lea, 'Zoé'], [zoe, 'Léa']] as const) {
    await expect(calling(page, name)).toContainText("L'appel a été coupé", { timeout: 40_000 });
    expect(await open(page)).toBe(0);
    await expect(messages(page)).toContainText(/Appel, \d+\ss/);
  }
  await relay.resume();
});
