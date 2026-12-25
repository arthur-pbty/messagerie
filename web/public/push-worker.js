// @ts-check
/// <reference lib="webworker" />
//! Prévient quand l'app est fermée. Le réveil est vide : c'est notre serveur qui dit si
//! c'est un message ou un appel. Ce fichier ne garde aucune page, et ne lit aucun message.
//!
//! Du JavaScript simple, à une adresse qui ne change jamais : Firefox n'accepte pas
//! encore de module ici.

const worker = /** @type {ServiceWorkerGlobalScope} */ (/** @type {unknown} */ (self));

/** Safari retire l'autorisation à un site qui se tait trois fois. */
const MUST_SHOW = !('chrome' in worker) && /AppleWebKit(?!.*Chrome)/.test(navigator.userAgent);

worker.addEventListener('install', () => void worker.skipWaiting());
worker.addEventListener('push', (event) => event.waitUntil(warn()));
worker.addEventListener('notificationclick', (event) => {
  event.notification.close();
  event.waitUntil(openApp());
});

const windows = () => worker.clients.matchAll({ type: 'window', includeUncontrolled: true });

async function warn() {
  const visible = (await windows()).some((one) => one.visibilityState === 'visible');
  if (visible && !MUST_SHOW) return;
  const call = await isCall().catch(() => false);
  if (!call) for (const old of await worker.registration.getNotifications({ tag: 'call' })) old.close();
  await worker.registration.showNotification(call ? 'Appel entrant' : 'Nouveau message', {
    tag: call ? 'call' : 'message',
    icon: '/icons/192.png',
    badge: '/icons/badge.png',
    lang: 'fr',
    requireInteraction: call,
  });
}

/** Sans réponse, ce sera « Nouveau message ». */
async function isCall() {
  const subscription = await worker.registration.pushManager.getSubscription();
  const { endpoint, keys } = subscription?.toJSON() ?? {};
  const response = await fetch('/v1/push/why', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ endpoint, auth: keys?.auth }),
    signal: AbortSignal.timeout(5_000),
  });
  return response.ok && (await response.json()).call === true;
}

async function openApp() {
  const [opened] = await windows();
  if (opened) await opened.focus();
  else await worker.clients.openWindow('/');
}
