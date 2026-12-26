//! Les écrans.

mod account;
mod balloon;
mod chosen;
mod composer;
mod conversation;
mod drawing;
mod durations;
mod envelope;
mod field;
mod file;
mod friends;
mod menu;
mod parts;
mod picture;
mod question;
mod schedule;
mod scheduled;
mod screens;
mod settings;
mod shell;
mod theme;
mod viewer;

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
/// Une app d'essai ne touche jamais au vrai serveur, ni aux données de l'app installée.
const DATA: &str = if cfg!(debug_assertions) { "messagerie-essai" } else { "messagerie" };
const SERVER: &str =
    if cfg!(debug_assertions) { "http://127.0.0.1:8080" } else { "https://messagerie.arthurp.fr" };

pub fn run() -> glib::ExitCode {
    let app = adw::Application::new(Some(ID), ApplicationFlags::default());
    let shell = Rc::new(OnceCell::<Shell>::new());
    // Relancée, l'app montre la fenêtre déjà ouverte.
    app.connect_activate(move |app| shell.get_or_init(|| start(app)).present());
    app.run()
}

fn start(app: &adw::Application) -> Shell {
    theme::install();
    let dir = glib::user_data_dir().join(DATA);
    let vault = Vault::new(dir.clone(), Some(ID));
    let session = Session::new(dir, &server(), &glib::host_name(), vault);
    let network = gio::NetworkMonitor::default();
    let told = session.clone();
    network.connect_network_changed(move |_, _| told.network_changed());
    wake(&session);
    // Même derrière une autre fenêtre, les messages arrivent.
    session.set_active(true);
    session.open();
    Shell::new(app, &session)
}

/// Au réveil, l'app repart tout de suite : les connexions d'avant la veille sont mortes.
fn wake(session: &Rc<Session>) {
    let session = session.clone();
    glib::spawn_future_local(async move {
        // Sans ce service, seul le retour du réseau la fait repartir.
        let Ok(system) = gio::bus_get_future(gio::BusType::System).await else { return };
        let told = system.subscribe_to_signal(
            Some("org.freedesktop.login1"),
            Some("org.freedesktop.login1.Manager"),
            Some("PrepareForSleep"),
            Some("/org/freedesktop/login1"),
            None,
            gio::DBusSignalFlags::NONE,
            move |signal| {
                if signal.parameters.get::<(bool,)>() == Some((false,)) {
                    session.network_changed();
                }
            },
        );
        // Aussi longtemps que l'app.
        std::mem::forget(told);
    });
}

fn server() -> String {
    // Un vrai compte ne doit jamais partir ailleurs.
    let other = cfg!(debug_assertions).then(|| std::env::var("MESSAGERIE_SERVER").ok()).flatten();
    other.filter(|url| !url.is_empty()).unwrap_or_else(|| SERVER.to_owned())
}
