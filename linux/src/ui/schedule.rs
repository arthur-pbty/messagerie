//! Choisir quand un message partira.

use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
};

use adw::prelude::*;
use gtk::glib;
use messagerie_app::Message;

use super::{
    parts::{Shared, button, column, say, text},
    question::{Answer, Fit, Question},
};
use crate::{dates, moments, words};

struct Schedule {
    at: Cell<i64>,
    /// Les heures proposées.
    near: OnceCell<Vec<(gtk::Button, i64)>>,
    day: gtk::MenuButton,
    calendar: gtk::Calendar,
    hour: gtk::SpinButton,
    minute: gtk::SpinButton,
    /// Faible : ce bouton garde déjà ceci.
    submit: OnceCell<glib::WeakRef<gtk::Button>>,
    trouble: gtk::Label,
    fit: Fit,
    /// L'app remplit elle-même les champs : ce n'est pas un choix.
    filling: Cell<bool>,
}

/// `message` : déjà programmé, son texte peut changer aussi. `confirm` rend le code de l'erreur.
pub fn ask<F>(
    session: &Shared,
    from: &impl IsA<gtk::Widget>,
    message: Option<&Message>,
    confirm: impl Fn(i64, String) -> F + 'static,
) where
    F: Future<Output = Result<(), String>> + 'static,
{
    let now = dates::now();
    let question = Question::new(session, words::SCHEDULE);
    let inside = &question.inside;
    inside.set_spacing(16);

    let written = gtk::TextView::builder()
        .wrap_mode(gtk::WrapMode::WordChar)
        .accepts_tab(false)
        .top_margin(9)
        .bottom_margin(9)
        .left_margin(12)
        .right_margin(12)
        .build();
    written.update_property(&[gtk::accessible::Property::Label(words::SCHEDULE_MESSAGE)]);
    if let Some(message) = message {
        let buffer = written.buffer();
        buffer.set_text(&message.text);
        buffer.place_cursor(&buffer.end_iter());
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(170)
            .css_classes(["field"])
            .child(&written)
            .build();
        inside.append(&named(words::SCHEDULE_MESSAGE, &scroll));
    }

    let schedule = Rc::new(Schedule {
        at: Cell::new(now),
        near: OnceCell::new(),
        day: gtk::MenuButton::builder().css_classes(["day-button"]).build(),
        calendar: gtk::Calendar::new(),
        hour: turning(23, words::SCHEDULE_TIME),
        minute: turning(59, words::SCHEDULE_MINUTES),
        submit: OnceCell::new(),
        trouble: question.trouble.clone(),
        fit: question.fit.clone(),
        filling: Cell::default(),
    });
    let offers = adw::WrapBox::builder().child_spacing(8).line_spacing(8).build();
    let near = moments::near(now).into_iter().map(|(name, at)| {
        let here = Rc::downgrade(&schedule);
        let offer = button(name, "small", move || {
            if let Some(schedule) = here.upgrade() {
                schedule.choose(at);
            }
        });
        offers.append(&offer);
        (offer, at)
    });
    let near: Vec<_> = near.collect();
    let first = near.first().cloned();
    let _ = schedule.near.set(near);
    inside.append(&offers);

    let month = gtk::Popover::builder().child(&schedule.calendar).build();
    schedule.day.set_popover(Some(&month));
    inside.append(&named(words::SCHEDULE_DAY, &schedule.day));
    let time = gtk::Box::builder().spacing(8).build();
    time.append(&schedule.hour);
    time.append(&text(":", "strong"));
    time.append(&schedule.minute);
    inside.append(&named(words::SCHEDULE_TIME, &time));
    schedule.listen();

    let (chosen, buffer) = (schedule.clone(), written.buffer());
    let submit = question.answer(Answer::new("", "primary", move || {
        let at = chosen.at.get();
        let said = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).to_string();
        // Le temps a pu passer depuis l'ouverture.
        let refused = moments::refusal(at, dates::now());
        let sent = refused.is_none().then(|| confirm(at, said));
        async move {
            match sent {
                Some(sent) => sent.await,
                None => Err(refused.unwrap_or_default().to_owned()),
            }
        }
    }));
    let _ = schedule.submit.set(submit.downgrade());
    question.leaves(words::CANCEL, "plain");
    let before = message.and_then(|one| one.at).filter(|at| *at > now);
    // Il y a toujours une heure proposée ; sinon, dans une heure.
    let soon = first.as_ref().map_or(now + 3_600, |(_, at)| *at);
    schedule.choose(before.unwrap_or(soon));
    match first.filter(|_| message.is_none()) {
        Some((first, _)) => question.present(from, &first),
        None => question.present(from, &written),
    }
}

/// Un titre au-dessus d'un champ, qui porte déjà ce nom.
fn named(name: &str, field: &impl IsA<gtk::Widget>) -> gtk::Box {
    let all = column(6);
    let label = text(name, "strong");
    label.set_accessible_role(gtk::AccessibleRole::Presentation);
    all.append(&label);
    all.append(field);
    all
}

/// Un nombre sur deux chiffres, de 0 à `last`, puis de nouveau 0.
fn turning(last: u32, name: &str) -> gtk::SpinButton {
    let turning = gtk::SpinButton::with_range(0., last.into(), 1.);
    turning.set_wrap(true);
    turning.set_numeric(true);
    turning.set_width_chars(2);
    turning.connect_output(|turning| {
        turning.set_text(&format!("{:02}", turning.value_as_int()));
        glib::Propagation::Stop
    });
    turning.update_property(&[gtk::accessible::Property::Label(name)]);
    turning
}

impl Schedule {
    fn listen(self: &Rc<Self>) {
        let picked = Rc::downgrade(self);
        let pick = move || {
            if let Some(schedule) = picked.upgrade().filter(|one| !one.filling.get()) {
                schedule.pick();
            }
        };
        for turning in [&self.hour, &self.minute] {
            let pick = pick.clone();
            turning.connect_value_changed(move |_| pick());
        }
        self.calendar.connect_day_selected(move |_| pick());
    }

    fn pick(&self) {
        let (hour, minute) = (self.hour.value_as_int(), self.minute.value_as_int());
        if let Some(at) = moments::on(&self.calendar.date(), 0, hour, minute) {
            self.choose(at);
        }
    }

    fn choose(&self, at: i64) {
        self.at.set(at);
        say(&self.trouble, "");
        self.filling.set(true);
        if let Ok(here) = glib::DateTime::from_unix_local(at) {
            self.calendar.select_day(&here);
            self.hour.set_value(here.hour().into());
            self.minute.set_value(here.minute().into());
        }
        self.filling.set(false);
        let date = dates::date(at);
        self.day.set_label(&date);
        let name = words::said(words::SCHEDULE_DAY, &date);
        self.day.update_property(&[gtk::accessible::Property::Label(&name)]);
        for (offer, one) in self.near.get().into_iter().flatten() {
            offer.set_css_classes(&[if *one == at { "small-primary" } else { "small" }]);
        }
        if let Some(submit) = self.submit.get().and_then(glib::WeakRef::upgrade) {
            submit.set_label(&words::schedule_for(&dates::moment(at, dates::now())));
        }
        self.fit.fit();
    }
}
