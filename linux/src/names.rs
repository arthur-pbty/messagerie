//! Le nom d'un fichier reçu. Il vient de l'ami, ou de quelqu'un qui a pris sa place.

/// À l'écran. Un caractère invisible peut retourner le texte et cacher la vraie fin du nom.
pub fn shown(told: &str) -> String {
    let visible = told.chars().filter(|&one| !is_invisible(one));
    visible.map(|one| if breaks(one) { '_' } else { one }).collect()
}

fn breaks(one: char) -> bool {
    one.is_control() || matches!(one, '\u{2028}' | '\u{2029}')
}

/// La catégorie « Format » d'Unicode, sans U+200D : il colle les morceaux d'un émoji, et ne
/// cache rien.
fn is_invisible(one: char) -> bool {
    matches!(one,
        '\u{AD}' | '\u{600}'..='\u{605}' | '\u{61C}' | '\u{6DD}' | '\u{70F}' | '\u{890}'..='\u{891}'
        | '\u{8E2}' | '\u{180E}' | '\u{200B}'..='\u{200C}' | '\u{200E}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}' | '\u{FEFF}'
        | '\u{FFF9}'..='\u{FFFB}')
}
