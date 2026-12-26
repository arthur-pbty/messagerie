//! Les écrans.

mod account;
mod balloon;
mod conversation;
mod drawing;
mod envelope;
mod field;
mod friends;
mod parts;
mod question;
mod screens;
mod shell;
mod theme;

use std::{cell::OnceCell, rc::Rc};

use adw::prelude::*;
use gtk::{
    gio::{self, ApplicationFlags},
    glib,
};

use crate::{session::Session, vault::Vault};
use shell::Shell;

/// L'app d'essai a son nom, donc sa clé dans le trousseau et sa fenêtre.
const ID: &str =
    if cfg!(debug_assertions) { "fr.arthurp.messagerie.essai" } else { "fr.arthurp.messagerie" };
const SERVER: &str = "https://messagerie.arthurp.fr";

pub fn run() -> glib::ExitCode {
    let app = adw::Application::new(Some(ID), ApplicationFlags::default());
    let shell = Rc::new(OnceCell::<Shell>::new());
    // Relancée, l'app montre la fenêtre déjà ouverte.
    app.connect_activate(move |app| shell.get_or_init(|| start(app)).present());
    app.run()
}

fn start(app: &adw::Application) -> Shell {
    theme::install();
    let dir = glib::user_data_dir().join("messagerie");
    let vault = Vault::new(dir.clone(), Some(ID));
    let session = Session::new(dir, &server(), &glib::host_name(), vault);
    let network = gio::NetworkMonitor::default();
    let told = session.clone();
    network.connect_network_changed(move |_, _| told.network_changed());
    // Même derrière une autre fenêtre, les messages arrivent.
    session.set_active(true);
    session.open();
    Shell::new(app, &session)
}

fn server() -> String {
    // Un vrai compte ne doit jamais partir ailleurs.
    let other = cfg!(debug_assertions).then(|| std::env::var("MESSAGERIE_SERVER").ok()).flatten();
    other.filter(|url| !url.is_empty()).unwrap_or_else(|| SERVER.to_owned())
}
