//! Les couleurs, la police et les formes.

use std::{cell::RefCell, fs, io, path::PathBuf};

use gtk::{gdk, glib};
use pango::prelude::FontMapExt;

const SHAPES: &str = include_str!("theme.css");
const FONT: &[u8] = include_bytes!("../../assets/atkinson.ttf");

/// Les couleurs que le dessin de l'enveloppe utilise aussi.
#[derive(Clone, Copy)]
pub struct Colors {
    pub paper: &'static str,
    ink: &'static str,
    soft: &'static str,
    line: &'static str,
    action: &'static str,
    on_action: &'static str,
    pub lining: &'static str,
    pub lines: &'static str,
    pub gum: &'static str,
    marker: &'static str,
    on_marker: &'static str,
    red: &'static str,
}

const LIGHT: Colors = Colors {
    paper: "#FFFFFF",
    ink: "#161E5C",
    soft: "#505991",
    line: "#7B85B8",
    action: "#2236A8",
    on_action: "#FFFFFF",
    lining: "#2236A8",
    lines: "#8FA0EE",
    gum: "#DDE4FB",
    marker: "#FFF07A",
    on_marker: "#161E5C",
    red: "#B4231A",
};

const DARK: Colors = Colors {
    paper: "#10174A",
    ink: "#E8ECFF",
    soft: "#B0B9EC",
    line: "#7480C4",
    action: "#DBE2FF",
    on_action: "#10174A",
    lining: "#3449CC",
    lines: "#93A4F4",
    gum: "#263074",
    marker: "#F5E465",
    on_marker: "#161E5C",
    red: "#FFA79D",
};

pub fn colors() -> Colors {
    let style = adw::StyleManager::default();
    let normal = if style.is_dark() { DARK } else { LIGHT };
    if !style.is_high_contrast() {
        return normal;
    }
    let (paper, ink) =
        if style.is_dark() { ("#000000", "#FFFFFF") } else { ("#FFFFFF", "#000000") };
    Colors { paper, ink, soft: ink, line: ink, gum: paper, ..normal }
}

pub fn rgba(color: &str) -> gdk::RGBA {
    gdk::RGBA::parse(color).unwrap_or(gdk::RGBA::BLACK)
}

thread_local! {
    static SHOWN: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

pub fn install() {
    // Sans elle, l'app prend la police du système.
    if let Ok(file) = font() {
        let _ = pangocairo::FontMap::default().add_font_file(file);
    }
    paint();
    let style = adw::StyleManager::default();
    style.connect_dark_notify(|_| paint());
    style.connect_high_contrast_notify(|_| paint());
}

/// L'app s'en va de cet ordinateur.
pub fn forget() {
    let _ = fs::remove_dir_all(glib::user_cache_dir().join("messagerie"));
}

/// Pango ne lit une police que dans un fichier.
fn font() -> io::Result<PathBuf> {
    let dir = glib::user_cache_dir().join("messagerie");
    let file = dir.join("atkinson.ttf");
    if fs::read(&file).is_ok_and(|kept| kept == FONT) {
        return Ok(file);
    }
    fs::create_dir_all(&dir)?;
    fs::write(&file, FONT)?;
    Ok(file)
}

fn paint() {
    let Some(display) = gdk::Display::default() else { return };
    let c = colors();
    let named = [
        ("paper", c.paper),
        ("ink", c.ink),
        ("soft", c.soft),
        ("line", c.line),
        ("action", c.action),
        ("on-action", c.on_action),
        ("lining", c.lining),
        ("gum", c.gum),
        // Le bord des bulles ne se voit qu'en contraste élevé.
        ("edge", if c.gum == c.paper { c.ink } else { c.gum }),
        ("marker", c.marker),
        ("on-marker", c.on_marker),
        ("red", c.red),
        // Par-dessus une photo, toujours sombre.
        ("over", if c.gum == c.paper { "#000000" } else { "#10174A" }),
    ];
    let named: String = named.iter().map(|(name, value)| format!("--{name}: {value}; ")).collect();
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&format!(":root {{ {named} }}\n{SHAPES}"));
    let priority = gtk::STYLE_PROVIDER_PRIORITY_APPLICATION;
    gtk::style_context_add_provider_for_display(&display, &provider, priority);
    if let Some(before) = SHOWN.replace(Some(provider)) {
        gtk::style_context_remove_provider_for_display(&display, &before);
    }
}
