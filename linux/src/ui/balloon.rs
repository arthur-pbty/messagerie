//! Un message, dans sa bulle.

use std::cell::RefCell;

use adw::prelude::*;
use gtk::glib;
use messagerie_app::{Content, State};

use super::parts::{button, column, problem, say, text};
use crate::{links, rows::Balloon, words};

const WIDEST: i32 = 544;
/// Le vide de l'autre côté : il dit de qui est le message.
const BESIDE: i32 = 48;

mod imp {
    use adw::subclass::prelude::*;
    use gtk::{glib, prelude::*};

    #[derive(Default)]
    pub struct Item;

    #[glib::object_subclass]
    impl ObjectSubclass for Item {
        const NAME: &'static str = "MessagerieItem";
        type Type = super::Item;
        type ParentType = gtk::Widget;

        fn class_init(class: &mut Self::Class) {
            class.set_layout_manager_type::<gtk::BinLayout>();
            class.set_accessible_role(gtk::AccessibleRole::ListItem);
        }
    }

    impl ObjectImpl for Item {
        fn dispose(&self) {
            while let Some(inside) = self.obj().first_child() {
                inside.unparent();
            }
        }
    }

    impl WidgetImpl for Item {}
}

glib::wrapper! {
    /// Une ligne qui prend le clavier : une `gtk::Box` le laisse à ce qu'elle contient.
    pub struct Item(ObjectSubclass<imp::Item>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

pub struct Row {
    /// Ce qui prend le clavier, et que lit un lecteur d'écran.
    pub widget: Item,
    pub shown: RefCell<Balloon>,
    said: RefCell<Option<gtk::Label>>,
    discard: Box<dyn Fn(&str)>,
}

impl Row {
    pub fn new(balloon: Balloon, discard: impl Fn(&str) + 'static) -> Self {
        let widget: Item = glib::Object::new();
        widget.add_css_class("message");
        Self {
            widget,
            shown: RefCell::new(balloon),
            said: RefCell::default(),
            discard: Box::new(discard),
        }
    }

    pub fn key(&self) -> String {
        self.shown.borrow().shown.key.clone()
    }

    /// Le clavier ne s'arrête que sur un message, et sur ses liens.
    pub fn point(&self, here: bool) {
        self.widget.set_focusable(here);
        if let Some(said) = &*self.said.borrow() {
            said.set_can_focus(here && said.uses_markup());
        }
    }

    /// Le texte choisi à la souris.
    pub fn chosen(&self) -> Option<String> {
        let said = self.said.borrow();
        let said = said.as_ref()?;
        let (from, to) = said.selection_bounds()?;
        let (from, to) = (usize::try_from(from).ok()?, usize::try_from(to).ok()?);
        Some(said.text().chars().skip(from).take(to - from).collect())
    }

    /// Plus rien de choisi.
    pub fn release(&self) {
        if let Some(said) = &*self.said.borrow() {
            said.select_region(0, 0);
        }
    }

    /// Tout ce que dit le message.
    pub fn whole(&self) -> Option<String> {
        self.said.borrow().as_ref().map(|said| said.text().to_string())
    }
}

impl Row {
    pub fn show(self: &std::rc::Rc<Self>, balloon: Balloon) {
        if *self.shown.borrow() != balloon {
            self.shown.replace(balloon);
            self.fill();
        }
    }

    pub fn fill(self: &std::rc::Rc<Self>) {
        while let Some(old) = self.widget.first_child() {
            old.unparent();
        }
        let balloon = self.shown.borrow();
        let message = &balloon.shown.message;
        let mine = balloon.mine();
        self.widget.update_property(&[gtk::accessible::Property::Label(&balloon.aloud())]);

        let whole = column(0);
        if let Some(day) = &balloon.day {
            let day = text(day, "day");
            day.set_halign(gtk::Align::Center);
            day.set_margin_top(18);
            day.set_margin_bottom(12);
            whole.append(&day);
        }

        let all = column(0);
        all.set_margin_bottom(if balloon.last || balloon.trouble().is_some() { 14 } else { 3 });
        let side = if mine { gtk::Align::End } else { gtk::Align::Start };
        let said = if message.content == Content::Text {
            written(&message.text)
        } else {
            text(&words::summary(message), "")
        };
        said.set_selectable(true);
        said.set_can_focus(self.widget.is_focusable() && said.uses_markup());
        let paper = column(0);
        paper.append(&said);
        paper.add_css_class("balloon");
        paper.add_css_class(look(&balloon));
        let paper = adw::Clamp::builder()
            .maximum_size(WIDEST)
            .tightening_threshold(WIDEST)
            .child(&paper)
            .halign(side)
            .build();
        if mine {
            paper.set_margin_start(BESIDE);
        } else {
            paper.set_margin_end(BESIDE);
        }
        all.append(&paper);
        self.said.replace(Some(said));

        let under = gtk::Box::builder().spacing(6).halign(side).margin_top(2).build();
        let told = balloon.under().map(|told| text(&told, "small"));
        let read = balloon.read.then(|| text(words::READ, "read"));
        for one in told.iter().chain(&read) {
            under.append(one);
        }
        under.set_visible(told.is_some() || read.is_some());
        all.append(&under);

        if let Some(trouble) = balloon.trouble() {
            let place = problem();
            say(&place, trouble);
            place.set_halign(side);
            all.append(&place);
            let (row, message) = (std::rc::Rc::downgrade(self), message.id.clone());
            let discard = button(words::DISCARD, "link", move || {
                if let Some(row) = row.upgrade() {
                    (row.discard)(&message);
                }
            });
            discard.set_halign(side);
            all.append(&discard);
        }
        whole.append(&all);
        whole.set_parent(&self.widget);
    }
}

fn look(balloon: &Balloon) -> &'static str {
    if balloon.is_notice() {
        "notice"
    } else if balloon.trouble().is_some() {
        "stuck"
    } else if balloon.shown.message.state == State::Pending {
        "waiting"
    } else if balloon.mine() {
        "mine"
    } else {
        "theirs"
    }
}

/// Le texte d'un message, où les liens s'ouvrent.
fn written(said: &str) -> gtk::Label {
    let label = text(said, "");
    let found = links::found(said);
    if !found.is_empty() {
        let safe = |part: &str| glib::markup_escape_text(part).to_string();
        let (mut marked, mut at) = (String::new(), 0);
        for link in found {
            let address = safe(&said[link.clone()]);
            marked += &safe(&said[at..link.start]);
            marked += &format!("<a href=\"{address}\">{address}</a>");
            at = link.end;
        }
        marked += &safe(&said[at..]);
        label.set_markup(&marked);
    }
    label
}
