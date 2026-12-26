//! Les messages programmés d'une discussion.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use messagerie_app::Message;

use super::{
    parts::{
        Shared, Sheet, View, button, column, minutely, problem, say, selectable, sentence, text,
    },
    question::{self, Answer},
    schedule,
};
use crate::{
    dates,
    rows::{self, Planned},
    scheduled::Scheduled,
    words,
};

struct Page {
    session: Shared,
    id: String,
    scheduled: Rc<Scheduled>,
    to: gtk::Label,
    told: gtk::Label,
    trouble: gtk::Label,
    again: gtk::Button,
    nothing: gtk::Label,
    list: gtk::Box,
    shown: RefCell<Vec<Planned>>,
    /// Pourquoi « Envoyer maintenant » n'a pas marché.
    failed: RefCell<Option<String>>,
    busy: Cell<bool>,
    enter: Rc<dyn Fn()>,
}

pub fn scheduled(session: &Shared, id: &str) -> Option<View> {
    if !session.conversations.get().iter().any(|one| one.id == id) {
        return None;
    }
    let sheet = Sheet::back(words::SCHEDULED, session);
    let all = sheet.inside.clone();
    let scheduled = Scheduled::new(session, id);
    let reading = scheduled.clone();
    let view = sheet.reads();
    let page = Rc::new(Page {
        session: session.clone(),
        id: id.to_owned(),
        scheduled,
        to: text("", "soft"),
        told: text("", "strong"),
        trouble: problem(),
        again: button(words::RETRY, "small", move || reading.read()),
        nothing: text(words::SCHEDULED_EMPTY, ""),
        list: column(0),
        shown: RefCell::default(),
        failed: RefCell::default(),
        busy: Cell::default(),
        enter: view.enter.clone(),
    });
    page.told.set_visible(false);
    let parts: [(&gtk::Widget, i32); 6] = [
        (page.to.upcast_ref(), 0),
        (page.told.upcast_ref(), 12),
        (page.trouble.upcast_ref(), 12),
        (page.again.upcast_ref(), 8),
        (page.nothing.upcast_ref(), 16),
        (page.list.upcast_ref(), 0),
    ];
    for (part, above) in parts {
        part.set_margin_top(above);
        all.append(part);
    }
    page.scheduled.notice.watch(&page, |page, notice| {
        say(&page.told, &notice.unwrap_or_default());
    });
    page.scheduled.messages.watch(&page, |page, _| page.show());
    page.scheduled.failure.watch(&page, |page, _| page.show());
    session.conversations.watch(&page, |page, _| page.show());
    // Avec le réseau reviennent ceux des autres appareils.
    session.online.watch(&page, |page, _| page.scheduled.read());
    minutely(&page, |page| page.show());
    page.show();
    page.scheduled.read();
    Some(view.keeping(page))
}

impl Page {
    fn show(self: &Rc<Self>) {
        let all = self.session.conversations.get();
        let Some(now) = all.iter().find(|one| one.id == self.id) else { return };
        self.to.set_label(&words::scheduled_to(rows::name(now)));
        let messages = self.scheduled.messages.get();
        let read = messages.as_deref().map(Vec::as_slice).unwrap_or_default();
        let planned = rows::planned(read, dates::now(), rows::are_friends(now));
        let failure = self.scheduled.failure.get();
        self.again.set_visible(failure.is_some());
        let failure = self.failed.borrow().clone().or(failure);
        self.nothing.set_visible(messages.is_some_and(|all| all.is_empty()) && failure.is_none());
        say(&self.trouble, &failure.map(|code| sentence(&code)).unwrap_or_default());
        if *self.shown.borrow() == planned {
            return;
        }
        let had_keyboard = self.list.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN);
        while let Some(old) = self.list.first_child() {
            self.list.remove(&old);
        }
        for one in &planned {
            self.list.append(&self.line(one));
        }
        self.shown.replace(planned);
        if had_keyboard {
            (self.enter)();
        }
    }

    fn line(self: &Rc<Self>, one: &Planned) -> gtk::Box {
        let line = column(8);
        line.set_margin_top(28);
        line.append(&text(&one.moment, "section"));
        let said = text(&one.text, "");
        selectable(&said);
        let paper = column(0);
        paper.set_css_classes(&["balloon"]);
        paper.set_halign(gtk::Align::Start);
        paper.append(&said);
        line.append(&paper);
        if let Some(trouble) = one.trouble {
            line.append(&text(trouble, "problem"));
        }
        if let Some(waits) = one.waits {
            line.append(&text(waits, "soft"));
        }
        let buttons = adw::WrapBox::builder().child_spacing(12).line_spacing(12).build();
        let act = |name: &str, look: &str, act: fn(&Rc<Self>, &Message)| {
            let (page, message) = (Rc::downgrade(self), one.message.clone());
            let button = button(name, look, move || {
                if let Some(page) = page.upgrade() {
                    act(&page, &message);
                }
            });
            button.update_property(&[gtk::accessible::Property::Description(&one.text)]);
            buttons.append(&button);
        };
        if one.can_change {
            act(words::EDIT, "small", Self::change);
            act(words::SEND_NOW, "small", Self::send_now);
        }
        act(words::DELETE, "small-danger", Self::remove);
        line.append(&buttons);
        line
    }

    fn change(self: &Rc<Self>, message: &Message) {
        self.failed.take();
        let (scheduled, changed) = (self.scheduled.clone(), message.clone());
        schedule::ask(&self.session, &self.list, Some(message), move |at, text| {
            let (scheduled, message) = (scheduled.clone(), changed.clone());
            async move { scheduled.change(&message, &text, Some(at)).await }
        });
    }

    fn send_now(self: &Rc<Self>, message: &Message) {
        if self.busy.replace(true) {
            return;
        }
        let (page, message) = (self.clone(), message.clone());
        // Fermer l'app attend la réponse.
        self.session.run(async move |_| {
            let sent = page.scheduled.change(&message, &message.text, None).await;
            page.failed.replace(sent.err());
            page.busy.set(false);
            page.show();
        });
    }

    fn remove(self: &Rc<Self>, message: &Message) {
        self.failed.take();
        let (scheduled, gone) = (self.scheduled.clone(), message.clone());
        let remove = Answer::new(words::DELETE, "danger", move || {
            let (scheduled, message) = (scheduled.clone(), gone.clone());
            async move { scheduled.remove(&message).await }
        });
        let (name, said) = (words::UNSCHEDULE_TITLE, words::UNSCHEDULE_TEXT);
        question::ask(&self.session, &self.list, name, said, words::KEEP, [remove]);
    }
}
