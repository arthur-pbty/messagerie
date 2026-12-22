//! De vrais onglets : chacun a sa page et son Worker, et partage le reste.

import type { openClient } from '../../src/core/client.ts';

const tabs = new Set<HTMLIFrameElement>();

export interface Tab {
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
    openClient: client.openClient,
    close() {
      frame.remove();
      tabs.delete(frame);
    },
  };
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
