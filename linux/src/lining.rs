//! La doublure de l'enveloppe, comme celles qui cachent le contenu d'une lettre. Elle est
//! dessinée à partir de l'ID : chaque caractère donne une colonne de cinq carreaux, un par
//! bit. Deux personnes du même nom n'ont pas la même.

/// Le même que dans crates/proto/src/code.rs.
const ALPHABET: &str = "23456789ABCDEFGHJKMNPQRSTVWXYZ";
pub const ROWS: usize = 5;
pub const COLUMNS: usize = 8;

/// Quand il n'y a pas encore de compte.
pub const EXAMPLE_ID: &str = "K7Q4-9MTX";

/// L'orientation de chaque carreau, colonne par colonne.
pub fn tiles(id: &str) -> Vec<bool> {
    id.chars()
        .filter_map(|letter| ALPHABET.find(letter))
        .flat_map(|value| (0..ROWS).map(move |bit| value >> bit & 1 == 1))
        .collect()
}

const SIZE: f64 = 24.;

/// Des arcs autour de deux coins opposés, qui se raccordent d'un carreau à l'autre, en
/// langage de tracé SVG. Un dessin entier est au milieu : le rabat est le même dans toutes
/// les fenêtres.
pub fn draw(tiles: &[bool], width: f64, height: f64) -> String {
    let across = COLUMNS as f64 * SIZE;
    let left = (width / 2.) % across - across;
    let mut path = String::new();
    for column in 0..((width - left) / SIZE).ceil() as usize {
        for row in 0..(height / SIZE).ceil() as usize {
            let turned = tiles.get(column % COLUMNS * ROWS + row % ROWS).copied().unwrap_or(false);
            let (x, y) = (left + column as f64 * SIZE, row as f64 * SIZE);
            let (far, low) = (x + SIZE, y + SIZE);
            for r in [SIZE / 3., 2. * SIZE / 3.] {
                path += &if turned {
                    format!(
                        "M{},{y}A{r},{r} 0 0 1 {x},{}M{far},{}A{r},{r} 0 0 0 {},{low}",
                        x + r,
                        y + r,
                        low - r,
                        far - r
                    )
                } else {
                    format!(
                        "M{},{y}A{r},{r} 0 0 0 {far},{}M{x},{}A{r},{r} 0 0 1 {},{low}",
                        far - r,
                        y + r,
                        low - r,
                        x + r
                    )
                };
            }
        }
    }
    path
}
