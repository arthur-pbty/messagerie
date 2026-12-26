//! Les fichiers choisis, avant l'envoi.

use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use gtk::{gdk, glib};

use super::parts::{column, problem, say, text};
use crate::{names, words, writing::Chosen};

const SIDE: i32 = 56;

type Acting = Box<dyn Fn(&Rc<Chosen>)>;

pub struct Selection {
    pub widget: gtk::Box,
    warning: gtk::Label,
    list: adw::WrapBox,
    room: gtk::ScrolledWindow,
    tiles: RefCell<Vec<Rc<Tile>>>,
    removed: Acting,
    /// Celui-ci ne pourra pas partir.
    refused: Acting,
}

struct Tile {
    chosen: Rc<Chosen>,
    widget: gtk::Box,
    seen: adw::Bin,
}

impl Selection {
    pub fn new(
        removed: impl Fn(&Rc<Chosen>) + 'static,
        refused: impl Fn(&Rc<Chosen>) + 'static,
    ) -> Rc<Self> {
        let list = adw::WrapBox::builder().child_spacing(14).line_spacing(8).build();
        // En grandes lettres ou dans une petite fenêtre, dix fichiers ne doivent pas tout prendre.
        let room = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(136)
            .child(&list)
            .margin_bottom(8)
            .visible(false)
            .build();
        let (widget, warning) = (column(0), problem());
        widget.set_accessible_role(gtk::AccessibleRole::Group);
        widget.update_property(&[gtk::accessible::Property::Label(words::CHOSEN_FILES)]);
        warning.set_margin_bottom(8);
        widget.append(&warning);
        widget.append(&room);
        Rc::new(Self {
            widget,
            warning,
            list,
            room,
            tiles: RefCell::default(),
            removed: Box::new(removed),
            refused: Box::new(refused),
        })
    }

    pub fn show(self: &Rc<Self>, chosen: &[Rc<Chosen>]) {
        let before = self.tiles.take();
        for gone in before.iter().filter(|one| !chosen.contains(&one.chosen)) {
            self.list.remove(&gone.widget);
        }
        let mut last: Option<gtk::Box> = None;
        let mut now = Vec::with_capacity(chosen.len());
        for one in chosen {
            let kept = before.iter().find(|tile| tile.chosen == *one).cloned();
            let is_new = kept.is_none();
            let tile = kept.unwrap_or_else(|| self.tile(one));
            if is_new {
                self.list.insert_child_after(&tile.widget, last.as_ref());
            }
            last = Some(tile.widget.clone());
            now.push(tile);
        }
        self.tiles.replace(now);
        self.room.set_visible(!chosen.is_empty());
        self.check();
    }

    /// Ils partent : trop tard pour en retirer.
    pub fn leave(&self, leaving: bool) {
        self.list.set_can_target(!leaving);
    }

    fn check(self: &Rc<Self>) {
        let tiles = self.tiles.borrow();
        let warned = tiles.iter().map(|tile| &tile.chosen);
        let warned = warned.filter(|one| one.ready.get().is_some_and(|ready| ready.unreadable));
        let warned: Vec<_> =
            warned.map(|one| words::unreadable_photo(&names::shown(&one.name))).collect();
        say(&self.warning, &warned.join("\n"));
        for tile in tiles.iter().filter(|tile| tile.chosen.failure.get().is_some()) {
            // Une fois l'écran à jour : le retirer change cette liste.
            let (list, chosen) = (Rc::downgrade(self), tile.chosen.clone());
            glib::idle_add_local_once(move || {
                if let Some(list) = list.upgrade() {
                    (list.refused)(&chosen);
                }
            });
        }
    }

    fn tile(self: &Rc<Self>, chosen: &Rc<Chosen>) -> Rc<Tile> {
        let told = words::remove_file(&names::shown(&chosen.name));
        let remove = gtk::Button::builder()
            .css_classes(["bare", "sign"])
            .valign(gtk::Align::Center)
            .tooltip_text(&told)
            .build();
        remove.set_icon_name("window-close-symbolic");
        remove.update_property(&[gtk::accessible::Property::Label(&told)]);
        let (list, one) = (Rc::downgrade(self), chosen.clone());
        remove.connect_clicked(move |_| {
            if let Some(list) = list.upgrade() {
                (list.removed)(&one);
            }
        });
        let widget = gtk::Box::builder().spacing(2).height_request(SIDE).build();
        let seen = adw::Bin::builder().valign(gtk::Align::Center).build();
        widget.append(&seen);
        widget.append(&remove);
        let tile = Rc::new(Tile { chosen: chosen.clone(), widget, seen });
        tile.show();
        let list = Rc::downgrade(self);
        let changed = move |tile: &Rc<Tile>| {
            tile.show();
            if let Some(list) = list.upgrade() {
                list.check();
            }
        };
        let failed = changed.clone();
        chosen.ready.watch(&tile, move |tile, _| changed(tile));
        chosen.failure.watch(&tile, move |tile, _| failed(tile));
        tile
    }
}

impl Tile {
    /// Seulement ce qu'on voit : le bouton garde le clavier.
    fn show(&self) {
        let ready = self.chosen.ready.get();
        let name = names::shown(&self.chosen.name);
        let thumbnail = ready.as_ref().and_then(|ready| ready.thumbnail.clone());
        let thumbnail =
            thumbnail.and_then(|jpeg| gdk::Texture::from_bytes(&glib::Bytes::from(&*jpeg)).ok());
        if let Some(thumbnail) = thumbnail {
            let shown = gtk::Picture::for_paintable(&thumbnail);
            shown.set_content_fit(gtk::ContentFit::Cover);
            shown.set_alternative_text(Some(&name));
            shown.update_property(&[gtk::accessible::Property::Label(&name)]);
            // Une image demande sa taille : celle-ci prend celle de la vignette.
            let square = gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::External)
                .vscrollbar_policy(gtk::PolicyType::External)
                .css_classes(["thumbnail"])
                .overflow(gtk::Overflow::Hidden)
                .can_focus(false)
                .can_target(false)
                .width_request(SIDE)
                .height_request(SIDE)
                .child(&shown)
                .build();
            self.seen.set_child(Some(&square));
            return;
        }
        let named = text(&name, "strong");
        named.set_wrap(false);
        named.set_ellipsize(gtk::pango::EllipsizeMode::End);
        named.set_max_width_chars(22);
        let size = ready.map(|ready| words::size(ready.file.stored.size));
        let both = column(0);
        both.append(&named);
        both.append(&text(size.as_deref().unwrap_or(words::PREPARING), "small"));
        self.seen.set_child(Some(&both));
    }
}
