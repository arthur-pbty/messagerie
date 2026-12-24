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

class Hold {
  answer!: () => void;
  release!: () => void;
  readonly answered = new Promise<void>((resolve) => (this.answer = resolve));
  readonly released = new Promise<void>((resolve) => (this.release = resolve));
  repaired = false;
}
const holds = new Map<string, Hold>();

/** Laisse les demandes arriver au serveur, mais retient ses réponses. */
export const hold: BrowserCommand<[pattern: string]> = async ({ context }, pattern) => {
  const hold = new Hold();
  holds.set(pattern, hold);
  await context.route(pattern, async (route) => {
    if (hold.repaired) return route.continue();
    const response = await route.fetch();
    hold.answer();
    await hold.released;
    await route.fulfill({ response });
  });
};

/** Attend qu'une réponse soit retenue. */
export const isHeld: BrowserCommand<[pattern: string]> = (_, pattern) =>
  holds.get(pattern)?.answered;

/** Les réponses retenues arrivent enfin. */
export const release: BrowserCommand<[pattern: string]> = (_, pattern) =>
  holds.get(pattern)?.release();

/** Les réponses déjà retenues le restent, les suivantes passent. */
export const repair: BrowserCommand<[pattern: string]> = (_, pattern) => {
  holds.get(pattern)!.repaired = true;
};

/** Tout passe à nouveau, même ce qui était retenu. */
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
    release: (pattern: string) => Promise<void>;
    repair: (pattern: string) => Promise<void>;
    requested: () => Promise<string[]>;
    unblock: (pattern: string) => Promise<void>;
  }
}
