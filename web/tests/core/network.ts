//! Coupures de réseau, commandées depuis les tests.

import type { BrowserCommand } from 'vitest/node';

/** Fait échouer les demandes dont l'adresse correspond, par exemple `**\/v1/**`. */
export const block: BrowserCommand<[pattern: string]> = ({ context }, pattern) =>
  context.route(pattern, (route) => route.abort());

export const unblock: BrowserCommand<[pattern: string]> = ({ context }, pattern) =>
  context.unroute(pattern);

declare module 'vitest/browser' {
  interface BrowserCommands {
    block: (pattern: string) => Promise<void>;
    unblock: (pattern: string) => Promise<void>;
  }
}
