//! Un petit menu, qui s'ouvre à côté de ce dont il parle.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use gtk::{gdk, glib};

use super::parts::{button, column};
use crate::{emojis, words};

type Act = Box<dyn FnOnce()>;

pub struct Menu {
    popover: gtk::Popover,
    all: gtk::Box,
    /// Se fait une fois le menu fermé : le clavier peut alors aller ailleurs.
    chosen: Rc<RefCell<Option<Act>>>,
    /// Il a le clavier à l'ouverture.
    first: RefCell<Option<gtk::Button>>,
}

impl Menu {
    pub fn new() -> Self {
        let all = column(0);
        let popover = gtk::Popover::builder()
            .css_classes(["choices"])
            .has_arrow(false)
            .halign(gtk::Align::Start)
            .accessible_role(gtk::AccessibleRole::Menu)
            .child(&all)
            .build();
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let moving = popover.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            let way = match key {
                gdk::Key::Up => gtk::DirectionType::Up,
                gdk::Key::Down => gtk::DirectionType::Down,
                gdk::Key::Left => gtk::DirectionType::Left,
                gdk::Key::Right => gtk::DirectionType::Right,
                _ => return glib::Propagation::Proceed,
            };
            if let Some(popover) = moving.upgrade() {
                popover.child_focus(way);
            }
            glib::Propagation::Stop
        });
        popover.add_controller(keys);
        Self { popover, all, chosen: Rc::default(), first: RefCell::default() }
    }

    fn choice(&self, said: &str, look: &str, act: impl FnOnce() + 'static) -> gtk::Button {
        let act = Cell::new(Some(act));
        let (chosen, popover) = (self.chosen.clone(), self.popover.downgrade());
        let choice = button(said, look, move || {
            if let Some(act) = act.take() {
                chosen.replace(Some(Box::new(act)));
            }
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
        });
        if let Some(label) = choice.child().and_downcast::<gtk::Label>() {
            label.set_xalign(if look == "face" { 0.5 } else { 0. });
        }
        self.first.borrow_mut().get_or_insert_with(|| choice.clone());
        choice
    }

    pub fn add(&self, said: &str, act: impl FnOnce() + 'static) {
        self.all.append(&self.choice(said, "choice", act));
    }

    /// Ce qui efface.
    pub fn add_danger(&self, said: &str, act: impl FnOnce() + 'static) {
        let choice = self.choice(said, "choice", act);
        choice.add_css_class("red");
        self.all.append(&choice);
    }

    /// Les emojis de tous les jours, puis les autres. `mine` : celui déjà mis.
    pub fn add_emojis(
        &self,
        mine: Option<&str>,
        act: impl Fn(&str) + 'static,
        other: impl FnOnce() + 'static,
    ) {
        let line = gtk::Box::builder().css_classes(["faces"]).build();
        let act = Rc::new(act);
        for emoji in emojis::USUAL {
            let act = act.clone();
            let face = self.choice(emoji, "face", move || act(emoji));
            if mine == Some(emoji) {
                face.add_css_class("mine");
            }
            line.append(&face);
        }
        let other = self.choice("", "face", other);
        other.set_icon_name("list-add-symbolic");
        other.set_tooltip_text(Some(words::OTHER_EMOJI));
        other.reset_relation(gtk::AccessibleRelation::LabelledBy);
        other.update_property(&[gtk::accessible::Property::Label(words::OTHER_EMOJI)]);
        line.append(&other);
        self.all.append(&line);
    }

    /// `parent` contient `at`, la place dont parle le menu.
    pub fn open(self, parent: &impl IsA<gtk::Widget>, at: &gdk::Rectangle, side: gtk::Align) {
        self.popover.set_halign(side);
        let chosen = self.chosen;
        hang(&self.popover, parent, at, move || {
            if let Some(act) = chosen.take() {
                act();
            }
        });
        self.popover.popup();
        if let Some(first) = self.first.take() {
            first.grab_focus();
        }
    }
}

/// Tous les emojis, ceux du système.
pub fn all_emojis(
    parent: &impl IsA<gtk::Widget>,
    at: &gdk::Rectangle,
    picked: impl Fn(&str) + 'static,
) {
    let chooser = gtk::EmojiChooser::new();
    chooser.connect_emoji_picked(move |_, emoji| picked(emoji));
    hang(chooser.upcast_ref(), parent, at, || {});
    chooser.popup();
}

/// Accroche `popover` ici, jusqu'à ce qu'il se ferme. Le clavier revient alors d'où il vient.
fn hang(
    popover: &gtk::Popover,
    parent: &impl IsA<gtk::Widget>,
    at: &gdk::Rectangle,
    closed: impl FnOnce() + 'static,
) {
    let before = parent.root().and_then(|root| root.focus()).map(|one| one.downgrade());
    popover.set_parent(parent);
    popover.set_pointing_to(Some(at));
    let after = Cell::new(Some((before, closed)));
    popover.connect_closed(move |popover| {
        let Some((before, closed)) = after.take() else { return };
        let popover = popover.clone();
        glib::idle_add_local_once(move || {
            popover.unparent();
            let before = before.and_then(|one| one.upgrade());
            if let Some(before) = before.filter(|one| one.is_mapped()) {
                before.grab_focus();
            }
            closed();
        });
    });
}

/// La place de `inside` dans `parent`.
pub fn place(inside: &impl IsA<gtk::Widget>, parent: &impl IsA<gtk::Widget>) -> gdk::Rectangle {
    let bounds = inside.compute_bounds(parent);
    bounds.map_or_else(
        || gdk::Rectangle::new(0, 0, 1, 1),
        |all| {
            gdk::Rectangle::new(
                all.x() as i32,
                all.y() as i32,
                all.width() as i32,
                all.height() as i32,
            )
        },
    )
}
