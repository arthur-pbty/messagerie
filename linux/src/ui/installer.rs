//! L'app, lancée de là où on l'a téléchargée : elle propose de s'installer.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use adw::prelude::*;
use gtk::{gio, glib};

use super::{
    envelope::Envelope,
    parts::{button, column, problem, say, spaced, text, title},
    theme,
};
use crate::{
    lining,
    place::{ANYWHERE, Place},
    words,
};

/// En cinquièmes de seconde : un peu plus que ce que l'app se donne pour finir.
const LONGEST_CLOSE: u32 = 100;

/// Ce qu'il faut ouvrir ensuite. `None` : rien, la personne a fermé.
pub type Next = Option<(PathBuf, Option<&'static str>)>;

/// `file` : le programme téléchargé, qui est aussi celui qui tourne.
pub fn propose(id: &'static str, place: &Arc<Place>, file: &Path) -> Next {
    let app = adw::Application::new(
        Some(&format!("{id}.installateur")),
        gio::ApplicationFlags::default(),
    );
    let next = Rc::new(RefCell::new(None));
    let (chosen, place, file) = (next.clone(), place.clone(), file.to_owned());
    app.connect_activate(move |app| match app.active_window() {
        Some(window) => window.present(),
        None => open(app, id, &place, &file, &chosen),
    });
    app.run_with_args::<&str>(&[]);
    next.take()
}

fn open(
    app: &adw::Application,
    id: &'static str,
    place: &Arc<Place>,
    file: &Path,
    next: &Rc<RefCell<Next>>,
) {
    theme::install();
    let is_there = place.program().exists();
    let (name, said, act) = if is_there {
        (words::INSTALL_NEWER_TITLE, words::INSTALL_NEWER_TEXT, words::INSTALL_NEWER)
    } else {
        (words::INSTALL_TITLE, words::INSTALL_TEXT, words::INSTALL)
    };
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(name)
        .default_width(520)
        .default_height(480)
        .width_request(360)
        .height_request(300)
        .build();

    let flap = Envelope::new();
    flap.show(lining::EXAMPLE_ID, 112, false);
    let top = gtk::Overlay::builder().child(&flap).build();
    let bar = gtk::CenterBox::builder().valign(gtk::Align::Start).height_request(36).build();
    bar.set_start_widget(Some(&gtk::WindowControls::new(gtk::PackType::Start)));
    bar.set_end_widget(Some(&gtk::WindowControls::new(gtk::PackType::End)));
    top.add_overlay(&gtk::WindowHandle::builder().child(&bar).build());

    let page = column(0);
    page.add_css_class("sheet");
    page.append(&title(name));
    page.append(&text(said, ""));
    let trouble = spaced(problem(), 16, 0);
    page.append(&trouble);
    let buttons = spaced(column(12), 24, 0);
    page.append(&buttons);

    let done = {
        let (app, next) = (app.downgrade(), next.clone());
        move |chosen: Next| {
            next.replace(chosen);
            if let Some(app) = app.upgrade() {
                app.quit();
            }
        }
    };
    let (copied, from, finish) = (place.clone(), file.to_owned(), done.clone());
    let (told, all) = (trouble.clone(), buttons.downgrade());
    let install = button(act, "primary", move || {
        let (place, from, told) = (copied.clone(), from.clone(), told.clone());
        let (all, finish) = (all.clone(), finish.clone());
        glib::spawn_future_local(async move {
            let Some(all) = all.upgrade() else { return };
            say(&told, "");
            all.set_sensitive(false);
            let program = place.program();
            let copied = gio::spawn_blocking(move || place.install(&from)).await;
            if matches!(copied, Ok(Ok(()))) {
                if close_open(id).await {
                    finish(Some((program, None)));
                } else {
                    all.set_sensitive(true);
                    say(&told, words::INSTALL_STILL_OPEN);
                }
            } else {
                all.set_sensitive(true);
                say(&told, words::INSTALL_FAILED);
            }
        });
    });
    buttons.append(&install);
    let here = file.to_owned();
    buttons.append(&button(words::INSTALL_WITHOUT, "plain", move || {
        done(Some((here.clone(), Some(ANYWHERE))));
    }));

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&adw::Clamp::builder().maximum_size(472).child(&page).build())
        .build();
    let whole = column(0);
    whole.append(&top);
    whole.append(&scroll);
    window.set_content(Some(&whole));
    window.present();
    install.grab_focus();
}

/// L'app déjà ouverte est l'ancienne : elle finit ce qu'elle fait, et s'arrête. `false` : toujours pas.
async fn close_open(id: &str) -> bool {
    let Ok(bus) = gio::bus_get_future(gio::BusType::Session).await else { return true };
    let ask = async |to: &str, path: &str, kind: &str, what: &str, given: glib::Variant| {
        let flags = gio::DBusCallFlags::NO_AUTO_START;
        bus.call_future(Some(to), path, kind, what, Some(&given), None, flags, 5_000).await
    };
    let is_open = async || {
        let daemon = "org.freedesktop.DBus";
        let asked =
            ask(daemon, "/org/freedesktop/DBus", daemon, "NameHasOwner", (id,).to_variant());
        asked.await.ok().and_then(|answer| answer.get::<(bool,)>()).is_some_and(|(open,)| open)
    };
    if !is_open().await {
        return true;
    }
    let path = format!("/{}", id.replace('.', "/"));
    let nothing = (Vec::<glib::Variant>::new(), glib::VariantDict::new(None).end());
    let given =
        glib::Variant::tuple_from_iter(["quitter".to_variant(), nothing.0.to_variant(), nothing.1]);
    let _ = ask(id, &path, "org.gtk.Actions", "Activate", given).await;
    for _ in 0..LONGEST_CLOSE {
        if !is_open().await {
            return true;
        }
        glib::timeout_future(Duration::from_millis(200)).await;
    }
    false
}
