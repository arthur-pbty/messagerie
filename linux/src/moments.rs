//! Choisir quand un message partira. Les heures sont celles de cet ordinateur.

use gtk::glib::DateTime;

use crate::words;

/// Avant, la nuit d'hier n'est pas finie.
const DAWN: i32 = 5;
/// Après, « ce soir » serait trop proche. En minutes depuis minuit.
const LATEST_FOR_TONIGHT: i32 = 19 * 60 + 31;
const FURTHEST: i64 = 366 * 24 * 3_600;

/// Les heures à proposer, de la plus proche à la plus lointaine.
pub fn near(now: i64) -> Vec<(&'static str, i64)> {
    let Ok(here) = DateTime::from_unix_local(now) else { return Vec::new() };
    let is_night = here.hour() < DAWN;
    let is_early = here.hour() * 60 + here.minute() < LATEST_FOR_TONIGHT;
    // De 1 à 7 jours. Le dimanche, lundi est déjà « demain ».
    let to_monday = 8 - here.day_of_week();
    let monday = if to_monday == 7 { words::NEXT_MONDAY } else { words::MONDAY };
    [
        (is_night, words::THIS_MORNING, 0, 8),
        (is_early, words::TONIGHT, 0, 20),
        (!is_night, words::TOMORROW, 1, 8),
        (to_monday > 1, monday, to_monday, 8),
    ]
    .into_iter()
    .filter(|(is_useful, ..)| *is_useful)
    .filter_map(|(_, name, days, hour)| Some((name, on(&here, days, hour, 0)?)))
    .collect()
}

/// Cette heure, `days` jours après `day`. `None` : le calendrier s'arrête avant.
pub fn on(day: &DateTime, days: i32, hour: i32, minute: i32) -> Option<i64> {
    let day = day.add_days(days).ok()?;
    let at =
        DateTime::from_local(day.year(), day.month(), day.day_of_month(), hour, minute, 0.).ok()?;
    Some(at.to_unix())
}

/// Le dernier moment qu'on peut choisir.
pub fn last(now: i64) -> i64 {
    now.saturating_add(FURTHEST)
}

/// Pourquoi cette heure est impossible : le code de l'erreur.
pub fn refusal(at: i64, now: i64) -> Option<&'static str> {
    if at <= now {
        Some("past")
    } else if at > last(now) {
        Some("too_far")
    } else {
        None
    }
}
