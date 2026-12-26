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
mod installer;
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

use std::{
    cell::{OnceCell, RefCell},
    env,
    os::unix::process::CommandExt,
    path::PathBuf,
    process::Command,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use adw::prelude::*;
use gtk::{
    gio::{self, ApplicationFlags},
    glib,
};

use crate::{
    alerts::Alerts,
    desktop::System,
    place::{self, Place},
    session::Session,
    updates::Updates,
    vault::Vault,
};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use installer::Next;
use shell::Shell;

/// L'app d'essai a son nom, donc sa clé dans le trousseau et sa fenêtre.
const ID: &str =
    if cfg!(debug_assertions) { "fr.arthurp.messagerie.essai" } else { "fr.arthurp.messagerie" };
/// Une app d'essai ne touche jamais au vrai serveur, ni aux données de l'app installée.
const DATA: &str = if cfg!(debug_assertions) { "messagerie-essai" } else { "messagerie" };
const SERVER: &str =
    if cfg!(debug_assertions) { "http://127.0.0.1:8080" } else { "https://messagerie.arthurp.fr" };

/// La clé publique d'Arthur : elle signe les nouvelles versions. L'autre moitié n'est que chez lui.
const KEY: &str = "MIICCgKCAgEAtoKd2DpZajDB6waLR0X+b/rigqiZ23JLB57i93aksAVL9PnAp3YytuGvAXwzyW5kXSnGO5Cf0ZeI\
     c312yPnifYbQVMJFVSI+r8AVSLsQEMFEmxAKsBWz0CSzfdQXYVtDW/Qa4cjDK7Qm+vXNl/9yemmc6AACKuAVSx2S\
     aAMmMbvR2HydD5NxFufdhhk39L08c9O4l8z3m4XepniBhbmrkE5mv3d41GceuEHwzpO3/oM06zodYhWIOLSampX/\
     WohcCu0aOOvAl+OXEPopQhkN/bR0a9MHYSAzXilOBrb2VkSVXLDBzSoKRtEK5YHjssgMUyG5jZ02xaLDrOdt6OVh\
     YJRosnY+7fbkC6lrspXJwH83FcW75VC7VU4IfbZCnfiZdlyh6senfJJmZuisBaWyF149JVi7hsuBSHnC91zP5B6z\
     jmlT+K05JkZmtv2F1rFeWMbMQLuR2cisTfwJnxycaBqv8AhnSL/rSCQT9IwPfPE18NGwobmSFE8MKjJcCZE/AU5B\
     5IwLF9TVcqZCcH4LUX/N3r124IUWrcqNKXKYlSxKcOnne8+8XRYoeLtTvvjf/1qbTN6KpVCF8Ele66Jv1FzXcgEk\
     GcPKNcuQ9ssr/HfR0xarjx65mGfYQrlkVM5+uGMTkwVbxrzwo58O1eNdR1tGcuM7/u0mLQEEvlWoiWMCAwEAAQ==";

pub fn run() -> glib::ExitCode {
    let told: Vec<String> = env::args().skip(1).collect();
    let has = |one: &str| told.iter().any(|said| said == one);
    if has(place::VERSION) {
        println!("{}", place::version());
        return glib::ExitCode::SUCCESS;
    }
    // Relevé au départ : une mise à jour peut remplacer ce fichier.
    let program = env::current_exe().ok();
    let place = Arc::new(Place::new(
        ID,
        DATA,
        &glib::home_dir(),
        &glib::user_data_dir(),
        &glib::user_config_dir(),
    ));
    let downloaded = program.as_ref().filter(|file| place.is_downloaded(file));
    if let Some(file) = downloaded.filter(|_| told.is_empty()) {
        // Déjà installée, ou plus récente : le fichier téléchargé ne sert plus qu'à l'ouvrir.
        let next = if place.installed().is_some_and(|there| there >= place::version()) {
            Some((place.program(), None))
        } else {
            installer::propose(ID, &place, file)
        };
        return become_next(next);
    }
    let next = Rc::new(RefCell::new(None));
    let code = open(program, &place, &next);
    match next.take() {
        None => code,
        next => become_next(next),
    }
}

/// Ce programme laisse sa place à un autre.
fn become_next(next: Next) -> glib::ExitCode {
    let Some((program, with)) = next else { return glib::ExitCode::SUCCESS };
    let error = Command::new(&program).args(with).exec();
    eprintln!("{} : {error}", program.display());
    glib::ExitCode::FAILURE
}

fn open(program: Option<PathBuf>, place: &Arc<Place>, next: &Rc<RefCell<Next>>) -> glib::ExitCode {
    let app = adw::Application::new(Some(ID), ApplicationFlags::HANDLES_COMMAND_LINE);
    let shell = Rc::new(OnceCell::<Shell>::new());
    // Relancée, l'app montre la fenêtre déjà ouverte, sauf si c'est la session qui s'ouvre.
    let (place, next) = (place.clone(), next.clone());
    app.connect_command_line(move |app, asked| {
        let asked = asked.arguments();
        let has = |one: &str| asked.iter().any(|said| said == one);
        let is_hidden = has(place::HIDDEN);
        let shell =
            shell.get_or_init(|| start(app, is_hidden, program.clone(), &place, next.clone()));
        if !is_hidden {
            shell.present(None);
        }
        if has(place::UNINSTALL) {
            shell.uninstall();
        }
        glib::ExitCode::SUCCESS
    });
    app.run()
}

fn start(
    app: &adw::Application,
    is_hidden: bool,
    program: Option<PathBuf>,
    place: &Arc<Place>,
    next: Rc<RefCell<Next>>,
) -> Shell {
    theme::install();
    let dir = glib::user_data_dir().join(DATA);
    let vault = Vault::new(dir.clone(), Some(ID));
    let session = Session::new(dir.clone(), &server(), &glib::host_name(), vault);
    let is_installed = program.as_ref().is_some_and(|file| place.is_installed(file));
    let updates = Updates::new(
        &session,
        is_installed.then(|| place.clone()),
        place::version(),
        BASE64_STANDARD.decode(key()).unwrap_or_default(),
    );
    let system = System::new(ID, program, place.clone());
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
        while is_hidden && !there.is_open.get() && tries < 100 {
            tries += 1;
            glib::timeout_future(Duration::from_millis(100)).await;
        }
        opening.open();
    });
    Shell::new(app, &session, &alerts, &system, &updates, place, next)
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

fn key() -> String {
    // Un essai signe avec la sienne.
    let other = cfg!(debug_assertions).then(|| env::var("MESSAGERIE_KEY").unwrap_or_default());
    other.unwrap_or_else(|| KEY.to_owned())
}

fn server() -> String {
    // Un vrai compte ne doit jamais partir ailleurs.
    let other = cfg!(debug_assertions).then(|| env::var("MESSAGERIE_SERVER").ok()).flatten();
    other.filter(|url| !url.is_empty()).unwrap_or_else(|| SERVER.to_owned())
}
