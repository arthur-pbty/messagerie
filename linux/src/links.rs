//! Les liens dans un message.

use std::ops::Range;

use gtk::glib::{Uri, UriFlags};

const PUNCTUATION: &str = ".,;:!?…'’*_";

/// Où ils sont.
pub fn found(text: &str) -> Vec<Range<usize>> {
    let mut links: Vec<Range<usize>> = Vec::new();
    for (colon, _) in text.match_indices("://") {
        let Some(start) = start(&text[..colon]) else { continue };
        let end = text[colon..].find(is_outside).map_or(text.len(), |length| colon + length);
        let link = without_end(&text[start..end]);
        // Un lien peut en contenir un autre.
        let free = links.last().is_none_or(|before| before.end <= start);
        if free && has_host(link) {
            links.push(start..start + link.len());
        }
    }
    links
}

/// Le début du lien dont voici tout ce qui précède les deux points.
fn start(before: &str) -> Option<usize> {
    let ends_with = |scheme: &&str| {
        let end = before.len().checked_sub(scheme.len()).and_then(|at| before.get(at..));
        end.is_some_and(|end| end.eq_ignore_ascii_case(scheme))
    };
    let start = before.len() - ["https", "http"].into_iter().find(ends_with)?.len();
    let glued = before[..start].chars().next_back().is_some_and(char::is_alphanumeric);
    (!glued).then_some(start)
}

/// Ni espace, ni chevron, ni caractère qui retourne le sens de l'écriture.
fn is_outside(one: char) -> bool {
    one.is_whitespace()
        || matches!(one, '<' | '>' | '"' | '«' | '»')
        || matches!(one, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// La ponctuation de la phrase, ou la parenthèse qui entoure le lien, n'en est pas.
fn without_end(mut link: &str) -> &str {
    while let Some(last) = link.chars().next_back() {
        let count = |wanted| link.chars().filter(|&one| one == wanted).count();
        let ends = match last {
            ')' => count(')') > count('('),
            ']' => count(']') > count('['),
            '}' => count('}') > count('{'),
            _ => PUNCTUATION.contains(last),
        };
        if !ends {
            break;
        }
        link = &link[..link.len() - last.len_utf8()];
    }
    link
}

fn has_host(link: &str) -> bool {
    let parsed = Uri::parse(link, UriFlags::PARSE_RELAXED);
    parsed.is_ok_and(|uri| uri.host().is_some_and(|host| !host.is_empty()))
}

/// Le secret d'un lien d'ami de ce serveur, s'il y en a un dans ce texte.
pub fn invitation(text: &str, server: &str) -> Option<String> {
    let start = format!("{server}/#ami/");
    found(text).into_iter().find_map(|link| {
        let (before, secret) = text[link].split_at_checked(start.len())?;
        (before.eq_ignore_ascii_case(&start) && !secret.is_empty()).then(|| secret.to_owned())
    })
}
