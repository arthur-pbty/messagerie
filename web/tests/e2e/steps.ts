//! Les gestes communs à tous les parcours.

import { expect, type Page } from './site.ts';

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
