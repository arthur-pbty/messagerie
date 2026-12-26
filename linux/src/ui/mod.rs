//! Les écrans.

mod account;
mod alerts;
mod arrival;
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
mod lasting;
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
mod tray;
mod viewer;

use std::{cell::OnceCell, rc::Rc, time::Duration};

use adw::prelude::*;
use gtk::{
    gio::{self, ApplicationFlags},
    glib,
};

use crate::{
    alerts::Alerts,
    desktop::{self, System},
    session::Session,
    vault::Vault,
};
use shell::Shell;

/// L'app d'essai a son nom, donc sa clé dans le trousseau et sa fenêtre.
const ID: &str =
    if cfg!(debug_assertions) { "fr.arthurp.messagerie.essai" } else { "fr.arthurp.messagerie" };
/// Une app d'essai ne touche jamais au vrai serveur, ni aux données de l'app installée.
const DATA: &str = if cfg!(debug_assertions) { "messagerie-essai" } else { "messagerie" };
const SERVER: &str =
    if cfg!(debug_assertions) { "http://127.0.0.1:8080" } else { "https://messagerie.arthurp.fr" };

pub fn run() -> glib::ExitCode {
    let app = adw::Application::new(Some(ID), ApplicationFlags::HANDLES_COMMAND_LINE);
    let shell = Rc::new(OnceCell::<Shell>::new());
    // Relancée, l'app montre la fenêtre déjà ouverte, sauf si c'est la session qui s'ouvre.
    app.connect_command_line(move |app, asked| {
        let is_hidden = asked.arguments().iter().any(|one| one == desktop::HIDDEN);
        let shell = shell.get_or_init(|| start(app, is_hidden));
        if !is_hidden {
            shell.present(None);
        }
        glib::ExitCode::SUCCESS
    });
    app.run()
}

fn start(app: &adw::Application, is_hidden: bool) -> Shell {
    theme::install();
    let dir = glib::user_data_dir().join(DATA);
    let vault = Vault::new(dir.clone(), Some(ID));
    let session = Session::new(dir.clone(), &server(), &glib::host_name(), vault);
    let system = System::new(ID);
    let alerts = Alerts::new(&dir, &session, system.clone());
    system.is_there.watch(&alerts, |alerts, _| alerts.refresh());
    let network = gio::NetworkMonitor::default();
    let told = session.clone();
    network.connect_network_changed(move |_, _| told.network_changed());
    wake(&session);
    // Même derrière une autre fenêtre, les messages arrivent.
    session.set_active(true);
    let opening = session.clone();
    let there = system.clone();
    glib::spawn_future_local(async move {
        // À l'ouverture de la session, le bureau n'est pas toujours là avant l'app : ce qui
        // attendait serait lu sans être annoncé.
        let mut tries = 0;
        while is_hidden && !there.is_there.get() && tries < 100 {
            tries += 1;
            glib::timeout_future(Duration::from_millis(100)).await;
        }
        opening.open();
    });
    Shell::new(app, &session, &alerts, &system)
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
