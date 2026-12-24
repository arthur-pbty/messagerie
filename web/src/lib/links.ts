//! Les liens dans un message.

/** Ni espace, ni chevron, ni caractère qui retourne le sens de l'écriture. */
const CANDIDATE = /(?<![\p{L}\p{N}])https?:\/\/[^\s<>"«»‪-‮⁦-⁩]+/giu;
const PUNCTUATION = '.,;:!?…\'’*_';
const BRACKETS: Record<string, string> = { ')': '(', ']': '[', '}': '{' };

export type Part = string | { href: string };

/** Le texte découpé : ce qui n'est pas un lien reste tel quel. */
export function parts(text: string): Part[] {
  const found: Part[] = [];
  let done = 0;
  for (const { 0: candidate, index } of text.matchAll(CANDIDATE)) {
    const href = withoutEnd(candidate);
    if (!URL.canParse(href)) continue;
    if (index > done) found.push(text.slice(done, index));
    found.push({ href });
    done = index + href.length;
  }
  if (done < text.length) found.push(text.slice(done));
  return found;
}

/** La ponctuation de la phrase, ou la parenthèse qui entoure le lien, n'en est pas. */
function withoutEnd(link: string): string {
  const count = new Map<string, number>();
  for (const letter of link) count.set(letter, (count.get(letter) ?? 0) + 1);
  const many = (letter: string) => count.get(letter) ?? 0;
  let end = link.length;
  for (; end > 0; end--) {
    const last = link[end - 1]!;
    const opening = BRACKETS[last];
    if (opening ? many(last) <= many(opening) : !PUNCTUATION.includes(last)) break;
    count.set(last, many(last) - 1);
  }
  return link.slice(0, end);
}
