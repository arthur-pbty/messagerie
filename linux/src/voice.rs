//! Les barres et les durées d'un son, les mêmes que sur les autres apps.

pub const BARS: usize = 48;

/// En secondes.
pub const LONGEST: u32 = 15 * 60;

/// Plus court, c'est un clic par erreur.
pub const SHORTEST: f64 = 0.5;

/// `peak` : le son le plus fort de ce moment, de 0 à 1. Un micro saturé, ou cassé, sort de là.
pub fn level(peak: f32) -> u8 {
    // `as` borne ce qui dépasse, et fait 0 de ce qui n'est pas un nombre.
    (255. * 0.86 * f64::from(peak).sqrt()).round() as u8
}

/// Le plus fort de chaque morceau, pour que tout tienne en quelques barres.
pub fn summarized(levels: &[u8]) -> Vec<u8> {
    let bar = |bar: usize| {
        let (from, to) = (bar * levels.len() / BARS, (bar + 1) * levels.len() / BARS);
        levels.iter().take(to.max(from + 1)).skip(from).copied().max().unwrap_or(0)
    };
    (0..BARS).map(bar).collect()
}

/// « 1:05 »
pub fn clock(seconds: f64) -> String {
    let whole = seconds as u64;
    let (hours, minutes, seconds) = (whole / 3_600, whole / 60 % 60, whole % 60);
    if hours == 0 {
        format!("{minutes}:{seconds:02}")
    } else {
        format!("{hours}:{minutes:02}:{seconds:02}")
    }
}
