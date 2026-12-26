//! Un petit dessin de taille fixe.

use adw::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, prelude::*};

use super::theme;
use crate::lining;

mod imp {
    use std::cell::{Cell, OnceCell};

    use adw::subclass::prelude::*;
    use gtk::glib;

    type Draw = Box<dyn Fn(&gtk::Snapshot)>;

    #[derive(Default)]
    pub struct Drawing {
        pub size: Cell<(i32, i32)>,
        pub draw: OnceCell<Draw>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Drawing {
        const NAME: &'static str = "MessagerieDrawing";
        type Type = super::Drawing;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Drawing {}

    impl WidgetImpl for Drawing {
        fn measure(&self, across: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            let (width, height) = self.size.get();
            let side = if across == gtk::Orientation::Horizontal { width } else { height };
            (side, side, -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            if let Some(draw) = self.draw.get() {
                draw(snapshot);
            }
        }
    }
}

glib::wrapper! {
    pub struct Drawing(ObjectSubclass<imp::Drawing>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Drawing {
    fn new(
        size: (i32, i32),
        role: gtk::AccessibleRole,
        draw: impl Fn(&gtk::Snapshot) + 'static,
    ) -> Self {
        let drawing: Self = glib::Object::builder().property("accessible-role", role).build();
        drawing.set_halign(gtk::Align::Center);
        drawing.set_valign(gtk::Align::Center);
        drawing.imp().size.set(size);
        let _ = drawing.imp().draw.set(Box::new(draw));
        drawing
    }
}

/// Le rabat de l'enveloppe d'un ami, en petit.
pub fn portrait(id: &str) -> Drawing {
    const SCALE: f32 = 0.5333;
    // On ne voit qu'un coin du dessin.
    let lines = lining::draw(&lining::tiles(id), 192., 96.);
    let lines = gsk::Path::parse(&lines).ok();
    let flap = gsk::Path::parse("M0,0H64V23.5L32,42.7L0,23.5Z").ok();
    Drawing::new((64, 43), gtk::AccessibleRole::Presentation, move |snapshot| {
        let (Some(lines), Some(flap)) = (&lines, &flap) else { return };
        let colors = theme::colors();
        snapshot.push_fill(flap, gsk::FillRule::Winding);
        let all = graphene::Rect::new(0., 0., 64., 43.);
        snapshot.append_color(&theme::rgba(colors.lining), &all);
        snapshot.scale(SCALE, SCALE);
        // Le dessin commence une demi-largeur avant.
        snapshot.translate(&graphene::Point::new(96., 0.));
        snapshot.append_stroke(lines, &gsk::Stroke::new(2.6), &theme::rgba(colors.lines));
        snapshot.pop();
    })
}

/// Un code à viser avec un téléphone. Toujours sombre sur blanc : certains téléphones ne
/// lisent pas l'inverse.
pub fn qr(name: &str, squares: Vec<Vec<bool>>) -> Drawing {
    const SIDE: f32 = 4.;
    /// Le bord vide qu'attendent les lecteurs, en carrés.
    const QUIET: usize = 4;
    let side = (squares.len() + 2 * QUIET) as f32 * SIDE;
    let whole = side as i32;
    let drawing = Drawing::new((whole, whole), gtk::AccessibleRole::Img, move |snapshot| {
        snapshot.append_color(&gdk::RGBA::WHITE, &graphene::Rect::new(0., 0., side, side));
        for (y, line) in squares.iter().enumerate() {
            for (x, _) in line.iter().enumerate().filter(|(_, dark)| **dark) {
                let at = |one: usize| (one + QUIET) as f32 * SIDE;
                let square = graphene::Rect::new(at(x), at(y), SIDE, SIDE);
                snapshot.append_color(&gdk::RGBA::BLACK, &square);
            }
        }
    });
    drawing.update_property(&[gtk::accessible::Property::Label(name)]);
    drawing
}
