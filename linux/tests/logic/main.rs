//! Ce que font les écrans, sans écran.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

mod alerts;
mod composer;
mod computer;
mod desktop;
mod discussion;
mod files;
mod form;
mod given;
mod images;
mod live;
mod moments;
mod notices;
#[path = "../pictures/mod.rs"]
mod pictures;
mod place;
mod privacy;
mod rows;
mod session;
#[path = "../../../crates/app/tests/support/mod.rs"]
mod support;
mod vault;
mod words;

use gtk::glib;

/// L'heure de cet ordinateur, en secondes depuis 1970.
fn at(text: &str) -> i64 {
    let part = |range: std::ops::Range<usize>| text[range].parse().unwrap();
    glib::DateTime::from_local(part(0..4), part(5..7), part(8..10), part(11..13), part(14..16), 0.)
        .unwrap()
        .to_unix()
}
