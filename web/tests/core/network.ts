//! Coupures de réseau, commandées depuis les tests.

import type { BrowserCommand } from 'vitest/node';

/** Fait échouer les demandes dont l'adresse correspond, par exemple `**\/v1/**`. */
export const block: BrowserCommand<[pattern: string]> = ({ context }, pattern) =>
  context.route(pattern, (route) => route.abort());

const held = new Map<string, Promise<void>>();

/** Laisse les demandes arriver au serveur, mais retient ses réponses. */
export const hold: BrowserCommand<[pattern: string]> = async ({ context }, pattern) => {
  let answered!: () => void;
  held.set(pattern, new Promise((resolve) => (answered = resolve)));
  await context.route(pattern, async (route) => {
    await route.fetch();
    answered();
  });
};

/** Attend qu'une réponse soit retenue. */
export const isHeld: BrowserCommand<[pattern: string]> = (_, pattern) => held.get(pattern);

export const unblock: BrowserCommand<[pattern: string]> = ({ context }, pattern) =>
  context.unroute(pattern);

declare module 'vitest/browser' {
  interface BrowserCommands {
    block: (pattern: string) => Promise<void>;
    hold: (pattern: string) => Promise<void>;
    isHeld: (pattern: string) => Promise<void>;
    unblock: (pattern: string) => Promise<void>;
  }
}
