//! Codes faits pour être lus, recopiés et retapés par une personne.

use rand::{Rng, rngs::OsRng};

/// Sans 0 et O, 1, I et L, ni U : rien ne se confond à la lecture.
pub const ALPHABET: &[u8; 30] = b"23456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Tire un code au hasard, chaque caractère ayant la même chance de sortir.
pub fn random<const N: usize>() -> [u8; N] {
    std::array::from_fn(|_| ALPHABET[OsRng.gen_range(0..ALPHABET.len())])
}

/// Lit un code tapé ou collé : la casse, les espaces et les tirets ne comptent pas.
pub fn parse<const N: usize>(text: &str) -> Option<[u8; N]> {
    let mut code = [0; N];
    let mut length = 0;
    for character in text.chars().filter(|c| !is_separator(*c)) {
        let byte = u8::try_from(character.to_ascii_uppercase()).ok()?;
        if !ALPHABET.contains(&byte) {
            return None;
        }
        *code.get_mut(length)? = byte;
        length += 1;
    }
    (length == N).then_some(code)
}

/// Présente un code par groupes de quatre : « K7Q4-9MTX ».
pub fn grouped(code: &[u8]) -> String {
    let groups: Vec<_> = code.chunks(4).map(String::from_utf8_lossy).collect();
    groups.join("-")
}

/// Les claviers de téléphone remplacent souvent le tiret, et un copier-coller
/// peut ajouter des caractères invisibles.
fn is_separator(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            '-' | '\u{00ad}' | '\u{200b}'..='\u{200d}' | '\u{2010}'..='\u{2015}' | '\u{2212}'
                | '\u{fe58}' | '\u{fe63}' | '\u{feff}' | '\u{ff0d}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_shown_in_groups_of_four() {
        assert_eq!(grouped(b"K7Q49MTX"), "K7Q4-9MTX");
        assert_eq!(grouped(b"ABCDEFGHJKMN"), "ABCD-EFGH-JKMN");
    }

    #[test]
    fn invisible_characters_from_copy_and_paste_are_ignored() {
        assert_eq!(parse::<8>("\u{feff}K7Q4\u{00a0}\u{2011}9M\u{200b}TX\n"), Some(*b"K7Q49MTX"));
    }

    #[test]
    fn characters_that_look_alike_are_refused() {
        for look_alike in ["0", "O", "1", "I", "L", "U"] {
            assert_eq!(parse::<8>(&format!("K7Q49MT{look_alike}")), None, "{look_alike}");
        }
    }

    #[test]
    fn every_character_can_come_out() {
        let drawn: std::collections::HashSet<u8> = random::<4_000>().into_iter().collect();
        assert_eq!(drawn.len(), 30);
    }
}
