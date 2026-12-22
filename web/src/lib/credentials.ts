//! Gestionnaires de mots de passe.

type PasswordCredential = new (data: { id: string; name: string; password: string }) => Credential;

/**
 * Propose d'enregistrer l'ID avec le mot de passe. Sans cela, le navigateur
 * enregistrerait le nom, qui ne permet pas de se connecter.
 */
export function offerToSave(id: string, name: string, password: string): void {
  const { PasswordCredential } = window as { PasswordCredential?: PasswordCredential };
  if (!PasswordCredential) return;
  // Un refus ne change rien : l'ID est aussi montré à l'écran.
  navigator.credentials.store(new PasswordCredential({ id, name, password })).catch(() => {});
}
