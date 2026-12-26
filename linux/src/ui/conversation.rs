//! Une discussion ouverte : les messages, et de quoi en écrire un.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use gtk::{gdk, glib};
use messagerie_app::{Conversation, Draft, Failure, Friendship};

use super::{
    balloon::Row,
    parts::{Shared, View, appear, arrow, button, column, minutely, problem, say, sentence, text},
};
use crate::{
    dates,
    discussion::Discussion,
    live::Live,
    rows::{self, Balloon},
    session::Screen,
    words,
    writing::Writing,
};

const WIDEST: i32 = 776;
/// Plus haut que cela, on ne suit plus ce qui arrive.
const NEAR: f64 = 80.;
/// Autour du message qui a le clavier.
const MARGIN: f64 = 12.;
/// On lit la suite avant que la personne n'arrive en haut, en hauteurs d'écran.
const AHEAD: f64 = 1.5;

struct Page {
    session: Shared,
    id: String,
    /// Quand cet écran s'est ouvert.
    opened: i64,
    discussion: Rc<Discussion>,
    name: gtk::Label,
    offline: gtk::Label,
    doing: gtk::Label,
    closed: gtk::Label,
    unread: gtk::Label,
    again: gtk::Button,
    nothing: gtk::Label,
    list: gtk::Box,
    scroll: gtk::ScrolledWindow,
    down: gtk::Button,
    composer: Rc<Composer>,
    rows: RefCell<Vec<Rc<Row>>>,
    /// Où le clavier arrive dans la liste.
    pointed: RefCell<Option<String>>,
    /// La discussion tient au bas de l'écran, et suit ce qui arrive.
    follows: Cell<bool>,
    /// Une page d'avant arrive : ce qu'on lisait reste à cette distance du bas.
    held: Cell<Option<f64>>,
    latest: RefCell<Option<String>>,
    arrived: Cell<bool>,
    marking: Cell<bool>,
}

pub fn conversation(session: &Shared, id: &str, beside: &Live<bool>) -> Option<View> {
    if !session.conversations.get().iter().any(|one| one.id == id) {
        return None;
    }
    let discussion = session.discuss(id);
    let composer = Composer::new(session, id, &discussion);

    let who = column(0);
    who.set_hexpand(true);
    who.add_css_class("who");
    let name = text("", "bar");
    name.set_accessible_role(gtk::AccessibleRole::Heading);
    // Le nom entier est dans la fiche.
    name.set_lines(2);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let (offline, doing) = (text(words::OFFLINE, "soft"), text("", "soft"));
    offline.set_visible(false);
    for one in [&name, &offline, &doing] {
        who.append(one);
    }
    who.set_margin_top(8);
    who.set_size_request(-1, 36);
    let back = arrow(session);
    beside.show(&back, |back, beside| back.set_visible(!beside));
    let (going, of) = (session.clone(), id.to_owned());
    let card = button(words::CARD, "link", move || going.go(Screen::Friend(of.clone())));
    card.set_valign(gtk::Align::Start);
    card.set_margin_start(8);
    let head = gtk::Box::builder().spacing(4).build();
    head.append(&back);
    head.append(&who);
    head.append(&card);

    let list = column(0);
    list.set_accessible_role(gtk::AccessibleRole::List);
    list.update_property(&[gtk::accessible::Property::Label(words::MESSAGES)]);
    let unread = problem();
    let retrying = discussion.clone();
    let again = button(words::RETRY, "small", move || retrying.retry());
    let nothing = text(words::CONVERSATION_EMPTY, "");
    for one in [again.upcast_ref::<gtk::Widget>(), nothing.upcast_ref()] {
        one.set_visible(false);
        one.set_margin_bottom(12);
    }
    let messages = column(0);
    messages.add_css_class("messages");
    messages.set_valign(gtk::Align::End);
    messages.append(&unread);
    messages.append(&again);
    messages.append(&nothing);
    messages.append(&list);
    // GTK suivrait le clavier en glissant, et perdrait la place quand une page arrive.
    let port = gtk::Viewport::builder().scroll_to_focus(false).child(&clamped(&messages)).build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&port)
        .build();

    let page = Rc::new_cyclic(|this: &std::rc::Weak<Page>| {
        let this = this.clone();
        let down = button(words::DOWN, "small", move || {
            if let Some(this) = this.upgrade() {
                this.descend();
                // Le bouton s'en va : le clavier va là où l'on répond.
                this.enter();
            }
        });
        Page {
            session: session.clone(),
            id: id.to_owned(),
            opened: dates::now(),
            discussion,
            name,
            offline,
            doing,
            closed: text("", ""),
            unread,
            again,
            nothing,
            list,
            scroll,
            down,
            composer,
            rows: RefCell::default(),
            pointed: RefCell::default(),
            follows: Cell::new(true),
            held: Cell::default(),
            latest: RefCell::default(),
            arrived: Cell::default(),
            marking: Cell::default(),
        }
    });

    let under = adw::Bin::builder().css_classes(["down"]).child(&page.down).build();
    under.set_halign(gtk::Align::Center);
    under.set_valign(gtk::Align::End);
    under.set_margin_bottom(10);
    under.set_visible(false);
    let middle = gtk::Overlay::builder().child(&page.scroll).build();
    middle.add_overlay(&under);
    let foot = column(0);
    foot.append(&page.closed);
    foot.append(&page.composer.widget);

    let all = column(0);
    let (head, foot) = (clamped(&head), clamped(&foot));
    for (part, look) in [(&head, "head"), (&foot, "foot")] {
        let bin = adw::Bin::builder().css_classes([look]).child(part).build();
        all.append(&bin);
    }
    all.insert_child_after(&middle, all.first_child().as_ref());

    page.follow(&all);
    page.introduce();
    page.discussion.load();
    let enter = move || page.enter();
    Some(View { widget: all.upcast(), enter: Rc::new(enter) })
}

fn clamped(inside: &impl IsA<gtk::Widget>) -> adw::Clamp {
    adw::Clamp::builder().maximum_size(WIDEST).tightening_threshold(WIDEST).child(inside).build()
}

impl Page {
    fn follow(self: &Rc<Self>, whole: &gtk::Box) {
        let session = &self.session;
        session.conversations.watch(self, |page, _| {
            page.introduce();
            page.show();
            page.mark();
        });
        session.typing.watch(self, |page, _| page.introduce());
        session.watched.watch(self, |page, _| page.mark());
        session.online.watch(self, |page, online| {
            page.introduce();
            page.show();
            // Une lecture ratée faute de réseau reprend avec lui.
            if online && page.discussion.failure.get().is_some() {
                page.discussion.retry();
            }
            page.mark();
        });
        self.discussion.messages.watch(self, |page, _| page.show());
        self.discussion.failure.watch(self, |page, _| page.show());
        self.discussion.loading.watch(self, |page, _| {
            page.show();
            page.reach();
            page.mark();
        });
        minutely(self, Self::show);

        let page = Rc::downgrade(self);
        whole.connect_map(move |_| {
            if let Some(page) = page.upgrade() {
                page.mark();
            }
        });
        let place = self.scroll.vadjustment();
        let page = Rc::downgrade(self);
        place.connect_changed(move |_| {
            if let Some(page) = page.upgrade() {
                page.keep_place();
            }
        });
        let page = Rc::downgrade(self);
        place.connect_value_changed(move |_| {
            if let Some(page) = page.upgrade() {
                page.scrolled();
            }
        });

        let keys = gtk::EventControllerKey::new();
        let page = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, held| {
            page.upgrade().map_or(glib::Propagation::Proceed, |page| page.press(key, held))
        });
        self.list.add_controller(keys);
        let copying = gtk::EventControllerKey::new();
        copying.set_propagation_phase(gtk::PropagationPhase::Capture);
        let page = Rc::downgrade(self);
        copying.connect_key_pressed(move |_, key, _, held| match page.upgrade() {
            Some(page)
                if held.contains(gdk::ModifierType::CONTROL_MASK)
                    && matches!(key, gdk::Key::c | gdk::Key::C) =>
            {
                page.copy()
            }
            _ => glib::Propagation::Proceed,
        });
        whole.add_controller(copying);
        // Un seul texte choisi à la fois dans toute la discussion.
        let choosing = gtk::GestureClick::new();
        choosing.set_propagation_phase(gtk::PropagationPhase::Capture);
        let page = Rc::downgrade(self);
        choosing.connect_pressed(move |click, _, _, _| {
            let extends = click.current_event_state().contains(gdk::ModifierType::SHIFT_MASK);
            if let Some(page) = page.upgrade().filter(|_| !extends) {
                page.rows.borrow().iter().for_each(|row| row.release());
            }
        });
        self.list.add_controller(choosing);
        let entering = gtk::EventControllerFocus::new();
        let page = Rc::downgrade(self);
        entering.connect_enter(move |_| {
            if let Some(page) = page.upgrade() {
                page.reveal();
            }
        });
        self.list.add_controller(entering);
    }

    fn now(&self) -> Option<Conversation> {
        self.session.conversations.get().iter().find(|one| one.id == self.id).cloned()
    }

    /// L'ami, et si on peut encore lui écrire.
    fn introduce(&self) {
        let Some(now) = self.now() else { return };
        let name = rows::name(&now);
        self.name.set_label(name);
        let online = self.session.online.get();
        appear(&self.offline, !online);
        let all = self.session.conversations.get();
        let twin = all.iter().any(|one| one.id != self.id && rows::name(one) == name);
        let doing = if !online {
            ""
        } else if self.session.typing.get().contains(&self.id) {
            words::TYPING
        } else if twin {
            &now.friend
        } else {
            ""
        };
        self.doing.set_label(doing);
        self.doing.set_visible(!doing.is_empty());
        let friends = rows::are_friends(&now);
        self.composer.widget.set_visible(friends);
        self.closed.set_visible(!friends);
        let is_deleted = now.friendship == Friendship::Deleted;
        self.closed.set_label(if is_deleted { words::DELETED_ACCOUNT } else { words::REMOVED });
    }

    fn show(self: &Rc<Self>) {
        let Some(now) = self.now() else { return };
        let balloons = rows::balloons(
            &self.discussion.messages.get(),
            &now,
            dates::now(),
            &rows::Around::default(),
        );
        let empty = balloons.is_empty();
        let newest = balloons.last().cloned();
        let is_new = self.settle(balloons);

        // Sans réseau, le haut de l'écran le dit déjà.
        let failure = self.discussion.failure.get();
        let failure = failure.filter(|_| self.session.online.get() || empty);
        self.again.set_visible(failure.is_some());
        let calm = !self.discussion.loading.get() && failure.is_none();
        say(&self.unread, &failure.map(|code| sentence(&code)).unwrap_or_default());
        self.nothing.set_visible(empty && calm && rows::are_friends(&now));
        if let Some(newest) = newest {
            self.arrive(&newest, is_new);
        }
    }

    /// Range les bulles à l'écran. Rend `true` si la dernière vient d'arriver.
    fn settle(self: &Rc<Self>, balloons: Vec<Balloon>) -> bool {
        let mut before = self.rows.take();
        let first = before.first().map(|row| row.key());
        let had_keyboard = self.has_keyboard();
        let mut is_new = false;
        let mut now: Vec<Rc<Row>> = Vec::with_capacity(balloons.len());
        // Presque toujours, tout est déjà dans l'ordre : on cherche d'abord à la suite.
        let mut next = 0;
        for balloon in balloons {
            let key = &balloon.shown.key;
            let is_here = |row: &Rc<Row>| row.shown.borrow().shown.key == *key;
            let at = if before.get(next).is_some_and(is_here) {
                Some(next)
            } else {
                before.iter().position(is_here)
            };
            is_new = at.is_none();
            let row = if let Some(at) = at {
                next = at + 1;
                before[at].show(balloon);
                before[at].clone()
            } else {
                let page = Rc::downgrade(self);
                let row = Rc::new(Row::new(balloon, move |message| {
                    if let Some(page) = page.upgrade() {
                        page.discard(message);
                    }
                }));
                row.fill();
                row
            };
            now.push(row);
        }
        before.retain(|row| !now.iter().any(|one| Rc::ptr_eq(one, row)));
        for gone in before {
            self.list.remove(&gone.widget);
        }
        let mut last: Option<gtk::Widget> = None;
        for row in &now {
            if row.widget.parent().is_none() {
                self.list.insert_child_after(&row.widget, last.as_ref());
            } else if row.widget.prev_sibling() != last {
                self.list.reorder_child_after(&row.widget, last.as_ref());
            }
            last = Some(row.widget.clone().upcast());
        }
        // Des messages plus anciens au-dessus : ce qu'on lisait ne bouge pas.
        if first.is_some() && now.first().map(|row| row.key()) != first && !self.follows.get() {
            self.held.set(Some(self.below()));
        }
        self.rows.replace(now);
        let pointed = self.pointed.borrow().clone();
        let kept = pointed.filter(|key| self.rows.borrow().iter().any(|row| row.key() == *key));
        let is_inside = self.has_keyboard();
        match kept.filter(|_| is_inside) {
            Some(key) => self.point(&key),
            None => self.point_newest(),
        }
        if had_keyboard && !is_inside {
            self.enter();
        }
        is_new
    }

    fn has_keyboard(&self) -> bool {
        self.list.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN)
    }

    /// Le clavier, en venant d'ailleurs, arrive sur ce message.
    fn point(&self, key: &str) {
        self.rows.borrow().iter().for_each(|row| row.point(row.key() == key));
        self.pointed.replace(Some(key.to_owned()));
    }

    fn point_newest(&self) {
        let newest = self.rows.borrow().last().map(|row| row.key());
        if let Some(newest) = newest {
            self.point(&newest);
        }
    }

    /// Un nouveau message : on le suit si on est en bas, ou si c'est le nôtre.
    fn arrive(&self, newest: &Balloon, is_new: bool) {
        let first = self.latest.replace(Some(newest.shown.key.clone())).is_none();
        if !is_new && !first {
            return;
        }
        let message = &newest.shown.message;
        let theirs = !message.from_me && message.at.is_some_and(|at| at >= self.opened);
        if theirs && !first {
            let said = words::said(&newest.friend, &words::summary(message));
            self.list.announce(&said, gtk::AccessibleAnnouncementPriority::Medium);
        }
        if first || newest.shown.unsaved || self.follows.get() {
            self.descend();
        } else {
            self.arrived.set(true);
            self.offer_down();
        }
    }

    /// Ce qu'il y a plus bas que l'écran.
    fn below(&self) -> f64 {
        let place = self.scroll.vadjustment();
        place.upper() - place.page_size() - place.value()
    }

    fn descend(&self) {
        self.follows.set(true);
        let place = self.scroll.vadjustment();
        place.set_value(place.upper() - place.page_size());
        self.offer_down();
    }

    /// La hauteur a changé : un message de plus, ou une autre taille de fenêtre.
    fn keep_place(&self) {
        let place = self.scroll.vadjustment();
        let bottom = place.upper() - place.page_size();
        if self.follows.get() {
            place.set_value(bottom);
        } else if let Some(below) = self.held.take() {
            place.set_value(bottom - below);
        }
        self.reach();
    }

    fn scrolled(&self) {
        self.follows.set(self.below() <= NEAR);
        self.offer_down();
        self.reach();
    }

    /// Le bouton qui ramène en bas.
    fn offer_down(&self) {
        let away = !self.follows.get();
        if !away {
            self.arrived.set(false);
        }
        let arrived = self.arrived.get();
        self.down.set_label(if arrived { words::ARRIVED } else { words::DOWN });
        self.down.set_css_classes(&[if arrived { "small-primary" } else { "small" }]);
        if let Some(under) = self.down.parent() {
            under.set_visible(away);
        }
    }

    /// Lit la page d'avant quand on s'approche du haut.
    fn reach(&self) {
        let (discussion, place) = (&self.discussion, self.scroll.vadjustment());
        let can = discussion.more.get() && !discussion.loading.get();
        let near = place.value() < place.page_size() * AHEAD;
        if can && near && discussion.failure.get().is_none() {
            discussion.older();
        }
    }

    /// Lu, si la personne regarde.
    fn mark(self: &Rc<Self>) {
        let (session, discussion) = (&self.session, &self.discussion);
        let is_read = session.watched.get()
            && session.online.get()
            && self.list.is_mapped()
            && !discussion.loading.get()
            && discussion.failure.get().is_none();
        let waits = self.now().is_some_and(|now| now.unread > 0);
        if !is_read || !waits || self.marking.replace(true) {
            return;
        }
        let page = self.clone();
        glib::spawn_future_local(async move {
            let id = page.id.clone();
            // Raté, il sera redit à la prochaine nouvelle.
            let _ = page.session.attempt(async |engine| engine.mark_read(id).await).await;
            page.marking.set(false);
        });
    }

    /// Ce qui est choisi à la souris, ou le message qui a le clavier. Choisir un texte ne donne
    /// pas le clavier au message : il reste souvent dans le champ.
    fn copy(&self) -> glib::Propagation {
        if self.composer.entry.buffer().has_selection() {
            return glib::Propagation::Proceed;
        }
        let rows = self.rows.borrow();
        let pointed = self.pointed.borrow().clone().filter(|_| self.has_keyboard());
        let whole = || rows.iter().find(|row| Some(row.key()) == pointed)?.whole();
        match rows.iter().find_map(|row| row.chosen()).or_else(whole) {
            Some(said) => {
                self.list.clipboard().set_text(&said);
                glib::Propagation::Stop
            }
            None => glib::Propagation::Proceed,
        }
    }

    fn press(&self, key: gdk::Key, held: gdk::ModifierType) -> glib::Propagation {
        if held.contains(gdk::ModifierType::CONTROL_MASK) {
            return glib::Propagation::Proceed;
        }
        let rows = self.rows.borrow();
        let pointed = self.pointed.borrow().clone();
        let at = rows.iter().position(|row| Some(row.key()) == pointed).unwrap_or(0);
        let last = rows.len().saturating_sub(1);
        let to = match key {
            gdk::Key::Up => at.saturating_sub(1),
            gdk::Key::Down => (at + 1).min(last),
            gdk::Key::Home => 0,
            gdk::Key::End => last,
            _ => return glib::Propagation::Proceed,
        };
        let Some(row) = rows.get(to).cloned() else { return glib::Propagation::Proceed };
        rows.iter().for_each(|row| row.release());
        drop(rows);
        self.point(&row.key());
        row.widget.grab_focus();
        self.reveal();
        glib::Propagation::Stop
    }

    /// Fait défiler jusqu'au message qui a le clavier.
    fn reveal(&self) {
        let pointed = self.pointed.borrow().clone();
        let place = self.scroll.vadjustment();
        let bounds = {
            let rows = self.rows.borrow();
            let row = rows.iter().find(|row| Some(row.key()) == pointed);
            let inside = self.scroll.child().and_then(|port| port.first_child());
            row.zip(inside).and_then(|(row, inside)| row.widget.compute_bounds(&inside))
        };
        let Some(bounds) = bounds else { return };
        let (top, height) = (f64::from(bounds.y()), f64::from(bounds.height()));
        let (above, below) = (top - MARGIN, top + height + MARGIN);
        if above < place.value() {
            place.set_value(above);
        } else if below > place.value() + place.page_size() {
            place.set_value(below - place.page_size());
        }
    }

    /// Efface un message qui ne partira pas. Son texte revient dans le champ.
    fn discard(self: &Rc<Self>, message: &str) {
        let (page, message) = (self.clone(), message.to_owned());
        self.session.run(async move |session| {
            let (id, refused) = (page.id.clone(), message.clone());
            match session.attempt(async |engine| engine.discard(id, refused).await).await {
                Ok(()) => {
                    let all = page.discussion.messages.get();
                    let gone = all.iter().find(|one| one.message.id == message);
                    if let Some(gone) = gone.filter(|one| !one.message.text.is_empty()) {
                        page.composer.writing.give_back(&gone.message.text);
                    }
                    page.discussion.forget(&message);
                    page.enter();
                }
                Err(code) => say(&page.composer.trouble, &sentence(&code)),
            }
        });
    }

    fn enter(&self) {
        if self.composer.widget.is_visible() {
            self.composer.enter();
        } else {
            let newest = self.rows.borrow().last().map(|row| row.widget.clone());
            if let Some(newest) = newest {
                newest.grab_focus();
            }
        }
    }
}

struct Composer {
    widget: gtk::Box,
    session: Shared,
    id: String,
    discussion: Rc<Discussion>,
    writing: Rc<Writing>,
    entry: gtk::TextView,
    trouble: gtk::Label,
    /// L'app remet un texte : la personne n'écrit pas.
    filling: Cell<bool>,
}

impl Composer {
    fn new(session: &Shared, id: &str, discussion: &Rc<Discussion>) -> Rc<Self> {
        let writing = session.draft(id);
        let entry = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .hexpand(true)
            .top_margin(9)
            .bottom_margin(9)
            .left_margin(12)
            .right_margin(12)
            .build();
        entry.update_property(&[gtk::accessible::Property::Label(words::WRITE)]);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(170)
            .child(&entry)
            .build();
        let hint = text(words::WRITE, "hint");
        hint.set_wrap(false);
        hint.set_ellipsize(gtk::pango::EllipsizeMode::End);
        hint.set_can_target(false);
        hint.set_halign(gtk::Align::Start);
        hint.set_valign(gtk::Align::Start);
        hint.set_margin_top(9);
        hint.set_margin_start(12);
        hint.set_margin_end(12);
        // Le champ porte déjà ce nom.
        hint.update_state(&[gtk::accessible::State::Hidden(true)]);
        let over = gtk::Overlay::builder().child(&scroll).css_classes(["field"]).build();
        over.add_overlay(&hint);
        over.set_hexpand(true);

        let widget = column(8);
        let trouble = problem();
        widget.append(&trouble);
        let composer = Rc::new(Self {
            widget,
            session: session.clone(),
            id: id.to_owned(),
            discussion: discussion.clone(),
            writing,
            entry,
            trouble,
            filling: Cell::default(),
        });
        let sending = Rc::downgrade(&composer);
        let send = button(words::SEND, "primary", move || {
            if let Some(composer) = sending.upgrade() {
                composer.send();
            }
        });
        send.set_valign(gtk::Align::End);
        let line = gtk::Box::builder().spacing(10).build();
        line.append(&over);
        line.append(&send);
        composer.widget.append(&line);

        let buffer = composer.entry.buffer();
        composer.writing.text.show(&composer, move |composer, text| {
            hint.set_visible(text.is_empty());
            let buffer = composer.entry.buffer();
            if text_of(&buffer) != text {
                composer.filling.set(true);
                buffer.set_text(&text);
                composer.filling.set(false);
                buffer.place_cursor(&buffer.end_iter());
            }
        });
        let typing = Rc::downgrade(&composer);
        buffer.connect_changed(move |buffer| {
            let Some(composer) = typing.upgrade().filter(|one| !one.filling.get()) else { return };
            let text = text_of(buffer);
            if composer.writing.text.get() != text {
                if !text.is_empty() {
                    composer.session.wrote(&composer.id);
                }
                composer.writing.text.set(text);
            }
        });
        composer.listen();
        composer
    }

    /// Entrée envoie, sauf avec Maj, ou quand elle finit un caractère composé.
    fn listen(self: &Rc<Self>) {
        let composing = Rc::new(Cell::new(false));
        let told = composing.clone();
        self.entry.connect_preedit_changed(move |_, preedit| told.set(!preedit.is_empty()));
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let composer = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, held| {
            let is_enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter);
            let is_line = held.contains(gdk::ModifierType::SHIFT_MASK);
            match composer.upgrade() {
                Some(composer) if is_enter && !is_line && !composing.get() => {
                    composer.send();
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.entry.add_controller(keys);
    }

    fn enter(&self) {
        self.entry.grab_focus();
    }

    fn send(self: &Rc<Self>) {
        let text = self.writing.text.get();
        if text.trim().is_empty() {
            return;
        }
        self.writing.text.set(String::new());
        self.session.sent(&self.id);
        say(&self.trouble, "");
        self.enter();
        let composer = self.clone();
        self.session.run(async move |session| {
            let draft = Draft { text: text.clone(), file: None, reply_to: None, at: None };
            let id = composer.id.clone();
            let sent = session.ask(async |engine| engine.send(id, draft).await);
            if let Err(Failure::Refused { code }) =
                composer.discussion.send(&text, None, sent).await
            {
                composer.writing.give_back(&text);
                say(&composer.trouble, &sentence(&code));
            }
        });
    }
}

fn text_of(buffer: &gtk::TextBuffer) -> String {
    buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).to_string()
}
