//! Les gestes communs à tous les parcours.

import type { Browser } from '@playwright/test';
import { expect, type Locator, type Page } from './site.ts';

export const PASSWORD = 'trois chats dorment';
export const NEW_PASSWORD = 'quatre chiens courent';

export const heading = (page: Page, name: string) => page.getByRole('heading', { level: 1, name });
export const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
export const link = (page: Page, name: string) => page.getByRole('link', { name, exact: true });
export const field = (page: Page, name: string) => page.getByRole('textbox', { name, exact: true });

export async function signUp(page: Page, name = 'Léa'): Promise<{ id: string; code: string }> {
  await page.goto('/#inscription');
  await field(page, 'Ton nom').fill(name);
  await field(page, 'Mot de passe').fill(PASSWORD);
  await button(page, 'Créer mon compte').click();
  return toWriteDown(page);
}

/** Un compte prêt à servir. */
export async function join(page: Page, name: string): Promise<{ id: string; code: string }> {
  const written = await signUp(page, name);
  await confirmCode(page);
  await atHome(page);
  return written;
}

export async function atHome(page: Page): Promise<void> {
  await expect(heading(page, 'Discussions')).toBeVisible();
}

export async function openAccount(page: Page, name = 'Léa'): Promise<void> {
  await link(page, 'Mon compte').click();
  await expect(heading(page, name)).toBeVisible();
}

export async function createLink(page: Page): Promise<string> {
  await link(page, 'Ajouter un ami').click();
  await expect(field(page, 'Ton lien')).toHaveValue(/#ami\//);
  return field(page, 'Ton lien').inputValue();
}

/** Deux personnes connectées deviennent amies. Chacune voit ensuite l'autre. */
export async function befriend(inviter: Page, invited: Page): Promise<void> {
  await invited.goto(await createLink(inviter));
  await button(invited, 'Accepter').click();
}

/** Les deux personnes ont un compte, sont amies, et regardent leur discussion. */
export async function meet(
  one: Page,
  other: Page,
  names: readonly [string, string] = ['Léa', 'Zoé'],
): Promise<void> {
  await join(one, names[0]);
  await join(other, names[1]);
  await befriend(one, other);
  await expect(heading(one, names[1])).toBeVisible();
  await expect(heading(other, names[0])).toBeVisible();
}

export async function say(page: Page, text: string): Promise<void> {
  await field(page, 'Ton message').fill(text);
  await page.keyboard.press('Enter');
}

export const log = (page: Page) => page.getByRole('log');

export async function toWriteDown(page: Page): Promise<{ id: string; code: string }> {
  await expect(heading(page, 'Note ton ID et ton code de secours')).toBeVisible();
  const shown = (term: string) =>
    page.locator('dt', { hasText: term }).locator('+ dd').innerText();
  const code = (await shown('Ton code de secours')).trim().replace(/\s+/g, '-');
  return { id: (await shown('Ton ID')).trim(), code };
}

export async function confirmCode(page: Page): Promise<void> {
  await page.getByLabel("J'ai noté mon ID et mon code de secours").check();
  await button(page, 'Continuer').click();
}

export async function logIn(page: Page, id: string, password: string): Promise<void> {
  await page.goto('/#connexion');
  await field(page, 'Ton ID').fill(id);
  await field(page, 'Mot de passe').fill(password);
  await button(page, 'Se connecter').click();
}

/** Un téléphone, dans son propre navigateur. */
export async function phone(browser: Browser, baseURL: string | undefined): Promise<Page> {
  const context = await browser.newContext({
    baseURL,
    extraHTTPHeaders: { 'x-forwarded-for': '198.51.100.8' },
    viewport: { width: 390, height: 740 },
    hasTouch: true,
    isMobile: true,
  });
  return context.newPage();
}

/** Avance avec Tab jusqu'à l'élément, qui doit alors se voir. */
export async function tabTo(target: Locator): Promise<void> {
  await target.waitFor();
  for (let presses = 0; presses < 15; presses++) {
    await target.page().keyboard.press('Tab');
    // Le cadre d'un champ entoure aussi son bouton « Afficher ».
    const outlines = await target.evaluate((element) =>
      element === document.activeElement
        ? [element, element.parentElement!].map((e) => getComputedStyle(e).outlineStyle)
        : null,
    );
    if (outlines === null) continue;
    expect(outlines, 'le focus doit se voir').toContain('solid');
    return;
  }
  throw new Error(`${target} est inaccessible au clavier`);
}

export async function fits(page: Page): Promise<void> {
  const overflowing = await page.evaluate(() =>
    [...document.querySelectorAll('main *')]
      .filter((element) => element.getBoundingClientRect().right > innerWidth)
      .map((element) => element.outerHTML.slice(0, 120)),
  );
  expect(overflowing).toEqual([]);
  const { scrollWidth, clientWidth } = await page.evaluate(() => {
    const { scrollWidth, clientWidth } = document.documentElement;
    return { scrollWidth, clientWidth };
  });
  expect(scrollWidth).toBe(clientWidth);
}
