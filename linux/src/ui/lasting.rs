//! Un code qui ne dure que quelques minutes : il se crée, se montre, expire, et se refait.

use std::{
    cell::Cell,
    rc::{Rc, Weak},
    time::{Duration, SystemTime},
};

use adw::prelude::*;
use gtk::glib;

use super::parts::{button, column, problem, say, sentence, spaced, text};
use crate::{dates, words};

pub struct Lasting {
    pub widget: gtk::Box,
    /// Ce qui se montre tant que le code est bon.
    pub ready: gtk::Box,
    /// Le temps qu'il reste, à placer dans `ready`.
    pub left: gtk::Label,
    making: gtk::Label,
    trouble: gtk::Label,
    expired: gtk::Label,
    again: gtk::Button,
    /// Ce que dit `again` quand le code a expiré.
    renew: &'static str,
    until: Cell<Option<SystemTime>>,
}

impl Lasting {
    /// `make` demande un code : d'abord maintenant, puis à chaque fois qu'il en faut un autre.
    pub fn new(
        making: &str,
        expired: &str,
        renew: &'static str,
        make: impl Fn() + 'static,
    ) -> Rc<Self> {
        let lasting = Rc::new_cyclic(|this: &Weak<Self>| {
            let this = this.clone();
            Self {
                widget: column(0),
                ready: column(0),
                left: text("", "soft"),
                making: text(making, "soft"),
                trouble: spaced(problem(), 0, 16),
                expired: spaced(text(expired, ""), 0, 16),
                again: button("", "primary", move || {
                    if let Some(this) = this.upgrade() {
                        this.wait();
                        make();
                    }
                }),
                renew,
                until: Cell::default(),
            }
        });
        for one in lasting.parts() {
            lasting.widget.append(&one);
        }
        lasting.wait();
        let counting = Rc::downgrade(&lasting);
        glib::timeout_add_local(Duration::from_secs(1), move || match counting.upgrade() {
            Some(lasting) => {
                lasting.count();
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });
        lasting
    }

    fn parts(&self) -> [gtk::Widget; 5] {
        [
            self.making.clone().upcast(),
            self.trouble.clone().upcast(),
            self.expired.clone().upcast(),
            self.again.clone().upcast(),
            self.ready.clone().upcast(),
        ]
    }

    fn show(&self, shown: &[&gtk::Widget]) {
        for one in self.parts() {
            one.set_visible(shown.contains(&&one));
        }
    }

    fn wait(&self) {
        self.until.set(None);
        say(&self.trouble, "");
        self.show(&[self.making.upcast_ref()]);
    }

    /// Un code tout neuf, qui se dessine dans `ready`.
    pub fn renewed(&self, seconds: i64) {
        while let Some(old) = self.ready.first_child() {
            self.ready.remove(&old);
        }
        let lasts = Duration::from_secs(u64::try_from(seconds).unwrap_or(0));
        self.until.set(Some(SystemTime::now() + lasts));
        self.show(&[self.ready.upcast_ref()]);
        self.count();
    }

    pub fn fail(&self, code: &str) {
        self.until.set(None);
        if code == "expired" {
            self.again.set_label(self.renew);
            self.show(&[self.expired.upcast_ref(), self.again.upcast_ref()]);
        } else {
            self.again.set_label(words::RETRY);
            self.show(&[self.trouble.upcast_ref(), self.again.upcast_ref()]);
            say(&self.trouble, &sentence(code));
        }
    }

    /// Le code affiché marche encore.
    pub fn is_good(&self) -> bool {
        self.until.get().is_some()
    }

    fn count(&self) {
        let Some(until) = self.until.get() else { return };
        let left = until.duration_since(SystemTime::now()).unwrap_or_default();
        if left.is_zero() {
            self.fail("expired");
            return;
        }
        let left = i64::try_from(left.as_millis().div_ceil(1000)).unwrap_or(0);
        self.left.set_label(&dates::remaining(left));
    }
}
