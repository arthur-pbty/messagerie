//! Les boîtes qui passent devant tout.

/**
 * À mettre en `out:` : ferme la boîte avant que Svelte la retire de la page. Le clavier
 * retourne où il était, même dans une autre boîte.
 */
export function closing(dialog: HTMLDialogElement): { duration: number } {
  dialog.close();
  putCaretBack();
  return { duration: 0 };
}

/**
 * Après une boîte où un bouton a été touché, Chrome rend le clavier au champ mais laisse
 * le curseur ailleurs : ce qu'on tape se perd.
 */
export function putCaretBack(): void {
  const field = document.activeElement;
  if (!(field instanceof HTMLTextAreaElement || field instanceof HTMLInputElement)) return;
  // Une date, par exemple, n'a pas de curseur.
  if (field.selectionStart === null) return;
  field.setSelectionRange(field.selectionStart, field.selectionEnd);
}
