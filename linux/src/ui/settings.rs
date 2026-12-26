//! Les réglages du compte, sur son écran.

use std::{
    cell::Cell,
    rc::{Rc, Weak},
};

use adw::prelude::*;
use gtk::glib;

use super::{
    durations::Durations,
    parts::{Shared, button, column, problem, say, sentence, spaced, text},
    question::{self, Answer},
};
use crate::{
    dates,
    privacy::{CHOICES, Privacy},
    words,
};

pub struct SettingsView {
    pub widget: gtk::Box,
    session: Shared,
    privacy: Rc<Privacy>,
    /// Caché tant que le serveur n'a pas répondu.
    inside: gtk::Box,
    presence: gtk::CheckButton,
    kept: Rc<Durations>,
    apply: gtk::Button,
    done: gtk::Label,
    room: gtk::Label,
    refused: gtk::Label,
    applying: Cell<bool>,
    again: gtk::Button,
}

impl SettingsView {
    pub fn new(session: &Shared) -> Rc<Self> {
        let view = Rc::new_cyclic(|this: &Weak<Self>| {
            let acts = |act: fn(&Rc<Self>)| {
                let this = this.clone();
                move || {
                    if let Some(this) = this.upgrade() {
                        act(&this);
                    }
                }
            };
            Self {
                widget: column(0),
                session: session.clone(),
                privacy: Privacy::new(session),
                inside: column(0),
                presence: gtk::CheckButton::with_label(words::PRESENCE),
                kept: Durations::new(words::KEEP_FOREVER, &CHOICES, acts(Self::choose)),
                apply: spaced(button(words::APPLY, "small", acts(Self::apply)), 12, 0),
                done: spaced(text(words::DONE, "soft"), 12, 0),
                room: spaced(text("", "soft"), 24, 0),
                refused: spaced(problem(), 12, 0),
                applying: Cell::default(),
                again: spaced(button(words::RETRY, "small", acts(Self::read)), 8, 0),
            }
        });
        view.lay();
        view.follow();
        view
    }

    fn lay(&self) {
        let inside = &self.inside;
        inside.append(&spaced(self.presence.clone(), 8, 0));
        inside.append(&text(words::PRESENCE_HINT, "soft"));
        inside.append(&spaced(text(words::KEEP_MESSAGES, "strong"), 20, 0));
        inside.append(&spaced(text(words::KEEP_HINT, "soft"), 0, 8));
        inside.append(&self.kept.widget);
        inside.append(&self.apply);
        self.done.set_accessible_role(gtk::AccessibleRole::Status);
        inside.append(&self.done);
        self.widget.append(&text(words::PRIVACY, "section"));
        self.widget.append(inside);
        self.widget.append(&self.refused);
        self.widget.append(&self.again);
        self.widget.append(&self.room);
    }

    fn follow(self: &Rc<Self>) {
        let privacy = &self.privacy;
        privacy.known.watch(self, |view, _| view.paint());
        privacy.keep.watch(self, |view, _| view.paint());
        privacy.saved.watch(self, |view, _| view.paint());
        privacy.failure.watch(self, |view, _| view.paint());
        privacy.storage.watch(self, |view, _| view.paint());
        let view = Rc::downgrade(self);
        self.presence.connect_toggled(move |presence| {
            if let Some(view) = view.upgrade() {
                // Coché par l'app elle-même, rien n'est demandé.
                let (privacy, wanted) = (view.privacy.clone(), presence.is_active());
                view.session.run(async move |_| privacy.show(wanted).await);
            }
        });
        // Relus à chaque retour sur l'écran.
        let view = Rc::downgrade(self);
        self.widget.connect_map(move |_| {
            if let Some(view) = view.upgrade() {
                view.read();
            }
        });
        self.paint();
    }

    fn read(self: &Rc<Self>) {
        let privacy = self.privacy.clone();
        glib::spawn_future_local(async move { privacy.read().await });
    }

    fn choose(self: &Rc<Self>) {
        self.privacy.choose(self.kept.value());
    }

    fn paint(&self) {
        let privacy = &self.privacy;
        let (known, keep, saved) = (privacy.known.get(), privacy.keep.get(), privacy.saved.get());
        self.inside.set_visible(known.is_some());
        if let Some(known) = &known {
            self.presence.set_active(known.presence);
            self.kept.fill(keep);
            // Avant qu'il parte, le clavier va juste à côté : la page ne bouge pas.
            if self.again.has_focus() {
                self.presence.grab_focus();
            }
            let changed = keep != known.keep;
            if !changed && self.apply.has_focus() {
                self.kept.enter();
            }
            self.apply.set_visible(changed);
        }
        if saved && !self.done.is_visible() {
            let polite = gtk::AccessibleAnnouncementPriority::Medium;
            self.done.announce(words::DONE, polite);
        }
        self.done.set_visible(saved);
        let failure = privacy.failure.get();
        say(&self.refused, &failure.as_deref().map(sentence).unwrap_or_default());
        self.again.set_visible(known.is_none() && failure.is_some());
        let room = privacy.storage.get().map(|storage| {
            words::storage_use(&words::size(storage.used), &words::size(storage.limit))
        });
        self.room.set_visible(room.is_some());
        self.room.set_label(&room.unwrap_or_default());
    }

    fn apply(self: &Rc<Self>) {
        // Deux fois de suite, la question s'ouvrirait deux fois.
        if self.applying.replace(true) {
            return;
        }
        let view = self.clone();
        self.session.run(async move |_| {
            let privacy = &view.privacy;
            // Un autre appareil a pu la changer : sans le savoir, on ne dirait pas ce qui va
            // disparaître.
            let checked = privacy.check().await;
            view.applying.set(false);
            let chosen = privacy.keep.get().filter(|_| checked.is_ok() && privacy.shortens());
            if let Some(chosen) = chosen {
                view.warn(chosen);
                return;
            }
            let done = match checked {
                Ok(()) => privacy.apply().await,
                Err(code) => Err(code),
            };
            privacy.failure.set(done.err());
        });
    }

    /// Des messages vont disparaître.
    fn warn(&self, chosen: u32) {
        // Après la question, le clavier revient d'où il venait, et ce bouton n'y sera plus.
        self.kept.enter();
        let privacy = self.privacy.clone();
        let shorten = Answer::new(words::SHORTEN_ACTION, "danger", move || {
            let privacy = privacy.clone();
            async move { privacy.apply().await }
        });
        let title = words::shorten_title(&dates::duration(chosen));
        let said = words::SHORTEN_TEXT;
        question::ask(&self.session, &self.widget, &title, said, words::CANCEL, [shorten]);
    }
}
