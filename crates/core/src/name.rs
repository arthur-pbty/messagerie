//! Nom affiché aux amis. Plusieurs personnes peuvent avoir le même.

use crate::Error;

const LONGEST: usize = 40;

/// Retire les espaces autour, et refuse un nom vide, trop long ou trompeur.
pub(crate) fn check(name: &str) -> Result<&str, Error> {
    let name = name.trim();
    let is_shown = name.chars().any(|c| !is_invisible(c));
    let is_deceptive = name.chars().any(|c| c.is_control() || reverses_text(c));
    if !is_shown || is_deceptive || name.chars().count() > LONGEST {
        return Err(Error::InvalidName);
    }
    Ok(name)
}

/// Ces caractères retournent le texte qui suit, y compris hors du nom.
pub(crate) fn reverses_text(character: char) -> bool {
    matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Seuls, ils donneraient un nom qui paraît vide. Certains restent utiles au
/// milieu d'un nom, par exemple dans les emojis composés.
pub(crate) fn is_invisible(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            '\u{ad}' | '\u{115f}' | '\u{1160}' | '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{2064}'
                | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}'
        )
}
