//! Choisir une durée, ou aucune.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;

use super::parts::column;
use crate::dates;

pub struct Durations {
    pub widget: gtk::Box,
    /// Ce qui est écrit pour « aucune ».
    none: &'static str,
    choices: &'static [u32],
    all: RefCell<Vec<(Option<u32>, gtk::CheckButton)>>,
    /// L'app coche elle-même : ce n'est pas un choix.
    filling: Cell<bool>,
    chosen: Box<dyn Fn()>,
}

impl Durations {
    pub fn new(
        none: &'static str,
        choices: &'static [u32],
        chosen: impl Fn() + 'static,
    ) -> Rc<Self> {
        Rc::new(Self {
            widget: column(0),
            none,
            choices,
            all: RefCell::default(),
            filling: Cell::default(),
            chosen: Box::new(chosen),
        })
    }

    pub fn value(&self) -> Option<u32> {
        self.all.borrow().iter().find(|(_, one)| one.is_active()).and_then(|(value, _)| *value)
    }

    /// Le clavier va sur la durée cochée.
    pub fn enter(&self) {
        let ticked = self.all.borrow().iter().find(|(_, one)| one.is_active()).cloned();
        if let Some((_, one)) = ticked {
            one.grab_focus();
        }
    }

    /// Coche `value`. Une autre app a pu en choisir une qu'on ne propose pas.
    pub fn fill(self: &Rc<Self>, value: Option<u32>) {
        let other = value.filter(|value| !self.choices.contains(value));
        let wanted = [None].into_iter().chain(other.map(Some));
        let wanted: Vec<_> = wanted.chain(self.choices.iter().copied().map(Some)).collect();
        self.filling.set(true);
        if self.all.borrow().iter().map(|(value, _)| *value).ne(wanted.iter().copied()) {
            self.offer(&wanted);
        }
        let ticked = self.all.borrow().iter().find(|(one, _)| *one == value).cloned();
        if let Some((_, one)) = ticked {
            one.set_active(true);
        }
        self.filling.set(false);
    }

    fn offer(self: &Rc<Self>, wanted: &[Option<u32>]) {
        for (_, old) in self.all.take() {
            self.widget.remove(&old);
        }
        let mut first: Option<gtk::CheckButton> = None;
        for value in wanted {
            let said = value.map_or(self.none.to_owned(), dates::duration);
            let one = gtk::CheckButton::with_label(&said);
            one.set_group(first.as_ref());
            first.get_or_insert_with(|| one.clone());
            let here = Rc::downgrade(self);
            one.connect_toggled(move |one| {
                let here = here.upgrade().filter(|here| one.is_active() && !here.filling.get());
                if let Some(here) = here {
                    (here.chosen)();
                }
            });
            self.widget.append(&one);
            self.all.borrow_mut().push((*value, one));
        }
    }
}
