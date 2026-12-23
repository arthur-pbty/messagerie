//! Le réseau, observé et coupé depuis les tests.

import type { BrowserCommand } from 'vitest/node';

/** Fait échouer les demandes dont l'adresse correspond, par exemple `**\/v1/**`. */
export const block: BrowserCommand<[pattern: string]> = ({ context }, pattern) => {
  failures = 0;
  return context.route(pattern, (route) => {
    failures++;
    return route.abort();
  });
};

let failures = 0;

/** Combien de demandes ont échoué depuis la dernière coupure. */
export const blocked: BrowserCommand<[]> = () => failures;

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

let requests: string[] | undefined;

/** Les adresses demandées au serveur depuis la dernière fois. */
export const requested: BrowserCommand<[]> = ({ context }) => {
  if (!requests) {
    context.on('request', (request) => {
      const { pathname } = new URL(request.url());
      if (pathname.startsWith('/v1/')) requests?.push(pathname);
    });
  }
  const since = requests ?? [];
  requests = [];
  return since;
};

declare module 'vitest/browser' {
  interface BrowserCommands {
    block: (pattern: string) => Promise<void>;
    blocked: () => Promise<number>;
    hold: (pattern: string) => Promise<void>;
    isHeld: (pattern: string) => Promise<void>;
    requested: () => Promise<string[]>;
    unblock: (pattern: string) => Promise<void>;
  }
}
