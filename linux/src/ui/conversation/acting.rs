//! Ce qu'on fait d'un message.

use std::{cell::Cell, rc::Rc};

use adw::prelude::*;
use gtk::{gdk, glib};
use messagerie_app::Message;

use super::Page;
use crate::{
    rows::{self, Deeds},
    session::Screen,
    ui::{
        balloon::{Act, Row},
        file,
        menu::{self, Menu},
        question::{self, Answer},
    },
    words,
};

impl Page {
    pub(super) fn act(self: &Rc<Self>, row: &Rc<Row>, act: Act) {
        let shown = row.shown.borrow().shown.clone();
        match act {
            Act::Menu(at) => self.open_menu(row, at),
            Act::Discard => self.composer.discard(shown),
            Act::Retry => {
                if let Some(outgoing) = shown.outgoing {
                    self.composer.does(async move |sender| sender.retry(&outgoing.id).await);
                }
            }
            Act::Follow(message) => self.trace(message),
            Act::Open => {
                let shelf = row.shown.borrow().shelf.clone();
                if let Some(shelf) = shelf {
                    self.viewed.replace(Some(row.key()));
                    self.session.go(Screen::Viewer(shelf));
                }
            }
            Act::Save => {
                if let Some(shelf) = &row.shown.borrow().shelf {
                    file::save(&self.session, shelf);
                }
            }
            // Toucher sa réaction la retire, toucher celle de l'ami la reprend.
            Act::Mark(mark) => self.react(shown.message, (!mark.mine).then_some(mark.emoji)),
        }
    }

    /// Le menu du message qui a le clavier.
    pub(super) fn open_pointed(self: &Rc<Self>) {
        let pointed = self.pointed.borrow().clone();
        let row = self.rows.borrow().iter().find(|row| Some(row.key()) == pointed).cloned();
        if let Some(row) = row {
            self.open_menu(&row, None);
        }
    }

    /// `at` : là où la personne a cliqué.
    fn open_menu(self: &Rc<Self>, row: &Rc<Row>, at: Option<gdk::Rectangle>) {
        let balloon = row.shown.borrow().clone();
        let can = balloon.deeds();
        if can == Deeds::default() {
            return;
        }
        let (menu, message) = (Menu::new(), balloon.shown.message.clone());
        if can.answer {
            let mine = balloon.marks().into_iter().find(|one| one.mine).map(|one| one.emoji);
            let (page, of, before) = (self.clone(), message.clone(), mine.clone());
            let react = move |emoji: &str| {
                let wanted = (before.as_deref() != Some(emoji)).then(|| emoji.to_owned());
                page.react(of.clone(), wanted);
            };
            let (page, from, of) = (self.clone(), row.clone(), message.clone());
            menu.add_emojis(mine.as_deref(), react, move || {
                let picked = move |emoji: &str| page.react(of.clone(), Some(emoji.to_owned()));
                menu::all_emojis(&from.widget, &from.place(), picked);
            });
            let (composer, of) = (self.composer.clone(), message.clone());
            menu.add(words::REPLY, move || composer.reply(&of));
        }
        if can.copy {
            let said = row.chosen().filter(|part| !part.is_empty());
            let said = said.unwrap_or_else(|| message.text.clone());
            let clipboard = self.list.clipboard();
            menu.add(words::COPY, move || clipboard.set_text(&said));
        }
        if can.edit {
            let (composer, of) = (self.composer.clone(), message.clone());
            menu.add(words::EDIT, move || composer.edit(&of, &of.text));
        }
        if can.save {
            let (page, from) = (self.clone(), row.clone());
            menu.add(words::SAVE, move || page.act(&from, Act::Save));
        }
        let page = self.clone();
        menu.add_danger(words::DELETE, move || page.delete(message, can.delete_for_all));
        let by_side = if balloon.mine() { gtk::Align::End } else { gtk::Align::Start };
        let side = if at.is_some() { gtk::Align::Start } else { by_side };
        menu.open(&row.widget, &at.unwrap_or_else(|| row.place()), side);
    }

    fn react(self: &Rc<Self>, message: Message, emoji: Option<String>) {
        self.composer.does(async move |sender| sender.react(&message, emoji.as_deref()).await);
    }

    fn delete(self: &Rc<Self>, message: Message, for_all: bool) {
        let Some(now) = self.now() else { return };
        let name = rows::name(&now);
        let mut said = words::for_me_use(name);
        let mut answers = Vec::new();
        if for_all {
            said = format!("{said}\n\n{}", words::for_all_use(name));
            let (composer, of) = (self.composer.clone(), message.clone());
            // Se voit tout de suite, et se défait si ça échoue.
            answers.push(Answer::new(words::FOR_ALL, "danger", move || {
                let of = of.clone();
                composer.does(async move |sender| sender.delete_for_all(&of).await);
                std::future::ready(Ok(()))
            }));
        }
        let sender = self.composer.sender();
        answers.push(Answer::new(words::FOR_ME, "danger", move || {
            let (sender, of) = (sender.clone(), message.clone());
            async move { sender.delete_for_me(&of).await }
        }));
        let (title, no) = (words::DELETE_MESSAGE_TITLE, words::CANCEL);
        let dialog = question::ask(&self.session, &self.list, title, &said, no, answers);
        let page = Rc::downgrade(self);
        dialog.connect_closed(move |_| {
            let page = page.clone();
            glib::idle_add_local_once(move || {
                // Le message qui avait le clavier n'est plus là.
                let Some(page) = page.upgrade().filter(|page| page.list.is_mapped()) else {
                    return;
                };
                let held = page.list.root().and_then(|root| root.focus());
                if held.is_none_or(|one| !one.is_mapped()) {
                    page.enter();
                }
            });
        });
    }

    /// Montre le message cité, quitte à lire les pages d'avant.
    fn trace(self: &Rc<Self>, message: String) {
        // Sans retenir la page : la même discussion a pu se rouvrir entre-temps.
        let (page, discussion) = (Rc::downgrade(self), self.discussion.clone());
        glib::spawn_future_local(async move {
            let is_there = discussion.reach(&message).await;
            let Some(page) = page.upgrade().filter(|page| is_there && page.list.is_mapped()) else {
                return;
            };
            let rows = page.rows.borrow();
            let row = rows.iter().find(|row| row.shown.borrow().shown.message.id == message);
            let Some(row) = row.cloned() else { return };
            drop(rows);
            page.follows.set(false);
            // Les pages lues à l'instant n'ont leur place qu'à l'image suivante.
            let frames = Cell::new(0);
            page.list.clone().add_tick_callback(move |_, _| {
                frames.set(frames.get() + 1);
                if frames.get() < 3 {
                    return glib::ControlFlow::Continue;
                }
                page.point(&row.key());
                row.widget.grab_focus();
                page.reveal();
                row.flash();
                glib::ControlFlow::Break
            });
        });
    }
}
