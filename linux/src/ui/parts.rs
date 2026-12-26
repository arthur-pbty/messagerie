//! Ce dont les écrans sont faits.

use std::{rc::Rc, time::Duration};

use adw::prelude::*;
use gtk::glib;

use crate::{live::Live, session::Session, words};

/// Un écran.
pub struct View {
    pub widget: gtk::Widget,
    /// Le clavier va à sa place.
    pub enter: Rc<dyn Fn()>,
}

impl View {
    /// `what` vivra aussi longtemps que l'écran.
    pub fn keeping(self, what: impl std::any::Any) -> Self {
        let (what, enter) = (Rc::new(what), self.enter);
        let enter = move || {
            let _kept = &what;
            enter();
        };
        Self { widget: self.widget, enter: Rc::new(enter) }
    }
}

pub fn text(said: &str, look: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(said)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .natural_wrap_mode(gtk::NaturalWrapMode::None)
        .xalign(0.)
        .build();
    if !look.is_empty() {
        label.add_css_class(look);
    }
    // Un très long mot est coupé sans tiret : il pourrait passer pour une lettre.
    let whole = gtk::pango::AttrList::new();
    whole.insert(gtk::pango::AttrInt::new_insert_hyphens(false));
    label.set_attributes(Some(&whole));
    label
}

/// À la souris seulement : la touche Tab ne s'y arrête pas.
pub fn selectable(label: &gtk::Label) {
    label.set_selectable(true);
    label.set_can_focus(false);
}

pub fn title(said: &str) -> gtk::Label {
    let label = text(said, "title");
    label.set_margin_top(12);
    label.set_margin_bottom(16);
    label.set_accessible_role(gtk::AccessibleRole::Heading);
    label.update_property(&[gtk::accessible::Property::Level(1)]);
    label
}

pub fn button(said: &str, look: &str, clicked: impl Fn() + 'static) -> gtk::Button {
    let button = gtk::Button::builder().label(said).css_classes([look]).build();
    if matches!(look, "small" | "small-primary" | "small-danger" | "link") {
        button.set_halign(gtk::Align::Start);
    }
    // Un long texte, ou de grandes lettres, sur plusieurs lignes.
    if let Some(label) = button.child().and_downcast::<gtk::Label>() {
        label.set_wrap(true);
        label.set_natural_wrap_mode(gtk::NaturalWrapMode::None);
        label.set_justify(gtk::Justification::Center);
    }
    button.connect_clicked(move |_| clicked());
    button
}

pub fn column(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

/// Un écran fait d'une page : son titre, et ce qu'il y a dessous.
pub struct Sheet {
    pub title: gtk::Label,
    pub inside: gtk::Box,
    back: Option<gtk::Button>,
    all: gtk::ScrolledWindow,
}

impl Sheet {
    pub fn new(name: &str) -> Self {
        let page = column(0);
        page.add_css_class("sheet");
        let inside = column(0);
        let title = title(name);
        page.append(&title);
        page.append(&inside);
        let middle = adw::Clamp::builder().maximum_size(472).tightening_threshold(472).child(&page);
        let all = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&middle.build())
            .build();
        Self { title, inside, back: None, all }
    }

    /// Avec une flèche pour revenir.
    pub fn back(name: &str, session: &Shared) -> Self {
        let mut sheet = Self::new(name);
        let back = arrow(session);
        if let Some(page) = sheet.inside.parent().and_downcast::<gtk::Box>() {
            page.prepend(&back);
        }
        sheet.back = Some(back);
        sheet
    }

    /// Une page à lire, pas à remplir : le clavier part de la flèche, et la page du haut.
    pub fn reads(self) -> View {
        let back = self.back.map(|back| back.downgrade());
        let enter = move || {
            if let Some(back) = back.as_ref().and_then(glib::WeakRef::upgrade) {
                back.grab_focus();
            }
        };
        View { widget: self.all.upcast(), enter: Rc::new(enter) }
    }

    /// Le clavier va au premier champ ou bouton.
    pub fn view(self) -> View {
        let inside = self.inside.downgrade();
        let enter = move || {
            if let Some(inside) = inside.upgrade() {
                // Déjà dedans, il passerait au suivant.
                if let Some(root) = inside.root() {
                    root.set_focus(gtk::Widget::NONE);
                }
                inside.child_focus(gtk::DirectionType::TabForward);
            }
        };
        View { widget: self.all.upcast(), enter: Rc::new(enter) }
    }
}

/// Ce qui n'a pas marché. Lu à voix haute quand il apparaît.
pub fn problem() -> gtk::Label {
    let label = text("", "problem");
    label.set_visible(false);
    label
}

/// Écrit cette phrase, et la dit si elle a changé. Vide, sa place disparaît.
pub fn say(place: &gtk::Label, said: &str) {
    let changed = place.label() != said;
    place.set_label(said);
    place.set_visible(!said.is_empty());
    if changed && !said.is_empty() {
        place.announce(said, gtk::AccessibleAnnouncementPriority::High);
    }
}

/// Pour ce qui ne vaut la peine d'être lu que si cela dure.
pub fn late(widget: &impl IsA<gtk::Widget>) {
    widget.set_opacity(0.);
    let widget = widget.downgrade();
    glib::timeout_add_local_once(Duration::from_secs(1), move || {
        if let Some(widget) = widget.upgrade() {
            widget.set_opacity(1.);
        }
    });
}

/// Montre ou cache ce qui ne vaut d'être lu que si cela dure.
pub fn appear(widget: &impl IsA<gtk::Widget>, on: bool) {
    if widget.is_visible() != on {
        widget.set_visible(on);
        if on {
            late(widget);
        }
    }
}

/// Les heures affichées vieillissent.
pub fn minutely<T: 'static>(owner: &Rc<T>, act: impl Fn(&Rc<T>) + 'static) {
    let owner = Rc::downgrade(owner);
    glib::timeout_add_seconds_local(60, move || match owner.upgrade() {
        Some(owner) => {
            act(&owner);
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    });
}

/// La flèche pour revenir.
pub fn arrow(session: &Shared) -> gtk::Button {
    let session = session.clone();
    let back = gtk::Button::builder()
        .icon_name("go-previous-symbolic")
        .css_classes(["bare", "arrow"])
        .halign(gtk::Align::Start)
        .valign(gtk::Align::Start)
        .build();
    back.update_property(&[gtk::accessible::Property::Label(words::BACK)]);
    back.connect_clicked(move |_| session.back());
    back
}

/// Un bandeau en haut de l'écran, avec un lien ou non.
pub struct Banner {
    pub widget: gtk::Box,
    said: gtk::Label,
    link: Option<gtk::Button>,
    bar: gtk::ProgressBar,
}

impl Banner {
    pub fn new(link: Option<gtk::Button>) -> Self {
        let widget = column(0);
        widget.add_css_class("banner");
        widget.set_visible(false);
        let said = text("", "strong");
        widget.append(&said);
        let bar = gtk::ProgressBar::builder().margin_top(10).visible(false).build();
        widget.append(&bar);
        if let Some(link) = &link {
            widget.append(link);
        }
        Self { widget, said, link, bar }
    }

    pub fn show(&self, told: Option<&str>) {
        self.widget.set_visible(told.is_some());
        say(&self.said, told.unwrap_or_default());
    }

    /// Ce que dit son lien. `None` : il n'y a rien à faire.
    pub fn link(&self, name: Option<&str>) {
        if let Some(link) = &self.link {
            link.set_visible(name.is_some());
            link.set_label(name.unwrap_or_default());
        }
    }

    /// Où en est ce qui se télécharge.
    pub fn progress(&self, done: Option<f32>) {
        self.bar.set_visible(done.is_some());
        self.bar.set_fraction(done.unwrap_or_default().into());
    }
}

/// Le bandeau des nouvelles de la session.
pub fn notice(from: &Live<Option<String>>) -> Banner {
    let banner = Banner::new(None);
    let said = banner.said.downgrade();
    from.show(&banner.widget, move |widget, told| {
        widget.set_visible(told.is_some());
        if let Some(said) = said.upgrade() {
            say(&said, &told.unwrap_or_default());
        }
    });
    banner
}

/// La liste des erreurs vient du moteur ; la phrase, de nous.
pub fn sentence(code: &str) -> String {
    words::error(code, words::Asked::Other).to_owned()
}

pub type Shared = Rc<Session>;

/// Avec de la place au-dessus et au-dessous.
pub fn spaced<W: IsA<gtk::Widget>>(widget: W, above: i32, below: i32) -> W {
    widget.set_margin_top(above);
    widget.set_margin_bottom(below);
    widget
}
