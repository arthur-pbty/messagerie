//! La doublure de l'enveloppe, comme celles qui cachent le contenu d'une lettre.
//!
//! Elle est dessinée à partir de l'ID : chaque caractère donne une colonne de
//! cinq carreaux, un par bit. Deux personnes du même nom n'ont pas la même.

/** Le même que dans crates/proto/src/code.rs. */
const ALPHABET = '23456789ABCDEFGHJKMNPQRSTVWXYZ';
const ROWS = 5;
const COLUMNS = 8;
const SIZE = 24;

export const WIDTH = COLUMNS * SIZE;
export const HEIGHT = ROWS * SIZE;

/** L'orientation de chaque carreau, colonne par colonne. */
export function tiles(id: string): boolean[] {
  return [...id.replace('-', '')].flatMap((character) => {
    const value = ALPHABET.indexOf(character);
    return Array.from({ length: ROWS }, (_, bit) => ((value >> bit) & 1) === 1);
  });
}

/** Des arcs autour de deux coins opposés, qui se raccordent d'un carreau à l'autre. */
export function draw(tiles: boolean[]): string {
  return tiles.map((turned, index) => {
    const x = Math.floor(index / ROWS) * SIZE;
    const y = (index % ROWS) * SIZE;
    return [SIZE / 3, (2 * SIZE) / 3].map((r) => {
      const [far, low] = [x + SIZE, y + SIZE];
      return turned
        ? `M${x + r} ${y}A${r} ${r} 0 0 1 ${x} ${y + r}M${far} ${low - r}A${r} ${r} 0 0 0 ${far - r} ${low}`
        : `M${far - r} ${y}A${r} ${r} 0 0 0 ${far} ${y + r}M${x} ${low - r}A${r} ${r} 0 0 1 ${x + r} ${low}`;
    });
  }).flat().join('');
}
