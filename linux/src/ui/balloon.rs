//! Un message, dans sa bulle.

use std::{cell::RefCell, rc::Rc, time::Duration};

use adw::prelude::*;
use gtk::{gdk, glib};
use messagerie_app::Content;

use super::{
    file::{Ask, FileView},
    menu,
    parts::{button, column, problem, say, text},
};
use crate::{
    links,
    rows::{Balloon, Deeds, Mark, Quote},
    words,
};

const WIDEST: i32 = 544;
/// Le vide de l'autre côté : il dit de qui est le message.
const BESIDE: i32 = 44;
const BORDERS: i32 = 4;
/// Entouré un instant.
const FOUND: Duration = Duration::from_millis(1_500);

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

/// Ce que la personne demande.
pub enum Act {
    /// Le menu, là où elle a cliqué.
    Menu(Option<gdk::Rectangle>),
    Discard,
    Retry,
    /// Le message cité, à montrer.
    Follow(String),
    /// L'emoji touché, sous le message.
    Mark(Mark),
    /// Son fichier, en grand ou dans les téléchargements.
    Open,
    Save,
}

type Acting = Box<dyn Fn(&Rc<Row>, Act)>;

pub struct Row {
    /// Ce qui prend le clavier, et que lit un lecteur d'écran.
    pub widget: Item,
    pub shown: RefCell<Balloon>,
    said: RefCell<Option<gtk::Label>>,
    whole: RefCell<Option<gtk::Box>>,
    paper: RefCell<Option<gtk::Box>>,
    /// La citation et les réactions, au clavier seulement depuis ce message.
    within: RefCell<Vec<gtk::Button>>,
    file: RefCell<Option<Rc<FileView>>>,
    act: Acting,
}

impl Row {
    pub fn new(balloon: Balloon, act: impl Fn(&Rc<Self>, Act) + 'static) -> Rc<Self> {
        let widget: Item = glib::Object::new();
        widget.add_css_class("message");
        let row = Rc::new(Self {
            widget,
            shown: RefCell::new(balloon),
            said: RefCell::default(),
            whole: RefCell::default(),
            paper: RefCell::default(),
            within: RefCell::default(),
            file: RefCell::default(),
            act: Box::new(act),
        });
        row.listen();
        row.fill();
        row
    }

    /// Clic droit, ou appui long avec un doigt.
    fn listen(self: &Rc<Self>) {
        let here = Rc::downgrade(self);
        let open = move |x: f64, y: f64| {
            let row = here.upgrade().filter(|row| row.can_act());
            let at = gdk::Rectangle::new(x as i32, y as i32, 1, 1);
            row.map(|row| (row.act)(&row, Act::Menu(Some(at)))).is_some()
        };
        let click = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY);
        // Avant le texte, qui a son propre menu.
        let click = click.propagation_phase(gtk::PropagationPhase::Capture).build();
        let opening = open.clone();
        click.connect_pressed(move |click, _, x, y| {
            if opening(x, y) {
                click.set_state(gtk::EventSequenceState::Claimed);
            }
        });
        let long = gtk::GestureLongPress::builder().touch_only(true);
        let long = long.propagation_phase(gtk::PropagationPhase::Capture).build();
        long.connect_pressed(move |long, x, y| {
            if open(x, y) {
                long.set_state(gtk::EventSequenceState::Claimed);
            }
        });
        self.widget.add_controller(click);
        self.widget.add_controller(long);
    }

    fn can_act(&self) -> bool {
        self.shown.borrow().deeds() != Deeds::default()
    }

    /// La bulle, dans la ligne.
    pub fn place(&self) -> gdk::Rectangle {
        let paper = self.paper.borrow();
        paper.as_ref().map_or(gdk::Rectangle::new(0, 0, 1, 1), |one| menu::place(one, &self.widget))
    }

    /// Entouré un instant : c'est lui qu'on cherchait.
    pub fn flash(&self) {
        let Some(paper) = self.paper.borrow().clone() else { return };
        paper.add_css_class("found");
        glib::timeout_add_local_once(FOUND, move || paper.remove_css_class("found"));
    }

    fn asks(self: &Rc<Self>, act: impl Fn() -> Act + 'static) -> impl Fn() + 'static {
        let row = Rc::downgrade(self);
        move || {
            if let Some(row) = row.upgrade() {
                (row.act)(&row, act());
            }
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
        self.within.borrow().iter().for_each(|one| one.set_can_focus(here));
    }

    /// Le texte choisi à la souris.
    pub fn chosen(&self) -> Option<String> {
        let said = self.said.borrow();
        let said = said.as_ref()?;
        let (from, to) = said.selection_bounds()?;
        let (from, to) = (usize::try_from(from).ok()?, usize::try_from(to).ok()?);
        Some(said.text().chars().skip(from).take(to - from).collect())
    }

    /// Près de ce qu'on voit, son image arrive. Loin, elle rend sa mémoire.
    pub fn approach(&self, near: bool) {
        if let Some(file) = &*self.file.borrow() {
            file.approach(near);
        }
    }

    pub fn has_file(&self) -> bool {
        self.file.borrow().is_some()
    }

    /// Ce que fait la touche Entrée sur ce message.
    pub fn enter(&self) {
        let file = self.file.borrow().clone();
        if let Some(file) = file {
            file.enter();
        }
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
    pub fn show(self: &Rc<Self>, balloon: Balloon) {
        if *self.shown.borrow() != balloon {
            self.shown.replace(balloon);
            self.fill();
        }
    }

    fn fill(self: &Rc<Self>) {
        let had_keyboard = self.widget.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN);
        // Un menu peut être ouvert à côté : il reste.
        if let Some(old) = self.whole.take() {
            old.unparent();
        }
        self.within.take();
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
            text(&balloon.text(), "")
        };
        said.set_selectable(true);
        said.set_can_focus(self.widget.is_focusable() && said.uses_markup());
        let paper = column(0);
        if let Some(quote) = &balloon.quote {
            paper.append(&self.cited(quote));
        }
        let file = self.filed(&balloon);
        if let Some(file) = &file {
            paper.append(&file.widget);
            paper.add_css_class("filed");
        }
        said.set_visible(!said.label().is_empty());
        paper.append(&said);
        paper.add_css_class("balloon");
        paper.add_css_class(look(&balloon));
        // Le texte ne dépasse pas de l'image.
        let widest = file.and_then(|file| file.widest()).map_or(WIDEST, |wide| wide + BORDERS);
        let held = adw::Clamp::builder()
            .maximum_size(widest)
            .tightening_threshold(widest)
            .child(&paper)
            .build();
        let line = gtk::Box::builder().halign(side).build();
        line.append(&held);
        self.paper.replace(Some(paper));
        if self.can_act() {
            let more = self.more();
            line.insert_child_after(&more, (!mine).then_some(&held));
        } else if mine {
            held.set_margin_start(BESIDE);
        } else {
            held.set_margin_end(BESIDE);
        }
        all.append(&line);
        self.said.replace(Some(said));
        let marks = balloon.marks();
        if !marks.is_empty() {
            let marks = self.marked(marks, balloon.friends);
            marks.set_halign(side);
            all.append(&marks);
        }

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
            let ways = gtk::Box::builder().spacing(18).halign(side).build();
            if balloon.can_retry() {
                ways.append(&button(words::RETRY, "link", self.asks(|| Act::Retry)));
            }
            ways.append(&button(words::DISCARD, "link", self.asks(|| Act::Discard)));
            all.append(&ways);
        }
        whole.append(&all);
        whole.set_parent(&self.widget);
        self.whole.replace(Some(whole));
        // Ce qui l'avait a été refait.
        if had_keyboard && !self.widget.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN) {
            self.widget.grab_focus();
        }
    }

    /// Son fichier. Le même reste à l'écran quand le reste du message change.
    fn filed(self: &Rc<Self>, balloon: &Balloon) -> Option<Rc<FileView>> {
        let before = self.file.take();
        let shelf = balloon.shelf.as_ref()?;
        let file = before.filter(|file| file.shelf == *shelf).unwrap_or_else(|| {
            let row = Rc::downgrade(self);
            let file = FileView::new(shelf, move |ask| {
                if let Some(row) = row.upgrade() {
                    let act = match ask {
                        Ask::Open => Act::Open,
                        Ask::Save => Act::Save,
                        Ask::Withdraw => Act::Discard,
                    };
                    (row.act)(&row, act);
                }
            });
            // Une carte prend la place de l'image : la bulle change de largeur.
            shelf.broken.watch(self, |row, _| row.fill());
            file
        });
        if let Some(paper) = file.widget.parent().and_downcast::<gtk::Box>() {
            paper.remove(&file.widget);
        }
        let outgoing = balloon.shown.outgoing.as_ref();
        file.leave(outgoing.is_some_and(|one| one.failure.is_none()));
        for one in file.buttons() {
            one.set_can_focus(self.widget.is_focusable());
            self.within.borrow_mut().push(one.clone());
        }
        self.file.replace(Some(file.clone()));
        Some(file)
    }

    /// Se voit au survol. Au clavier, c'est la touche Menu.
    fn more(self: &Rc<Self>) -> gtk::Button {
        let more = gtk::Button::builder()
            .css_classes(["bare", "more"])
            .tooltip_text(words::ACTIONS)
            .valign(gtk::Align::Start)
            .margin_top(2)
            .can_focus(false)
            .build();
        more.set_icon_name("view-more-symbolic");
        more.update_property(&[gtk::accessible::Property::Label(words::ACTIONS)]);
        let asked = self.asks(|| Act::Menu(None));
        more.connect_clicked(move |_| asked());
        more
    }

    /// Le message auquel celui-ci répond.
    fn cited(self: &Rc<Self>, quote: &Quote) -> gtk::Button {
        let inside = column(0);
        inside.add_css_class("cited");
        inside.set_valign(gtk::Align::Start);
        let short = |said: &str, look: &str, lines| {
            let label = text(said, look);
            label.set_lines(lines);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label
        };
        if let Some(author) = &quote.author {
            inside.append(&short(author, "author", 1));
        }
        inside.append(&short(&quote.said, "", 2));
        let cited = gtk::Button::builder().css_classes(["bare", "quote"]).child(&inside).build();
        let name = quote.author.as_ref().map(|author| words::in_reply_to(author, &quote.said));
        let name = name.unwrap_or_else(|| quote.said.clone());
        cited.update_property(&[gtk::accessible::Property::Label(&name)]);
        let id = quote.id.clone();
        let asked = self.asks(move || Act::Follow(id.clone()));
        cited.connect_clicked(move |_| asked());
        // Introuvable, il ne mène nulle part.
        cited.set_can_target(quote.author.is_some());
        cited.set_focusable(quote.author.is_some());
        cited.set_can_focus(self.widget.is_focusable());
        self.within.borrow_mut().push(cited.clone());
        cited
    }

    fn marked(self: &Rc<Self>, marks: Vec<Mark>, friends: bool) -> adw::WrapBox {
        let all = adw::WrapBox::builder().child_spacing(6).line_spacing(6).build();
        all.set_margin_top(4);
        all.set_margin_bottom(2);
        for mark in marks {
            let said = match mark.count {
                1 => mark.emoji.clone(),
                count => format!("{} {count}", mark.emoji),
            };
            let look = if mark.mine { "mark mine" } else { "mark" };
            let told = mark.told.clone();
            let one = button(&said, "mark", self.asks(move || Act::Mark(mark.clone())));
            one.set_css_classes(&look.split(' ').collect::<Vec<_>>());
            // Sinon, son nom reste ce qui est écrit dessus.
            one.reset_relation(gtk::AccessibleRelation::LabelledBy);
            one.update_property(&[gtk::accessible::Property::Label(&told)]);
            one.set_tooltip_text(Some(&told));
            one.set_can_target(friends);
            one.set_focusable(friends);
            one.set_can_focus(self.widget.is_focusable());
            self.within.borrow_mut().push(one.clone());
            all.append(&one);
        }
        all
    }
}

fn look(balloon: &Balloon) -> &'static str {
    if balloon.is_notice() {
        "notice"
    } else if balloon.trouble().is_some() {
        "stuck"
    } else if balloon.waits() {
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
