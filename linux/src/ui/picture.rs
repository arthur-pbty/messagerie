//! Une image dans sa place, qui bouge ou non.

use std::{
    cell::RefCell,
    rc::Rc,
    sync::mpsc::{Receiver, TryRecvError, sync_channel},
    thread,
    time::Duration,
};

use adw::prelude::*;
use gtk::{gdk, glib};
use image::RgbaImage;

use crate::{
    files,
    images::{Drawn, Moving},
};

/// Celles qu'on vient de voir : en remontant, elles sont là tout de suite.
const MOST_KEPT: usize = 24;
/// Hors de l'écran, elle attend.
const AWAY: Duration = Duration::from_millis(250);
/// La suite se prépare encore.
const SOON: Duration = Duration::from_millis(15);

thread_local! {
    static KEPT: RefCell<Vec<(String, Seen)>> = RefCell::default();
}

/// Une image prête pour l'écran.
#[derive(Clone)]
pub struct Seen {
    pub first: gdk::Texture,
    moving: Option<Moving>,
}

/// Une image prête, faite loin du fil de l'écran.
pub struct Fresh(RgbaImage, Option<Moving>);

impl Fresh {
    pub fn new(drawn: Drawn) -> Option<Self> {
        match drawn {
            Drawn::Still(image) => Some(Self(image, None)),
            Drawn::Moving(moving) => Some(Self(moving.frames().next()?.0, Some(moving))),
        }
    }

    pub fn seen(self) -> Seen {
        Seen { first: texture(self.0), moving: self.1 }
    }
}

pub fn texture(image: RgbaImage) -> gdk::Texture {
    let (width, height) = image.dimensions();
    let bytes = glib::Bytes::from_owned(image.into_raw());
    let format = gdk::MemoryFormat::R8g8b8a8Premultiplied;
    let line = width as usize * 4;
    gdk::MemoryTexture::new(width as i32, height as i32, format, &bytes, line).upcast()
}

pub fn kept(file: &str) -> Option<Seen> {
    KEPT.with_borrow(|all| all.iter().find(|(one, _)| one == file).map(|(_, seen)| seen.clone()))
}

pub fn keep(file: &str, seen: &Seen) {
    KEPT.with_borrow_mut(|all| {
        all.retain(|(one, _)| one != file);
        all.push((file.to_owned(), seen.clone()));
        if all.len() > MOST_KEPT {
            all.remove(0);
        }
    });
}

/// Le compte n'est plus là.
pub fn forget() {
    KEPT.take();
}

/// Une image animée, en route tant que ceci existe.
pub struct Playing {
    on: gtk::Picture,
    from: Receiver<(RgbaImage, Duration)>,
}

impl Playing {
    /// `None` : elle ne bouge pas, ou la personne a coupé les animations.
    pub fn new(on: &gtk::Picture, seen: &Seen) -> Option<Rc<Self>> {
        let moving = seen.moving.clone()?;
        if !on.settings().is_gtk_enable_animations() {
            return None;
        }
        // Une seule image d'avance : le fil attend qu'elle serve, et s'arrête avec l'écran.
        let (to, from) = sync_channel(1);
        thread::spawn(move || {
            for frame in moving.frames() {
                if to.send(frame).is_err() {
                    break;
                }
            }
        });
        let playing = Rc::new(Self { on: on.clone(), from });
        playing.next();
        Some(playing)
    }

    fn next(self: &Rc<Self>) {
        let wait = if is_seen(&self.on) {
            match self.from.try_recv() {
                Ok((image, lasts)) => {
                    self.on.set_paintable(Some(&texture(image)));
                    lasts
                }
                Err(TryRecvError::Empty) => SOON,
                Err(TryRecvError::Disconnected) => return,
            }
        } else {
            AWAY
        };
        let playing = Rc::downgrade(self);
        glib::timeout_add_local_once(wait, move || {
            if let Some(playing) = playing.upgrade() {
                playing.next();
            }
        });
    }
}

/// À l'écran, et pas plus haut ou plus bas dans la discussion.
fn is_seen(widget: &gtk::Picture) -> bool {
    let window = widget.root().and_downcast::<gtk::Window>();
    if !widget.is_mapped() || window.is_none_or(|window| window.is_suspended()) {
        return false;
    }
    let Some(port) = widget.ancestor(gtk::ScrolledWindow::static_type()) else { return true };
    widget
        .compute_bounds(&port)
        .is_some_and(|all| all.y() < port.height() as f32 && all.y() + all.height() > 0.)
}

mod imp {
    use std::cell::Cell;

    use adw::subclass::prelude::*;
    use gtk::{glib, prelude::*};

    use crate::files;

    #[derive(Default)]
    pub struct Frame {
        pub size: Cell<(u32, u32)>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Frame {
        const NAME: &'static str = "MessagerieFrame";
        type Type = super::Frame;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Frame {
        fn dispose(&self) {
            while let Some(inside) = self.obj().first_child() {
                inside.unparent();
            }
        }
    }

    impl WidgetImpl for Frame {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, room: i32) -> (i32, i32, i32, i32) {
            let (wide, high) = self.size.get();
            let place = |room: f64| files::place(wide, high, room);
            let (least, natural) = if orientation == gtk::Orientation::Horizontal {
                (place(0.).0, place(f64::MAX).0)
            } else if room < 0 {
                (place(0.).1, place(f64::MAX).1)
            } else {
                (place(f64::from(room)).1, place(f64::from(room)).1)
            };
            (least.round() as i32, natural.round() as i32, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _: i32) {
            if let Some(inside) = self.obj().first_child() {
                // GTK veut savoir ce qu'il lui faut avant de donner sa place.
                let _ = inside.measure(gtk::Orientation::Horizontal, -1);
                let _ = inside.measure(gtk::Orientation::Vertical, width);
                inside.allocate(width, height, -1, None);
            }
        }
    }
}

glib::wrapper! {
    /// La place d'une image, à sa taille finale avant même qu'elle arrive : rien ne bouge ensuite.
    pub struct Frame(ObjectSubclass<imp::Frame>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Frame {
    pub fn new(size: (u32, u32), inside: &impl IsA<gtk::Widget>) -> Self {
        let frame: Self = glib::Object::new();
        adw::subclass::prelude::ObjectSubclassIsExt::imp(&frame).size.set(size);
        inside.set_parent(&frame);
        frame.set_overflow(gtk::Overflow::Hidden);
        frame.set_halign(gtk::Align::Start);
        frame.add_css_class("frame");
        frame
    }

    /// La largeur qu'elle prend, s'il y a la place.
    pub fn widest((wide, high): (u32, u32)) -> i32 {
        files::place(wide, high, f64::MAX).0.round() as i32
    }
}
