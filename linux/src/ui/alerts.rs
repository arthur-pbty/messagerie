//! Être prévenu, ou non : la question de l'accueil, et le réglage dans « Mon compte ».

use std::rc::Rc;

use adw::prelude::*;

use super::parts::{Shared, button, column, problem, say, sentence, spaced, text};
use crate::{
    alerts::{Alerts, State},
    words,
};

/// Proposé une fois. `answered` : la question s'en va, et le clavier avec.
pub fn offer(
    session: &Shared,
    alerts: &Rc<Alerts>,
    answered: impl Fn() + Clone + 'static,
) -> gtk::Box {
    let all = column(0);
    all.append(&text(words::NOTIFY_OFFER, ""));
    let trouble = spaced(problem(), 8, 0);
    let choices = adw::WrapBox::builder().child_spacing(8).line_spacing(8).margin_top(12).build();
    let (asked, told, session) = (alerts.clone(), trouble.clone(), session.clone());
    let done = answered.clone();
    choices.append(&button(words::NOTIFY_TURN_ON, "small-primary", move || {
        match asked.turn_on() {
            Ok(()) => {
                // La question partie, il faut bien dire où trouver l'app.
                session.notice.set(Some(words::NOTIFY_STARTED.to_owned()));
                done();
            }
            Err(code) => say(&told, &sentence(&code)),
        }
    }));
    let (asked, told) = (alerts.clone(), trouble.clone());
    choices.append(&button(words::NOTIFY_LATER, "small", move || match asked.turn_off() {
        Ok(()) => answered(),
        Err(code) => say(&told, &sentence(&code)),
    }));
    all.append(&choices);
    all.append(&trouble);
    all
}

/// Dans « Mon compte ». Caché si ce bureau n'a pas de notifications.
pub fn setting(alerts: &Rc<Alerts>) -> gtk::Box {
    let all = column(0);
    all.append(&text(words::NOTIFY, "section"));
    let told = text("", "soft");
    all.append(&told);
    let trouble = spaced(problem(), 8, 0);
    let (asked, failed, said) = (alerts.clone(), trouble.clone(), told.clone());
    let turn = button("", "small", move || {
        let done = if asked.state.get() == State::On { asked.turn_off() } else { asked.turn_on() };
        say(&failed, &done.as_ref().err().map(|code| sentence(code)).unwrap_or_default());
        if done.is_ok() {
            said.announce(&said.label(), gtk::AccessibleAnnouncementPriority::Medium);
        }
    });
    all.append(&spaced(turn.clone(), 12, 0));
    all.append(&trouble);
    // Le seul moyen, sur un bureau sans icônes à côté de l'heure.
    let quit = spaced(button(words::QUIT_APP, "link", || {}), 8, 0);
    quit.set_action_name(Some("app.quitter"));
    all.append(&quit);
    alerts.state.show(&all, move |all, state| {
        let is_on = state == State::On;
        all.set_visible(state != State::Silent);
        told.set_label(if is_on { words::NOTIFY_ON } else { words::NOTIFY_HINT });
        turn.set_label(if is_on { words::NOTIFY_TURN_OFF } else { words::NOTIFY_TURN_ON });
        quit.set_visible(is_on);
    });
    all
}
