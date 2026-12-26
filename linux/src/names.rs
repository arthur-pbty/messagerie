//! Le nom d'un fichier reçu. Il vient de l'ami, ou de quelqu'un qui a pris sa place.

/// En octets. Le disque en accepte 255 : il reste la place d'un numéro.
const LONGEST: usize = 200;

/// Plus longue, une fin comme « .jpeg » n'en est pas une.
const LONGEST_ENDING: usize = 20;

/// À l'écran. Un caractère invisible peut retourner le texte et cacher la vraie fin du nom.
pub fn shown(told: &str) -> String {
    let visible = told.chars().filter(|&one| !is_invisible(one));
    visible.map(|one| if breaks(one) { '_' } else { one }).collect()
}

/// Sur le disque : jamais un chemin, ni un fichier caché.
pub fn safe(told: &str) -> String {
    let shown = shown(told);
    let name = shown.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut name = name.trim_start_matches([' ', '.']).trim_end().to_owned();
    if name.len() > LONGEST {
        let ending = name.rfind('.').map_or("", |at| &name[at..]);
        let ending = if ending.len() > LONGEST_ENDING { "" } else { ending }.to_owned();
        name.truncate(name.floor_char_boundary(LONGEST - ending.len()));
        name.push_str(&ending);
        name.truncate(name.trim_end().len());
    }
    if name.is_empty() { "fichier".to_owned() } else { name }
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
