//! Une photo ou une vidéo en grand.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use gtk::{gdk, glib};
use messagerie_app::FileKind;

use super::{
    file,
    parts::{Shared, View, button, column, say, text},
    picture::Playing,
};
use crate::{images, shelved::Shelved, words};

/// Au double clic.
const CLOSER: f64 = 2.5;
const CLOSEST: f64 = 5.;
/// Une petite image n'est pas étirée davantage.
const STRETCHED: f64 = 2.;
/// À chaque flèche du clavier.
const STEP: f64 = 60.;

struct Viewer {
    session: Shared,
    shelf: Rc<Shelved>,
    stage: gtk::ScrolledWindow,
    photo: gtk::Picture,
    saying: gtk::Label,
    again: gtk::Button,
    stopping: gtk::Button,
    told: gtk::Label,
    zoom: Cell<f64>,
    /// Le point à garder en place, de 0 à 1 dans l'image, et où il est à l'écran.
    held: Cell<Option<[(f64, f64); 2]>>,
    playing: RefCell<Option<Rc<Playing>>>,
}

pub fn viewer(session: &Shared, shelf: &Rc<Shelved>) -> View {
    let photo = gtk::Picture::builder()
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .visible(false)
        .build();
    let stage = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .focusable(true)
        .css_classes(["stage"])
        .child(&photo)
        .build();
    let named = words::summary(&shelf.message);
    stage.update_property(&[gtk::accessible::Property::Label(&named)]);
    let going = session.clone();
    let closing = button(words::CLOSE, "over", move || going.back());
    let (saving, of) = (session.clone(), shelf.clone());
    let save = button(words::SAVE, "over", move || file::save(&saving, &of));
    let head = gtk::CenterBox::builder().css_classes(["bar"]).build();
    head.set_start_widget(Some(&closing));
    head.set_end_widget(Some(&save));

    let viewer = Rc::new_cyclic(|this: &std::rc::Weak<Viewer>| {
        let acts = |act: fn(&Rc<Viewer>)| {
            let this = this.clone();
            move || {
                if let Some(this) = this.upgrade() {
                    act(&this);
                }
            }
        };
        Viewer {
            session: session.clone(),
            shelf: shelf.clone(),
            stage,
            photo,
            saying: text("", ""),
            again: button(words::RETRY, "over", acts(Viewer::load)),
            stopping: button(words::CANCEL, "over", acts(Viewer::stop)),
            told: text("", "small"),
            zoom: Cell::new(1.),
            held: Cell::default(),
            playing: RefCell::default(),
        }
    });
    let middle = column(10);
    middle.set_halign(gtk::Align::Center);
    middle.set_valign(gtk::Align::Center);
    viewer.saying.set_justify(gtk::Justification::Center);
    viewer.saying.set_xalign(0.5);
    middle.append(&viewer.saying);
    for one in [&viewer.again, &viewer.stopping] {
        one.set_halign(gtk::Align::Center);
        middle.append(one);
    }
    let over = gtk::Overlay::builder().child(&viewer.stage).build();
    over.add_overlay(&middle);
    let foot = adw::Clamp::builder().maximum_size(776).css_classes(["bar"]).build();
    viewer.told.set_halign(gtk::Align::Center);
    foot.set_child(Some(&viewer.told));
    let all = column(0);
    all.add_css_class("viewer");
    all.append(&head);
    all.append(&over);
    all.append(&foot);

    viewer.listen();
    viewer.paint();
    viewer.load();
    let closing = closing.downgrade();
    let enter = move || {
        if let Some(closing) = closing.upgrade() {
            closing.grab_focus();
        }
    };
    View { widget: all.upcast(), enter: Rc::new(enter) }.keeping(viewer)
}

impl Viewer {
    fn listen(self: &Rc<Self>) {
        let shelf = &self.shelf;
        shelf.arriving.watch(self, |viewer, _| viewer.paint());
        shelf.done.watch(self, |viewer, _| viewer.paint());
        shelf.failure.watch(self, |viewer, _| viewer.paint());
        shelf.broken.watch(self, |viewer, _| viewer.paint());
        shelf.told.watch(self, |viewer, _| viewer.paint());
        for place in [self.stage.hadjustment(), self.stage.vadjustment()] {
            let viewer = Rc::downgrade(self);
            place.connect_page_size_notify(move |_| {
                // La taille ne se change pas pendant que GTK donne les places.
                let viewer = viewer.clone();
                glib::idle_add_local_once(move || {
                    if let Some(viewer) = viewer.upgrade() {
                        viewer.fit();
                    }
                });
            });
            let viewer = Rc::downgrade(self);
            place.connect_changed(move |_| {
                if let Some(viewer) = viewer.upgrade() {
                    viewer.settle();
                }
            });
        }

        let click = gtk::GestureClick::new();
        let viewer = Rc::downgrade(self);
        click.connect_pressed(move |_, times, x, y| {
            if let Some(viewer) = viewer.upgrade().filter(|_| times == 2) {
                viewer.magnify(if viewer.zoom.get() > 1.05 { 1. } else { CLOSER }, (x, y));
            }
        });
        self.stage.add_controller(click);

        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
        let viewer = Rc::downgrade(self);
        wheel.connect_scroll(move |wheel, _, by| {
            let held = wheel.current_event_state().contains(gdk::ModifierType::CONTROL_MASK);
            let Some(viewer) = viewer.upgrade().filter(|_| held) else {
                return glib::Propagation::Proceed;
            };
            viewer.magnify(viewer.zoom.get() * 1.2_f64.powf(-by), viewer.middle());
            glib::Propagation::Stop
        });
        self.stage.add_controller(wheel);

        let pinch = gtk::GestureZoom::new();
        let from = Rc::new(Cell::new(1.));
        let (viewer, start) = (Rc::downgrade(self), from.clone());
        pinch.connect_begin(move |_, _| {
            if let Some(viewer) = viewer.upgrade() {
                start.set(viewer.zoom.get());
            }
        });
        let viewer = Rc::downgrade(self);
        pinch.connect_scale_changed(move |pinch, scale| {
            if let Some(viewer) = viewer.upgrade() {
                let at = pinch.bounding_box_center().unwrap_or_else(|| viewer.middle());
                viewer.magnify(from.get() * scale, at);
            }
        });
        self.stage.add_controller(pinch);

        // La souris tire l'image agrandie. Au doigt, GTK le fait déjà.
        let drag = gtk::GestureDrag::new();
        let from = Rc::new(Cell::new((0., 0.)));
        let (viewer, start) = (Rc::downgrade(self), from.clone());
        drag.connect_drag_begin(move |drag, _, _| {
            let is_mouse = drag.device().is_some_and(|one| one.source() == gdk::InputSource::Mouse);
            match viewer.upgrade().filter(|viewer| is_mouse && viewer.zoom.get() > 1.) {
                Some(viewer) => {
                    let (x, y) = (viewer.stage.hadjustment(), viewer.stage.vadjustment());
                    start.set((x.value(), y.value()));
                }
                None => {
                    drag.set_state(gtk::EventSequenceState::Denied);
                }
            }
        });
        let viewer = Rc::downgrade(self);
        drag.connect_drag_update(move |_, x, y| {
            if let Some(viewer) = viewer.upgrade() {
                let (left, top) = from.get();
                viewer.stage.hadjustment().set_value(left - x);
                viewer.stage.vadjustment().set_value(top - y);
            }
        });
        self.stage.add_controller(drag);

        let keys = gtk::EventControllerKey::new();
        let viewer = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, _| {
            viewer.upgrade().map_or(glib::Propagation::Proceed, |viewer| viewer.press(key))
        });
        self.stage.add_controller(keys);
    }

    fn press(&self, key: gdk::Key) -> glib::Propagation {
        let slide = |place: gtk::Adjustment, by: f64| place.set_value(place.value() + by);
        match key {
            gdk::Key::plus | gdk::Key::KP_Add | gdk::Key::equal => {
                self.magnify(self.zoom.get() * 1.5, self.middle());
            }
            gdk::Key::minus | gdk::Key::KP_Subtract => {
                self.magnify(self.zoom.get() / 1.5, self.middle());
            }
            gdk::Key::Left => slide(self.stage.hadjustment(), -STEP),
            gdk::Key::Right => slide(self.stage.hadjustment(), STEP),
            gdk::Key::Up => slide(self.stage.vadjustment(), -STEP),
            gdk::Key::Down => slide(self.stage.vadjustment(), STEP),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    }

    fn middle(&self) -> (f64, f64) {
        (f64::from(self.stage.width()) / 2., f64::from(self.stage.height()) / 2.)
    }

    /// `at` : ce point de l'écran ne bouge pas.
    fn magnify(&self, zoom: f64, at: (f64, f64)) {
        let zoom = zoom.clamp(1., CLOSEST);
        let Some(all) = self.photo.compute_bounds(&self.stage) else { return };
        if zoom == self.zoom.get() || all.width() <= 0. || all.height() <= 0. {
            return;
        }
        let inside = |at: f64, start: f32, length: f32| {
            ((at - f64::from(start)) / f64::from(length)).clamp(0., 1.)
        };
        let point = (inside(at.0, all.x(), all.width()), inside(at.1, all.y(), all.height()));
        self.held.set(Some([point, at]));
        self.zoom.set(zoom);
        self.fit();
    }

    /// Sans zoom, l'image tient entière dans la place qu'il y a.
    fn fit(&self) {
        let FileKind::Image { width, height, .. } = self.shelf.file.kind else { return };
        let (width, height) = (f64::from(width.max(1)), f64::from(height.max(1)));
        let room = (f64::from(self.stage.width()), f64::from(self.stage.height()));
        if room.0 <= 0. || room.1 <= 0. {
            return;
        }
        let scale = (room.0 / width).min(room.1 / height).min(STRETCHED) * self.zoom.get();
        // Arrondi au-dessous : un point de trop ferait défiler.
        self.photo.set_size_request((width * scale) as i32, (height * scale) as i32);
    }

    /// L'image vient de changer de taille : le point visé reste sous la souris.
    fn settle(&self) {
        let Some([(x, y), (left, top)]) = self.held.get() else { return };
        let (wide, high) = (self.stage.hadjustment(), self.stage.vadjustment());
        wide.set_value(x * wide.upper() - left);
        high.set_value(y * high.upper() - top);
        let viewed = (self.photo.width_request(), self.photo.height_request());
        // Les deux côtés n'arrivent pas en même temps.
        if wide.upper() as i32 >= viewed.0 && high.upper() as i32 >= viewed.1 {
            self.held.set(None);
        }
    }

    fn load(self: &Rc<Self>) {
        let viewer = Rc::downgrade(self);
        let shelf = self.shelf.clone();
        glib::spawn_future_local(async move {
            if !shelf.load().await {
                return;
            }
            let seen = file::drawn(&shelf, images::LARGEST_SIDE).await;
            let Some(viewer) = viewer.upgrade() else { return };
            match seen {
                Some(seen) => {
                    viewer.photo.set_paintable(Some(&seen.first));
                    viewer.photo.set_visible(true);
                    viewer.playing.replace(Playing::new(&viewer.photo, &seen));
                    viewer.fit();
                }
                None => shelf.broken.set(shelf.is_here()),
            }
            viewer.paint();
        });
    }

    fn stop(self: &Rc<Self>) {
        let shelf = self.shelf.clone();
        glib::spawn_future_local(async move { shelf.stop().await });
        self.session.back();
    }

    fn paint(&self) {
        let shelf = &self.shelf;
        let is_film = matches!(shelf.file.kind, FileKind::Video { .. });
        let broken = if is_film { words::BROKEN_VIDEO } else { words::BROKEN_IMAGE };
        let failure = shelf.failure.get();
        let says = if shelf.broken.get() {
            broken.to_owned()
        } else if let Some(failure) = &failure {
            words::not_received(failure).to_owned()
        } else if shelf.arriving.get() {
            words::percent(shelf.done.get())
        } else {
            String::new()
        };
        self.saying.set_visible(!says.is_empty());
        self.saying.set_label(&says);
        self.again.set_visible(!shelf.broken.get() && failure.is_some());
        self.stopping.set_visible(shelf.arriving.get());
        let told = shelf.told.get().filter(|told| *told != says);
        say(&self.told, &told.unwrap_or_default());
    }
}
