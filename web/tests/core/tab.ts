//! De vrais onglets : chacun a sa page et son Worker, et partage le reste.

import type { openClient } from '../../src/core/client.ts';
import type { Client } from '../../src/core/types.ts';

const tabs = new Set<HTMLIFrameElement>();

export interface Tab {
  window: Window;
  openClient: typeof openClient;
  close(): void;
}

export async function openTab(): Promise<Tab> {
  const frame = document.createElement('iframe');
  frame.src = '/tests/core/tab.html';
  tabs.add(frame);
  await new Promise((resolve) => {
    frame.onload = resolve;
    document.body.append(frame);
  });
  const page = frame.contentWindow as unknown as typeof globalThis;
  const client: Pick<Tab, 'openClient'> = await page.eval(`import('/src/core/client.ts')`);
  return {
    window: frame.contentWindow!,
    openClient: client.openClient,
    close() {
      frame.remove();
      tabs.delete(frame);
    },
  };
}

export async function ready(tab: Tab): Promise<Client> {
  const opened = await tab.openClient();
  if (opened.status !== 'ready') throw new Error("l'app est ouverte dans un autre onglet");
  return opened.client;
}

/** Rend de quoi prendre la main sur l'onglet qui tient le compte. */
export async function waiting(tab: Tab): Promise<() => Promise<Client>> {
  const opened = await tab.openClient();
  if (opened.status !== 'elsewhere') throw new Error('aucun autre onglet ne tient le compte');
  return opened.takeOver;
}

/** Repart d'un navigateur neuf. */
export async function resetBrowser(): Promise<void> {
  for (const frame of tabs) frame.remove();
  tabs.clear();
  for (const { name } of await indexedDB.databases()) {
    const deletion = indexedDB.deleteDatabase(name!);
    await new Promise((resolve, reject) => {
      deletion.onsuccess = resolve;
      deletion.onerror = reject;
    });
  }
}
