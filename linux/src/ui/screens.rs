//! Les écrans, un par un.

use std::rc::Rc;

use adw::prelude::*;

use super::{
    parts::{Shared, Sheet, View, button, column, late, text},
    question::{self, Answer},
};
use crate::{
    session::{Screen, Trouble},
    words,
};

pub fn opening() -> View {
    let said = text(words::OPENING, "");
    said.set_halign(gtk::Align::Center);
    said.set_valign(gtk::Align::Center);
    said.set_vexpand(true);
    late(&said);
    View { widget: said.upcast(), enter: Rc::new(|| {}) }
}

pub fn unavailable(session: &Shared, trouble: Trouble) -> View {
    let sheet = Sheet::new(words::UNAVAILABLE_TITLE);
    let advice = match trouble {
        Trouble::Passing => words::UNAVAILABLE_ADVICE,
        Trouble::Unreadable | Trouble::Stuck => words::UNREADABLE_ADVICE,
    };
    sheet.inside.append(&text(advice, ""));
    let buttons = column(12);
    buttons.set_margin_top(32);
    let again = session.clone();
    buttons.append(&button(words::RETRY, "primary", move || again.open()));
    if trouble == Trouble::Stuck {
        let (session, from) = (session.clone(), sheet.inside.downgrade());
        buttons.append(&button(words::START_OVER, "danger", move || {
            let Some(from) = from.upgrade() else { return };
            let session = session.clone();
            let erase = Answer::new(words::START_OVER_ACTION, "danger", move || {
                let session = session.clone();
                async move { session.start_over().await }
            });
            let (name, said) = (words::START_OVER_TITLE, words::START_OVER_TEXT);
            question::ask(&from, name, said, words::CANCEL, [erase]);
        }));
    }
    sheet.inside.append(&buttons);
    sheet.view()
}

pub fn welcome(session: &Shared) -> View {
    let sheet = Sheet::new(words::WELCOME_TITLE);
    sheet.inside.append(&text(words::WELCOME_INTRO, ""));
    let buttons = column(12);
    buttons.set_margin_top(32);
    let ways = [
        (words::WELCOME_SIGN_UP, "primary", Screen::SignUp),
        (words::WELCOME_LOGIN, "plain", Screen::Login),
    ];
    for (name, look, screen) in ways {
        let session = session.clone();
        buttons.append(&button(name, look, move || session.go(screen.clone())));
    }
    sheet.inside.append(&buttons);
    sheet.view()
}

pub fn conversations(session: &Shared) -> View {
    let sheet = Sheet::new(words::CONVERSATIONS);
    let going = session.clone();
    sheet.inside.append(&button(words::ACCOUNT, "link", move || going.go(Screen::Account)));
    sheet.inside.append(&text(words::CONVERSATIONS_EMPTY, ""));
    sheet.view()
}
