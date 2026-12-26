//! Le rabat de l'enveloppe, en haut de chaque écran, jusque sous les boutons de la fenêtre.
//! Les carreaux tournent pendant l'attente, puis se rangent dans le dessin de l'ID.

use std::time::Duration;

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;
use rand::Rng;

use crate::lining;

/// La hauteur des boutons de la fenêtre.
const BAR: i32 = 36;
const STEP: Duration = Duration::from_millis(40);
const GROWING: u32 = 350;

mod imp {
    use std::cell::{Cell, RefCell};

    use gtk::{gdk, glib, graphene, gsk};

    use super::BAR;
    use crate::{lining, ui::theme};
    use adw::subclass::prelude::*;
    use gtk::prelude::*;

    /// Sous cette hauteur, la bande de colle est plus fine.
    const SMALL: f32 = 80.;
    const FOLD: f32 = 0.42;

    #[derive(Default)]
    pub struct Envelope {
        pub shown: RefCell<Vec<bool>>,
        pub target: RefCell<Vec<bool>>,
        pub mixing: Cell<bool>,
        pub turning: Cell<bool>,
        pub wanted: Cell<i32>,
        pub growing: RefCell<Option<adw::TimedAnimation>>,
        /// Le dessin, et la taille pour laquelle il est fait.
        pub drawn: RefCell<Option<((i32, i32), gsk::Path)>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Envelope {
        const NAME: &'static str = "MessagerieEnvelope";
        type Type = super::Envelope;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Envelope {}

    impl WidgetImpl for Envelope {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let (width, height) = (widget.width() as f32, widget.height() as f32);
            if width < 1. || height <= BAR as f32 {
                return;
            }
            let colors = theme::colors();
            let all = graphene::Rect::new(0., 0., width, height);
            snapshot.push_clip(&all);
            snapshot.append_color(&rgba(colors.lining), &all);
            let lines = self.lines(widget.width(), widget.height());
            snapshot.append_stroke(&lines, &gsk::Stroke::new(1.7), &rgba(colors.lines));

            // Ce qui dépasse du rabat est recouvert : la bande de colle, puis le papier.
            let bar = BAR as f32;
            let fold = bar + (height - bar) * FOLD;
            let glue = if height - bar < SMALL { 5.6 } else { 9.6 };
            for (up, color) in [(glue, colors.gum), (0., colors.paper)] {
                let path = gsk::PathBuilder::new();
                path.move_to(0., fold - up);
                path.line_to(width / 2., height - up);
                path.line_to(width, fold - up);
                path.line_to(width, height);
                path.line_to(0., height);
                path.close();
                snapshot.append_fill(&path.to_path(), gsk::FillRule::Winding, &rgba(color));
            }
            snapshot.pop();
        }
    }

    impl Envelope {
        fn lines(&self, width: i32, height: i32) -> gsk::Path {
            if let Some((size, path)) = &*self.drawn.borrow()
                && *size == (width, height)
            {
                return path.clone();
            }
            let text = lining::draw(&self.shown.borrow(), f64::from(width), f64::from(height));
            let path =
                gsk::Path::parse(&text).unwrap_or_else(|_| gsk::PathBuilder::new().to_path());
            self.drawn.replace(Some(((width, height), path.clone())));
            path
        }
    }

    fn rgba(color: &str) -> gdk::RGBA {
        gdk::RGBA::parse(color).unwrap_or(gdk::RGBA::BLACK)
    }
}

glib::wrapper! {
    pub struct Envelope(ObjectSubclass<imp::Envelope>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Envelope {
    pub fn new() -> Self {
        let envelope: Self = glib::Object::builder()
            .property("accessible-role", gtk::AccessibleRole::Presentation)
            .build();
        let example = lining::tiles(lining::EXAMPLE_ID);
        envelope.imp().shown.replace(example.clone());
        envelope.imp().target.replace(example);
        let style = adw::StyleManager::default();
        style.connect_dark_notify(glib::clone!(
            #[weak]
            envelope,
            move |_| envelope.queue_draw()
        ));
        envelope
    }

    /// `id` : la personne dont on montre l'enveloppe. `wanted` : la hauteur du rabat, sous les
    /// boutons de la fenêtre. `mixed` : une attente, les carreaux tournent.
    pub fn show(&self, id: &str, wanted: i32, mixed: bool) {
        let imp = self.imp();
        imp.target.replace(lining::tiles(id));
        imp.mixing.set(mixed);
        if adw::is_animations_enabled(self) {
            self.start();
        } else {
            imp.shown.replace(imp.target.borrow().clone());
            self.redraw();
        }
        self.grow(wanted);
    }

    fn grow(&self, wanted: i32) {
        let imp = self.imp();
        let before = imp.wanted.replace(wanted);
        if before == wanted {
            return;
        }
        if before == 0 {
            self.set_height_request(BAR + wanted);
            return;
        }
        let target = adw::PropertyAnimationTarget::new(self, "height-request");
        let (from, to) = (f64::from(self.height_request()), f64::from(BAR + wanted));
        let growing = adw::TimedAnimation::new(self, from, to, GROWING, target);
        growing.set_easing(adw::Easing::EaseInOutCubic);
        if let Some(last) = imp.growing.replace(Some(growing.clone())) {
            last.pause();
        }
        growing.play();
    }

    fn start(&self) {
        if self.imp().turning.replace(true) {
            return;
        }
        let envelope = self.downgrade();
        glib::timeout_add_local(STEP, move || match envelope.upgrade() {
            Some(envelope) if envelope.turn() => glib::ControlFlow::Continue,
            _ => glib::ControlFlow::Break,
        });
    }

    /// Tourne un carreau. `false` : ils sont tous à leur place.
    fn turn(&self) -> bool {
        let imp = self.imp();
        let movable: Vec<_> = {
            let (shown, target) = (imp.shown.borrow(), imp.target.borrow());
            (0..shown.len()).filter(|&one| imp.mixing.get() || shown[one] != target[one]).collect()
        };
        if movable.is_empty() {
            imp.turning.set(false);
            return false;
        }
        let chosen = movable[rand::thread_rng().gen_range(0..movable.len())];
        {
            let mut shown = imp.shown.borrow_mut();
            shown[chosen] = !shown[chosen];
        }
        self.redraw();
        true
    }

    fn redraw(&self) {
        self.imp().drawn.take();
        self.queue_draw();
    }
}
