//! De quoi suivre un appel dans les essais.

import type { BrowserContext } from '@playwright/test';
import { expect, type Page } from './site.ts';
import { button } from './steps.ts';

type Watched = typeof globalThis & { tracks: MediaStreamTrack[]; links: RTCPeerConnection[] };

/** De quoi savoir si le micro est rendu, et si le son et l'image arrivent. */
export async function watch(context: BrowserContext, by: RTCIceTransportPolicy = 'all'): Promise<void> {
  await context.addInitScript((iceTransportPolicy) => {
    const watched = window as unknown as Watched;
    watched.tracks = [];
    watched.links = [];
    const devices = navigator.mediaDevices;
    const original = devices.getUserMedia.bind(devices);
    devices.getUserMedia = async (constraints) => {
      const stream = await original(constraints);
      watched.tracks.push(...stream.getTracks());
      return stream;
    };
    const Real = RTCPeerConnection;
    window.RTCPeerConnection = class extends Real {
      constructor(configuration?: RTCConfiguration) {
        super({ ...configuration, iceTransportPolicy });
        watched.links.push(this);
      }
    };
  }, by);
}

/** Combien de micros et de caméras sont ouverts. */
export const open = (page: Page) =>
  page.evaluate(
    () => (window as unknown as Watched).tracks.filter(({ readyState }) => readyState === 'live').length,
  );

export const received = (page: Page, kind: 'audio' | 'video') =>
  page.evaluate(async (kind) => {
    const stats = [...(await (window as unknown as Watched).links.at(-1)!.getStats()).values()];
    return stats.find((stat) => stat.type === 'inbound-rtp' && stat.kind === kind)?.bytesReceived ?? 0;
  }, kind);

export async function hears(page: Page, kind: 'audio' | 'video' = 'audio'): Promise<void> {
  const before = await received(page, kind);
  await expect.poll(() => received(page, kind)).toBeGreaterThan(before + 1_000);
}

export const calling = (page: Page, name: string) =>
  page.getByRole('dialog', { name: `Appel avec ${name}`, exact: true });
export const ringing = (page: Page) => page.getByRole('alertdialog');
export const timer = (page: Page) => page.getByRole('timer');

export async function talk(lea: Page, zoe: Page, kind: 'Appeler' | 'Visio' = 'Appeler'): Promise<void> {
  await button(lea, kind).click();
  await button(zoe, 'Répondre').click();
  for (const page of [lea, zoe]) await expect(timer(page)).toBeVisible();
}
