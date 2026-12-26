//! Les dates et les durées, en français. Les dates sont en secondes depuis 1970.

use gtk::glib::DateTime;

use crate::words;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// La langue de l'ordinateur n'est pas toujours celle de l'app.
const DAYS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const MONTHS: [(&str, &str); 12] = [
    ("janvier", "janv."),
    ("février", "févr."),
    ("mars", "mars"),
    ("avril", "avr."),
    ("mai", "mai"),
    ("juin", "juin"),
    ("juillet", "juil."),
    ("août", "août"),
    ("septembre", "sept."),
    ("octobre", "oct."),
    ("novembre", "nov."),
    ("décembre", "déc."),
];

pub fn now() -> i64 {
    std::time::SystemTime::UNIX_EPOCH.elapsed().map_or(0, |since| since.as_secs().cast_signed())
}

/// Au-delà de l'an 9999, la date vient d'un appareil déréglé : n'importe laquelle convient.
fn here(at: i64) -> DateTime {
    DateTime::from_unix_local(at)
        .or_else(|_| DateTime::from_unix_local(0))
        .expect("1970 est une date")
}

/// Compte les minuits, pas les heures : hier soir n'est pas aujourd'hui.
fn midnights(at: &DateTime) -> i64 {
    (at.to_unix() + at.utc_offset().as_seconds()).div_euclid(DAY)
}

fn weekday(at: &DateTime) -> &'static str {
    DAYS[at.day_of_week() as usize - 1]
}

fn month(at: &DateTime) -> (&'static str, &'static str) {
    MONTHS[at.month() as usize - 1]
}

pub fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect()
}

/// « 14:05 »
pub fn time(at: i64) -> String {
    clock(&here(at))
}

fn clock(at: &DateTime) -> String {
    format!("{:02}:{:02}", at.hour(), at.minute())
}

/// Le jour d'un message, en titre dans la discussion.
pub fn day(at: i64, now: i64) -> String {
    let (then, today) = (here(at), here(now));
    let (date, year) = (then.day_of_month(), then.year());
    match midnights(&today) - midnights(&then) {
        ..=0 => words::TODAY.to_owned(),
        1 => words::YESTERDAY_TITLE.to_owned(),
        2..7 => capitalized(weekday(&then)),
        _ if year == today.year() => {
            capitalized(&format!("{} {date} {}", weekday(&then), month(&then).0))
        }
        _ => format!("{date} {} {year}", month(&then).0),
    }
}

/// La même chose en quelques lettres, pour la liste.
pub fn short(at: i64, now: i64) -> String {
    let (then, today) = (here(at), here(now));
    let (date, year) = (then.day_of_month(), then.year());
    match midnights(&today) - midnights(&then) {
        ..=0 => clock(&then),
        1 => words::YESTERDAY.to_owned(),
        2..7 => weekday(&then).to_owned(),
        _ if year == today.year() => format!("{date} {}", month(&then).1),
        _ => format!("{date:02}/{:02}/{year}", then.month()),
    }
}

/// « Lundi 28 décembre »
pub fn date(at: i64) -> String {
    let then = here(at);
    capitalized(&format!("{} {} {}", weekday(&then), then.day_of_month(), month(&then).0))
}

/// « demain à 8:00 », « le lundi 28 décembre à 8:00 »
pub fn moment(at: i64, now: i64) -> String {
    let (then, today) = (here(at), here(now));
    let day = match midnights(&then) - midnights(&today) {
        -1 => words::YESTERDAY.to_owned(),
        0 => "aujourd'hui".to_owned(),
        1 => "demain".to_owned(),
        _ => {
            let (date, year) = (then.day_of_month(), then.year());
            let year = if year == today.year() { String::new() } else { format!(" {year}") };
            format!("le {} {date} {}{year}", weekday(&then), month(&then).0)
        }
    };
    // L'heure ne va jamais seule à la ligne.
    format!("{day} à\u{A0}{}:{:02}", then.hour(), then.minute())
}

/// « 45 s », « 12 min », « 1 h 05 »
pub fn length(seconds: u32) -> String {
    match seconds / 60 {
        0 => format!("{seconds}\u{A0}s"),
        minutes @ 1..60 => format!("{minutes}\u{A0}min"),
        minutes => format!("{}\u{A0}h\u{A0}{:02}", minutes / 60, minutes % 60),
    }
}

/// « 7 jours », « 1 heure »
pub fn duration(seconds: u32) -> String {
    let seconds = i64::from(seconds);
    let units = [(DAY, "jour"), (HOUR, "heure"), (MINUTE, "minute")];
    let whole = units.into_iter().find(|(unit, _)| seconds % unit == 0);
    let (unit, word) = whole.unwrap_or((1, "seconde"));
    words::count(seconds / unit, word, '\u{A0}')
}

/// Depuis quand un appareil n'a pas servi.
pub fn last_seen(at: i64, now: i64) -> String {
    let elapsed = now.saturating_sub(at);
    let units = [(365 * DAY, "an"), (30 * DAY, "mois"), (DAY, "jour"), (HOUR, "heure")];
    match elapsed {
        ..300 => "Utilisé à l'instant".to_owned(),
        DAY..172_800 => format!("Utilisé {}", words::YESTERDAY),
        _ => {
            let (unit, word) =
                units.into_iter().find(|(unit, _)| elapsed >= *unit).unwrap_or((MINUTE, "minute"));
            format!("Utilisé il y a {}", words::count(elapsed / unit, word, ' '))
        }
    }
}

/// Le temps qui reste à un lien.
pub fn remaining(seconds: i64) -> String {
    match (seconds / MINUTE, seconds % MINUTE) {
        (0, rest) => format!("Encore {rest} s"),
        (minutes, 0) => format!("Encore {minutes} min"),
        (minutes, rest) => format!("Encore {minutes} min {rest} s"),
    }
}
