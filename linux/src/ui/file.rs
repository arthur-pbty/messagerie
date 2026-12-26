//! Le fichier d'un message : une image, ou une carte à enregistrer.

use std::{
    cell::{Cell, RefCell},
    fs,
    io::BufReader,
    rc::Rc,
};

use adw::prelude::*;
use gtk::{gio, glib};
use messagerie_app::{File, FileKind};
use tokio::sync::Semaphore;

use super::{
    parts::{Shared, button, column, problem, say, text},
    picture::{self, Frame, Fresh, Playing, Seen},
};
use crate::{dates, images, names, sealed::Sealed, shelved::Shelved, words};

/// De quoi rester net sur un écran agrandi deux fois.
const SIDE: u32 = 720;

thread_local! {
    /// Une grande photo prend beaucoup de mémoire, le temps de la réduire.
    static DRAWING: Rc<Semaphore> = Rc::new(Semaphore::new(2));
}

/// Ce que la personne demande.
#[derive(Clone, Copy)]
pub enum Ask {
    /// En grand.
    Open,
    Save,
    /// Le nôtre ne doit plus partir.
    Withdraw,
}

pub struct FileView {
    pub widget: gtk::Box,
    pub shelf: Rc<Shelved>,
    ask: Box<dyn Fn(Ask)>,
    /// Le nôtre, en train de partir.
    leaving: Cell<bool>,
    /// Assez près de ce qu'on voit pour être dessiné.
    near: Cell<bool>,
    frame: Frame,
    opening: gtk::Button,
    photo: gtk::Picture,
    round: gtk::Image,
    pill: gtk::Label,
    stopping: gtk::Button,
    card: gtk::Button,
    detail: gtk::Label,
    halting: gtk::Button,
    trouble: gtk::Label,
    again: gtk::Button,
    saved: gtk::Label,
    playing: RefCell<Option<Rc<Playing>>>,
}

fn size(kind: &FileKind) -> (u32, u32) {
    match *kind {
        FileKind::Image { width, height, .. } | FileKind::Video { width, height, .. } => {
            (width, height)
        }
        _ => (1, 1),
    }
}

/// Le nom d'un vocal ne dit rien à personne.
fn named(file: &File) -> String {
    match file.kind {
        FileKind::Voice { .. } => words::VOICE_RECORD.to_owned(),
        _ => names::shown(&file.name),
    }
}

/// Une image, à lire loin du fil de l'écran. `None` : piégée, abîmée, ou déjà partie.
pub async fn drawn(shelf: &Shelved, side: u32) -> Option<Seen> {
    let FileKind::Image { format, .. } = shelf.file.kind else { return None };
    let contents = shelf.open()?;
    let work = move || {
        let from = BufReader::with_capacity(256 * 1024, Sealed::new(contents));
        Fresh::new(images::drawn(from, format, side)?)
    };
    // Une image piégée peut perdre la bibliothèque qui la lit. Elle ne ferme pas l'app.
    gio::spawn_blocking(work).await.ok().flatten().map(Fresh::seen)
}

/// Copie ce fichier reçu dans les téléchargements. Fermer l'app attend la fin.
pub fn save(session: &Shared, shelf: &Rc<Shelved>) {
    let shelf = shelf.clone();
    session.run(async move |_| {
        let folder = glib::user_special_dir(glib::UserDirectory::Downloads);
        let folder = folder.unwrap_or_else(|| glib::home_dir().join("Downloads"));
        // S'il ne peut pas exister, l'enregistrement le dira.
        let _ = fs::create_dir_all(&folder);
        let named = folder.file_name().map(|name| name.to_string_lossy().into_owned());
        shelf.save(&folder, &named.unwrap_or_default()).await;
    });
}

impl FileView {
    pub fn new(shelf: &Rc<Shelved>, ask: impl Fn(Ask) + 'static) -> Rc<Self> {
        let name = named(&shelf.file);
        let kind = &shelf.file.kind;
        let is_film = matches!(kind, FileKind::Video { .. });
        let view = Rc::new_cyclic(|this: &std::rc::Weak<Self>| {
            let acts = |act: fn(&Rc<Self>)| {
                let this = this.clone();
                move || {
                    if let Some(this) = this.upgrade() {
                        act(&this);
                    }
                }
            };
            let photo = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).build();
            let round = gtk::Image::from_icon_name(if is_film {
                "media-playback-start-symbolic"
            } else {
                "folder-download-symbolic"
            });
            round.add_css_class("round");
            round.set_halign(gtk::Align::Center);
            round.set_valign(gtk::Align::Center);
            let pill = text("", "pill");
            pill.set_halign(gtk::Align::Start);
            pill.set_valign(gtk::Align::End);
            let layers = gtk::Overlay::builder().child(&photo).build();
            layers.add_overlay(&round);
            layers.add_overlay(&pill);
            // Le bouton le dit déjà.
            layers.update_state(&[gtk::accessible::State::Hidden(true)]);
            let opening = gtk::Button::builder().css_classes(["seen"]).child(&layers).build();
            let told = if is_film { words::FILE_PLAY } else { words::FILE_OPEN };
            opening.update_property(&[gtk::accessible::Property::Label(told)]);
            let open = acts(|view| (view.ask)(Ask::Open));
            opening.connect_clicked(move |_| open());
            let stopping = button(words::CANCEL, "over", acts(Self::stop));
            stopping.set_halign(gtk::Align::End);
            stopping.set_valign(gtk::Align::End);
            let over = gtk::Overlay::builder().child(&opening).build();
            over.add_overlay(&stopping);

            let named = text(&name, "strong");
            named.set_lines(3);
            named.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let detail = text("", "small");
            let sides = column(0);
            sides.append(&named);
            sides.append(&detail);
            let line = gtk::Box::builder().spacing(10).build();
            line.append(&gtk::Image::from_icon_name("text-x-generic-symbolic"));
            line.append(&sides);
            let card = gtk::Button::builder().css_classes(["bare", "card"]).child(&line).build();
            let save = acts(|view| (view.ask)(Ask::Save));
            card.connect_clicked(move |_| save());
            Self {
                widget: column(0),
                shelf: shelf.clone(),
                ask: Box::new(ask),
                leaving: Cell::default(),
                near: Cell::default(),
                frame: Frame::new(size(kind), &over),
                opening,
                photo,
                round,
                pill,
                stopping,
                card,
                detail,
                halting: button(words::CANCEL, "link", acts(Self::stop)),
                trouble: problem(),
                again: button(words::RETRY, "link", acts(Self::load)),
                saved: text("", "small"),
                playing: RefCell::default(),
            }
        });
        for one in [
            view.frame.upcast_ref::<gtk::Widget>(),
            view.trouble.upcast_ref(),
            view.again.upcast_ref(),
            view.card.upcast_ref(),
            view.halting.upcast_ref(),
            view.saved.upcast_ref(),
        ] {
            view.widget.append(one);
        }
        for one in [
            view.trouble.upcast_ref::<gtk::Widget>(),
            view.again.upcast_ref(),
            view.halting.upcast_ref(),
            view.saved.upcast_ref(),
        ] {
            one.set_margin_start(11);
            one.set_margin_end(11);
            one.set_margin_bottom(4);
        }
        view.trouble.set_margin_top(6);
        view.blur();
        shelf.arriving.watch(&view, |view, arriving| {
            view.paint();
            if !arriving && view.shelf.failure.get().is_none() {
                view.draw();
            }
        });
        shelf.done.watch(&view, |view, _| view.paint());
        shelf.failure.watch(&view, |view, _| view.paint());
        shelf.told.watch(&view, |view, _| view.paint());
        shelf.broken.watch(&view, |view, _| view.paint());
        view.paint();
        view
    }

    fn is_film(&self) -> bool {
        matches!(self.shelf.file.kind, FileKind::Video { .. })
    }

    /// Une image à sa place, et non une carte.
    fn is_seen(&self) -> bool {
        let is_photo = matches!(self.shelf.file.kind, FileKind::Image { .. });
        self.is_film() || (is_photo && !self.shelf.broken.get())
    }

    /// La largeur de l'image. `None` : ce n'en est pas une.
    pub fn widest(&self) -> Option<i32> {
        self.is_seen().then(|| Frame::widest(size(&self.shelf.file.kind)))
    }

    /// Ce qui prend le clavier, depuis ce message seulement.
    pub fn buttons(&self) -> [&gtk::Button; 5] {
        [&self.opening, &self.stopping, &self.card, &self.halting, &self.again]
    }

    pub fn leave(&self, leaving: bool) {
        self.leaving.set(leaving);
        self.paint();
    }

    /// Ce que fait la touche Entrée sur ce message.
    pub fn enter(&self) {
        if !self.leaving.get() {
            (self.ask)(if self.is_seen() { Ask::Open } else { Ask::Save });
        }
    }

    /// Près de ce qu'on voit, l'image arrive. Loin, elle rend sa mémoire.
    pub fn approach(self: &Rc<Self>, near: bool) {
        if self.near.replace(near) == near {
            return;
        }
        if !near {
            self.playing.take();
            self.blur();
            return;
        }
        let shelf = &self.shelf;
        let is_photo = matches!(shelf.file.kind, FileKind::Image { .. });
        if let Some(seen) = picture::kept(&shelf.file.id).filter(|_| is_photo) {
            self.show(&seen);
        } else if shelf.is_here() {
            self.draw();
        } else if is_photo
            && shelf.is_light()
            && !shelf.arriving.get()
            && !shelf.broken.get()
            && shelf.failure.get().is_none()
        {
            self.load();
        }
    }

    fn load(self: &Rc<Self>) {
        let shelf = self.shelf.clone();
        glib::spawn_future_local(async move { shelf.load().await });
    }

    fn stop(self: &Rc<Self>) {
        if self.leaving.get() {
            (self.ask)(Ask::Withdraw);
        } else {
            let shelf = self.shelf.clone();
            glib::spawn_future_local(async move { shelf.stop().await });
        }
    }

    /// Quelques couleurs floues, le temps que l'image arrive.
    fn blur(&self) {
        let (FileKind::Image { preview, .. } | FileKind::Video { preview, .. }) =
            &self.shelf.file.kind
        else {
            return;
        };
        self.photo.set_paintable(images::blurred(preview).map(picture::texture).as_ref());
        self.photo.remove_css_class("sharp");
    }

    fn is_sharp(&self) -> bool {
        self.photo.has_css_class("sharp")
    }

    fn show(&self, seen: &Seen) {
        self.photo.set_paintable(Some(&seen.first));
        self.photo.add_css_class("sharp");
        self.playing.replace(Playing::new(&self.photo, seen));
        self.paint();
    }

    fn draw(self: &Rc<Self>) {
        if !matches!(self.shelf.file.kind, FileKind::Image { .. }) {
            return;
        }
        let view = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let drawing = DRAWING.with(Rc::clone);
            let _turn = drawing.acquire().await;
            // Sorti de l'écran, ou déjà dessiné, pendant l'attente.
            let waits = |view: &Rc<Self>| view.near.get() && !view.is_sharp();
            let Some(shelf) = view.upgrade().filter(waits).map(|view| view.shelf.clone()) else {
                return;
            };
            if shelf.broken.get() || !shelf.is_here() {
                return;
            }
            match drawn(&shelf, SIDE).await {
                Some(seen) => {
                    picture::keep(&shelf.file.id, &seen);
                    if let Some(view) = view.upgrade().filter(waits) {
                        view.show(&seen);
                    }
                }
                // Supprimée entre-temps, elle n'est pas abîmée.
                None => shelf.broken.set(shelf.is_here()),
            }
        });
    }

    fn paint(&self) {
        let shelf = &self.shelf;
        let (is_film, is_seen, leaving) = (self.is_film(), self.is_seen(), self.leaving.get());
        // Une photo légère arrive toute seule : rien à en dire.
        let is_quiet = is_seen && !is_film && shelf.is_light();
        let going = leaving || (shelf.arriving.get() && !is_quiet);
        let size = match shelf.file.kind {
            _ if going => words::percent(shelf.done.get()),
            FileKind::Voice { seconds, .. } => dates::length(seconds),
            _ => words::size(shelf.file.size),
        };

        self.frame.set_visible(is_seen);
        self.opening.set_can_target(!leaving);
        self.opening.set_focusable(!leaving);
        let absent = !is_film && !self.is_sharp() && !shelf.is_light();
        self.round.set_visible(is_film || absent);
        self.pill.set_visible(is_film || absent || going);
        self.pill.set_label(&size);
        self.stopping.set_visible(going);

        self.card.set_visible(!is_seen);
        self.card.set_can_target(!leaving);
        self.card.set_focusable(!leaving);
        let name = named(&shelf.file);
        let told = words::save_named(&name, &size);
        self.card.update_property(&[gtk::accessible::Property::Label(&told)]);
        self.detail.set_label(&size);
        self.halting.set_visible(going && !is_seen);

        let failure = shelf.failure.get().filter(|_| is_seen && !leaving);
        let broken = match shelf.file.kind {
            // En attendant de savoir les lire.
            FileKind::Voice { .. } => Some(words::BROKEN_VOICE),
            _ => (shelf.broken.get() && !is_film).then_some(words::BROKEN_IMAGE),
        };
        let trouble = failure.as_deref().map(words::not_received).or(broken);
        say(&self.trouble, trouble.unwrap_or_default());
        self.again.set_visible(failure.is_some());
        // Une seule fois la même phrase.
        let told = shelf.told.get().filter(|told| Some(told.as_str()) != trouble);
        say(&self.saved, &told.unwrap_or_default());
    }
}
