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
