use unicode_segmentation::UnicodeSegmentation;

/// Proposés pour réagir, les mêmes partout.
pub const USUAL: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

/// Un emoji, et un seul. Le moteur vérifie aussi, à sa façon.
pub fn is_one(text: &str) -> bool {
    text.graphemes(true).count() == 1 && text.chars().any(is_drawn)
}

/// Les symboles d'Unicode, et le carré qui entoure un chiffre.
fn is_drawn(one: char) -> bool {
    matches!(one,
        '©' | '®' | '‼' | '⁉' | '\u{20E3}' | '\u{2100}'..='\u{2BFF}' | '〰' | '〽' | '㊗' | '㊙'
        | '\u{1F000}'..='\u{1FAFF}')
}
