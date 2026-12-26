//! Les écrans du compte.

use std::{rc::Rc, time::Duration};

use adw::prelude::*;
use gtk::{gdk, gio, glib};

use super::{
    alerts::setting,
    field::{Field, fill},
    parts::{self, Shared, Sheet, View, button, column, problem, say, sentence, spaced, text},
    question::{self, Answer},
    settings::SettingsView,
};
use crate::{
    alerts::Alerts,
    dates,
    form::{Entry, Form},
    rows::{self, DeviceLine},
    session::Screen,
    words::{self, Asked},
};

pub fn sign_up(session: &Shared) -> View {
    let sheet = Sheet::back(words::SIGN_UP_TITLE, session);
    let form = Rc::new(Form::new(session, Asked::Other));
    let fields = vec![
        (Entry::Name, Field::new(words::SIGN_UP_NAME, words::SIGN_UP_NAME_HINT)),
        (Entry::Password, Field::new(words::PASSWORD, words::PASSWORD_HINT).secret()),
    ];
    let look = (words::SIGN_UP_SUBMIT, words::SIGN_UP_BUSY, "primary");
    let sending = form.clone();
    sheet.inside.append(&fill(session, &form, fields, look, move |texts| {
        let form = sending.clone();
        async move {
            let [name, password] = texts.try_into().unwrap_or_default();
            form.submit(async |engine| engine.register(name, password).await).await;
        }
    }));
    sheet.view()
}

pub fn login(session: &Shared) -> View {
    let sheet = Sheet::back(words::LOGIN_TITLE, session);
    let form = Rc::new(Form::new(session, Asked::Login));
    let fields = vec![
        (Entry::Id, Field::new(words::YOUR_ID, words::LOGIN_ID_HINT).capitals()),
        (Entry::Password, Field::new(words::PASSWORD, "").secret()),
    ];
    let look = (words::LOGIN_SUBMIT, words::LOGIN_BUSY, "primary");
    let sending = form.clone();
    sheet.inside.append(&fill(session, &form, fields, look, move |texts| {
        let form = sending.clone();
        async move {
            let [id, password] = texts.try_into().unwrap_or_default();
            form.submit(async |engine| engine.login(id, password).await).await;
        }
    }));
    let arriving = session.clone();
    let arrive = button(words::ARRIVAL_OPEN, "link", move || arriving.go(Screen::Arrival));
    sheet.inside.append(&spaced(arrive, 12, 0));
    let going = session.clone();
    let forgotten = button(words::LOGIN_FORGOTTEN, "link", move || going.go(Screen::Recover));
    forgotten.set_margin_top(12);
    sheet.inside.append(&forgotten);
    sheet.view()
}

pub fn recover(session: &Shared) -> View {
    // Depuis un appareil connecté, on ne change que son propre mot de passe.
    let connected = session.account.get().map(|account| account.id);
    let is_connected = connected.is_some();
    let name =
        if is_connected { words::RECOVER_TITLE_CHANGE } else { words::RECOVER_TITLE_FORGOTTEN };
    let sheet = Sheet::back(name, session);
    sheet.inside.append(&text(words::RECOVER_INTRO, ""));
    let form = Rc::new(Form::new(session, Asked::Recovery));
    let id = Field::new(words::YOUR_ID, "").capitals();
    if let Some(connected) = connected {
        id.fixed(&connected);
    }
    let fields = vec![
        (Entry::Id, id),
        (Entry::Code, Field::new(words::YOUR_CODE, words::RECOVER_CODE_HINT).capitals()),
        (Entry::Password, Field::new(words::RECOVER_PASSWORD, words::PASSWORD_HINT).secret()),
    ];
    let look = (words::RECOVER_SUBMIT, words::CHANGING, "primary");
    let (sending, after) = (form.clone(), session.clone());
    sheet.inside.append(&fill(session, &form, fields, look, move |texts| {
        let (form, session) = (sending.clone(), after.clone());
        async move {
            let [id, code, password] = texts.try_into().unwrap_or_default();
            if form.submit(async |engine| engine.recover(id, code, password).await).await {
                if is_connected {
                    session.leave(&Screen::Recover);
                }
                session.notice.set(Some(words::RECOVER_DONE.to_owned()));
            }
        }
    }));
    sheet.view()
}

pub fn save_code(session: &Shared, code: &str) -> View {
    let id = session.account.get().map(|account| account.id).unwrap_or_default();
    let sheet = Sheet::new(words::SAVE_CODE_TITLE);
    let page = &sheet.inside;
    page.append(&spaced(text(words::YOUR_ID, "strong"), 8, 8));
    page.append(&marked(&id));
    page.append(&spaced(text(words::ID_USE, "soft"), 8, 0));
    page.append(&spaced(text(words::YOUR_CODE, "strong"), 24, 8));
    let parts = adw::WrapBox::builder().child_spacing(10).line_spacing(6).build();
    for part in code.split('-') {
        parts.append(&marked(part));
    }
    page.append(&parts);
    page.append(&spaced(text(words::CODE_USE, "soft"), 8, 0));
    let both = words::save_code_to_copy(&id, code);
    page.append(&spaced(copying(words::SAVE_CODE_COPY, both, true), 16, 0));
    page.append(&spaced(text(words::SAVE_CODE_WARNING, "strong"), 20, 16));
    let noted = gtk::CheckButton::builder().child(&text(words::SAVE_CODE_CONFIRM, "")).build();
    noted.update_property(&[gtk::accessible::Property::Label(words::SAVE_CODE_CONFIRM)]);
    page.append(&noted);
    let trouble = spaced(problem(), 12, 0);
    page.append(&trouble);
    let session = session.clone();
    let next = button(words::NEXT, "primary", move || {
        let (session, trouble) = (session.clone(), trouble.clone());
        glib::spawn_future_local(async move {
            let done = session.attempt(async |engine| engine.confirm_code().await).await;
            say(&trouble, &done.err().map(|code| sentence(&code)).unwrap_or_default());
        });
    });
    noted.bind_property("active", &next, "sensitive").sync_create().build();
    page.append(&spaced(next, 16, 0));
    sheet.view()
}

pub fn account(session: &Shared, alerts: &Rc<Alerts>) -> Option<View> {
    let account = session.account.get()?;
    let sheet = Sheet::back(&account.name, session);
    let page = &sheet.inside;
    page.set_spacing(32);

    let mine = column(0);
    mine.append(&text(words::YOUR_ID, "section"));
    let line = gtk::Box::builder().spacing(14).margin_top(6).margin_bottom(6).build();
    let id = text(&account.id, "strong");
    parts::selectable(&id);
    line.append(&id);
    line.append(&copying(words::COPY, account.id.clone(), false));
    mine.append(&line);
    mine.append(&text(words::ID_USE, "soft"));
    page.append(&mine);
    page.append(&devices(session));
    page.append(&setting(alerts));
    let settings = SettingsView::new(session);
    page.append(&settings.widget);

    let secrets = column(0);
    secrets.append(&text(words::ACCOUNT_SECRETS, "section"));
    for (name, screen) in [
        (words::RECOVER_TITLE_CHANGE, Screen::Recover),
        (words::ACCOUNT_RENEW_CODE, Screen::RenewCode),
    ] {
        let session = session.clone();
        secrets.append(&button(name, "link", move || session.go(screen.clone())));
    }
    page.append(&secrets);

    let leaving = column(12);
    let (from, asking) = (leaving.downgrade(), session.clone());
    leaving.append(&button(words::ACCOUNT_LOGOUT, "plain", move || {
        let Some(from) = from.upgrade() else { return };
        let session = asking.clone();
        let leave = Answer::new(words::ACCOUNT_LOGOUT, "plain", move || {
            let session = session.clone();
            async move {
                let left = session.attempt(async |engine| engine.logout().await);
                session.leaving(left).await
            }
        });
        let said = words::account_logout_reminder(&account.id);
        question::ask(
            &asking,
            &from,
            words::ACCOUNT_LOGOUT_TITLE,
            &said,
            words::ACCOUNT_STAY,
            [leave],
        );
    }));
    let going = session.clone();
    let delete = move || going.go(Screen::DeleteAccount);
    leaving.append(&button(words::ACCOUNT_DELETE, "danger", delete));
    let app = gio::Application::default();
    if app.is_some_and(|app| app.lookup_action("desinstaller").is_some()) {
        let uninstall = button(words::UNINSTALL, "link", || {});
        uninstall.set_action_name(Some("app.desinstaller"));
        leaving.append(&uninstall);
    }
    page.append(&leaving);
    Some(sheet.reads().keeping(settings))
}

/// Les appareils du compte, relus à chaque retour sur l'écran.
fn devices(session: &Shared) -> gtk::Box {
    let all = column(0);
    all.append(&text(words::ACCOUNT_DEVICES, "section"));
    let lines = column(0);
    all.append(&lines);
    let trouble = spaced(problem(), 12, 0);
    all.append(&trouble);
    let (reading, place, told) = (session.clone(), lines.downgrade(), trouble.downgrade());
    let read: Rc<dyn Fn(Option<String>)> = Rc::new(move |gone| {
        read_devices(&reading, &place, &told, gone);
    });
    let retry = read.clone();
    let again = spaced(button(words::RETRY, "small", move || retry(None)), 8, 0);
    trouble.bind_property("visible", &again, "visible").sync_create().build();
    all.append(&again);
    all.connect_map(move |_| read(None));
    all
}

/// Déconnecte `gone` s'il y en a un, puis relit la liste.
fn read_devices(
    session: &Shared,
    place: &glib::WeakRef<gtk::Box>,
    told: &glib::WeakRef<gtk::Label>,
    gone: Option<String>,
) {
    let (session, place, told) = (session.clone(), place.clone(), told.clone());
    glib::spawn_future_local(async move {
        let read = session.attempt(async |engine| {
            if let Some(gone) = gone {
                engine.disconnect(gone).await?;
            }
            engine.devices().await
        });
        let read = read.await;
        let (Some(lines), Some(trouble)) = (place.upgrade(), told.upgrade()) else { return };
        match read {
            Ok(all) => {
                say(&trouble, "");
                while let Some(line) = lines.first_child() {
                    lines.remove(&line);
                }
                for one in rows::devices(&all, dates::now()) {
                    lines.append(&device(&session, &place, &told, one));
                }
            }
            Err(code) => say(&trouble, &sentence(&code)),
        }
    });
}

fn device(
    session: &Shared,
    place: &glib::WeakRef<gtk::Box>,
    told: &glib::WeakRef<gtk::Label>,
    one: DeviceLine,
) -> gtk::Box {
    let line = gtk::Box::builder().spacing(12).margin_top(12).build();
    let who = column(0);
    who.set_hexpand(true);
    who.append(&text(&one.name, "strong"));
    who.append(&text(&one.seen, "soft"));
    if !one.verified {
        who.append(&text(words::ACCOUNT_UNVERIFIED, "problem"));
    }
    line.append(&who);
    if !one.current {
        let (session, place, told) = (session.clone(), place.clone(), told.clone());
        let look = if one.verified { "small" } else { "small-danger" };
        let away = button(words::ACCOUNT_DISCONNECT, look, move || {
            read_devices(&session, &place, &told, Some(one.id.clone()));
        });
        away.set_valign(gtk::Align::Center);
        away.update_property(&[gtk::accessible::Property::Description(&one.name)]);
        line.append(&away);
    }
    line
}

pub fn renew_code(session: &Shared) -> View {
    let look = (words::RENEW_SUBMIT, words::CHANGING, "primary");
    let after = session.clone();
    confirmed(session, words::RENEW_TITLE, words::RENEW_INTRO, look, move |form, password| {
        let session = after.clone();
        async move {
            if form.submit(async |engine| engine.renew_recovery_code(password).await).await {
                session.leave(&Screen::RenewCode);
            }
        }
    })
}

pub fn delete_account(session: &Shared) -> View {
    let look = (words::ACCOUNT_DELETE, words::DELETE_BUSY, "danger");
    let after = session.clone();
    confirmed(session, words::DELETE_TITLE, words::DELETE_WARNING, look, move |form, password| {
        let session = after.clone();
        async move {
            let deleted =
                form.submit(async |engine| session.leaving(engine.delete_account(password)).await);
            if deleted.await {
                session.notice.set(Some(words::DELETE_DONE.to_owned()));
            }
        }
    })
}

/// Un écran qui demande le mot de passe avant d'agir.
fn confirmed<F>(
    session: &Shared,
    name: &str,
    said: &str,
    look: (&'static str, &'static str, &str),
    act: impl Fn(Rc<Form>, String) -> F + 'static,
) -> View
where
    F: Future<Output = ()> + 'static,
{
    let sheet = Sheet::back(name, session);
    sheet.inside.append(&text(said, ""));
    let form = Rc::new(Form::new(session, Asked::Password));
    let fields = vec![(Entry::Password, Field::new(words::PASSWORD, "").secret())];
    let sending = form.clone();
    sheet.inside.append(&fill(session, &form, fields, look, move |texts| {
        act(sending.clone(), texts.into_iter().next().unwrap_or_default())
    }));
    sheet.view()
}

/// Un bouton qui copie. `secret` : pas dans les historiques de presse-papiers.
pub fn copying(name: &'static str, copied: String, secret: bool) -> gtk::Button {
    let button = gtk::Button::builder().label(name).css_classes(["small"]).build();
    button.set_halign(gtk::Align::Start);
    button.connect_clicked(move |button| {
        let mut all = vec![gdk::ContentProvider::for_value(&copied.to_value())];
        if secret {
            // Le signe que comprennent les gestionnaires de presse-papiers.
            let mark = glib::Bytes::from_static(b"secret");
            all.push(gdk::ContentProvider::for_bytes("x-kde-passwordManagerHint", &mark));
        }
        let all = gdk::ContentProvider::new_union(&all);
        let done = button.clipboard().set_content(Some(&all)).is_ok();
        let told = if done { words::COPIED } else { words::COPY_FAILED };
        button.set_label(told);
        button.announce(told, gtk::AccessibleAnnouncementPriority::Medium);
        let button = button.downgrade();
        glib::timeout_add_local_once(Duration::from_secs(2), move || {
            if let Some(button) = button.upgrade() {
                button.set_label(name);
            }
        });
    });
    button
}

/// Des mots passés au surligneur.
fn marked(said: &str) -> gtk::Label {
    gtk::Label::builder().label(said).css_classes(["marked"]).halign(gtk::Align::Start).build()
}
