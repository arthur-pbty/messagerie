//! Écrire à un ami, ou changer un message déjà envoyé.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use messagerie_app::{Conversation, Message};

use super::{
    chosen::Selection,
    menu::{self, Menu},
    parts::{Shared, button, column, problem, say, sentence, text},
    schedule,
};
use crate::{
    composer::Composer as Sender,
    dates,
    discussion::Discussion,
    files,
    given::{self, Given},
    rows::{self, Shown},
    session::Screen,
    words,
    writing::Chosen,
};

pub struct Composer {
    pub widget: gtk::Box,
    pub entry: gtk::TextView,
    session: Shared,
    id: String,
    sender: Rc<Sender>,
    discussion: Rc<Discussion>,
    friend: RefCell<String>,
    trouble: gtk::Label,
    planned: gtk::Button,
    vanishing: gtk::Label,
    /// Ce à quoi on répond, ou ce qu'on modifie.
    about: gtk::Box,
    doing: gtk::Label,
    citing: gtk::Label,
    stopping: gtk::Button,
    attach: gtk::Button,
    sending: gtk::Button,
    chosen: Rc<Selection>,
    /// « Dépose pour joindre »
    veil: gtk::Label,
    /// Un message déjà envoyé, en train de changer. Ce qui était commencé attend.
    editing: RefCell<Option<Message>>,
    /// L'app remet un texte : la personne n'écrit pas.
    filling: Cell<bool>,
}

/// Un bouton qui n'est qu'un dessin.
fn sign(icon: &str, name: &str, clicked: impl Fn() + 'static) -> gtk::Button {
    let sign = gtk::Button::builder().css_classes(["bare", "sign"]).build();
    sign.connect_clicked(move |_| clicked());
    sign.set_icon_name(icon);
    call(&sign, name);
    sign
}

fn call(sign: &gtk::Button, name: &str) {
    sign.set_tooltip_text(Some(name));
    sign.update_property(&[gtk::accessible::Property::Label(name)]);
}

impl Composer {
    pub fn new(session: &Shared, id: &str, discussion: &Rc<Discussion>) -> Rc<Self> {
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

        let composer = Rc::new_cyclic(|this: &std::rc::Weak<Self>| {
            let acts = |act: fn(&Rc<Self>)| {
                let this = this.clone();
                move || {
                    if let Some(this) = this.upgrade() {
                        act(&this);
                    }
                }
            };
            let (going, of) = (session.clone(), id.to_owned());
            Self {
                widget: column(0),
                entry,
                session: session.clone(),
                id: id.to_owned(),
                sender: Rc::new(Sender::new(session, discussion, id)),
                discussion: discussion.clone(),
                friend: RefCell::default(),
                trouble: problem(),
                planned: button("", "link", move || going.go(Screen::Scheduled(of.clone()))),
                vanishing: text("", "small"),
                about: gtk::Box::builder().spacing(10).css_classes(["about"]).build(),
                doing: text("", "strong"),
                citing: text("", "soft"),
                stopping: sign("window-close-symbolic", words::STOP_REPLYING, acts(Self::give_up)),
                attach: sign("list-add-symbolic", words::ATTACH, acts(Self::offer)),
                sending: button(words::SEND, "primary", acts(Self::send)),
                chosen: {
                    let (removing, refusing) = (this.clone(), this.clone());
                    Selection::new(
                        move |one| {
                            if let Some(composer) = removing.upgrade() {
                                composer.sender.writing.remove(one);
                                composer.enter();
                            }
                        },
                        move |one| {
                            if let Some(composer) = refusing.upgrade() {
                                composer.refuse(one);
                            }
                        },
                    )
                },
                veil: text(words::DROP, "veil"),
                editing: RefCell::default(),
                filling: Cell::default(),
            }
        });
        composer.arrange();
        composer.listen();
        composer
    }

    fn arrange(self: &Rc<Self>) {
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(170)
            .child(&self.entry)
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
        self.entry.buffer().connect_changed({
            let hint = hint.clone();
            move |buffer| hint.set_visible(buffer.char_count() == 0)
        });
        let over = gtk::Overlay::builder().child(&scroll).css_classes(["field"]).build();
        over.add_overlay(&hint);
        over.set_hexpand(true);

        self.vanishing.set_margin_bottom(6);
        self.trouble.set_margin_bottom(8);
        self.about.set_margin_bottom(8);
        let said = column(0);
        said.set_hexpand(true);
        said.set_valign(gtk::Align::Center);
        self.citing.set_lines(2);
        self.citing.set_ellipsize(gtk::pango::EllipsizeMode::End);
        said.append(&self.doing);
        said.append(&self.citing);
        self.stopping.set_valign(gtk::Align::Start);
        self.about.append(&said);
        self.about.append(&self.stopping);
        self.attach.set_valign(gtk::Align::End);
        self.sending.set_valign(gtk::Align::End);
        let line = gtk::Box::builder().spacing(10).build();
        line.append(&self.attach);
        line.append(&over);
        line.append(&self.sending);
        self.widget.append(&self.planned);
        self.widget.append(&self.vanishing);
        self.widget.append(&self.trouble);
        self.widget.append(&self.about);
        self.widget.append(&self.chosen.widget);
        self.widget.append(&line);
    }

    fn listen(self: &Rc<Self>) {
        let typing = Rc::downgrade(self);
        self.entry.buffer().connect_changed(move |_| {
            let Some(composer) = typing.upgrade().filter(|one| !one.filling.get()) else { return };
            let written = composer.written();
            let text = &composer.sender.writing.text;
            if composer.editing.borrow().is_none() && text.get() != written {
                if !written.is_empty() {
                    composer.session.wrote(&composer.id);
                }
                text.set(written);
            }
        });
        // Un message qui n'est pas parti a pu rendre son texte.
        self.sender.writing.text.show(self, |composer, text| {
            if composer.editing.borrow().is_none() {
                composer.fill(&text);
            }
        });
        self.sender.writing.reply_to.show(self, |composer, to| {
            composer.discussion.answers(to.as_deref());
            composer.show();
        });
        self.sender.writing.chosen.show(self, |composer, chosen| composer.chosen.show(&chosen));
        self.sender.writing.leaving.show(self, |composer, leaving| composer.chosen.leave(leaving));
        let pasting = Rc::downgrade(self);
        self.entry.connect_paste_clipboard(move |entry| {
            let clipboard = entry.clipboard();
            let Some(composer) = pasting.upgrade().filter(|_| given::holds(&clipboard.formats()))
            else {
                return;
            };
            entry.stop_signal_emission_by_name("paste-clipboard");
            composer.paste(clipboard);
        });
        // Le message auquel on répond a pu être trouvé.
        self.discussion.messages.watch(self, |composer, _| composer.show());

        // Entrée envoie, sauf avec Maj, ou quand elle finit un caractère composé.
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

    /// Ce qui a changé chez l'ami, ou dans les réglages de la discussion.
    pub fn introduce(&self, now: &Conversation) {
        self.friend.replace(rows::name(now).to_owned());
        self.planned.set_label(&words::scheduled_count(now.scheduled));
        self.planned.set_visible(now.scheduled > 0);
        let lasts = now.lasts.map(|lasts| words::vanishing(&dates::duration(lasts)));
        self.vanishing.set_visible(lasts.is_some());
        self.vanishing.set_label(&lasts.unwrap_or_default());
        self.show();
    }

    fn show(&self) {
        let is_editing = self.editing.borrow().is_some();
        let reply_to = self.sender.writing.reply_to.get().filter(|_| !is_editing);
        let quoted = reply_to.as_ref().and_then(|one| self.discussion.quoted(one));
        self.about.set_visible(is_editing || reply_to.is_some());
        let friend = self.friend.borrow();
        let is_mine = quoted.as_ref().is_some_and(|one| one.from_me);
        let doing = if is_editing {
            words::EDITING.to_owned()
        } else {
            words::replying((!is_mine).then_some(friend.as_str()))
        };
        self.doing.set_label(&doing);
        self.citing.set_label(&quoted.map(|one| words::summary(&one)).unwrap_or_default());
        self.citing.set_visible(!is_editing);
        call(&self.stopping, if is_editing { words::STOP_EDITING } else { words::STOP_REPLYING });
        self.attach.set_visible(!is_editing);
        self.chosen.widget.set_visible(!is_editing);
        let send = if is_editing { words::FRIEND_SAVE } else { words::SEND };
        // Le même mot remis ferait redire le bouton.
        if self.sending.label().as_deref() != Some(send) {
            self.sending.set_label(send);
        }
    }

    pub fn enter(&self) {
        self.entry.grab_focus();
    }

    fn written(&self) -> String {
        let buffer = self.entry.buffer();
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).to_string()
    }

    fn fill(&self, text: &str) {
        if self.written() != text {
            let buffer = self.entry.buffer();
            self.filling.set(true);
            buffer.set_text(text);
            self.filling.set(false);
            buffer.place_cursor(&buffer.end_iter());
        }
    }

    /// Dit pourquoi ça n'a pas marché, même si la discussion s'est fermée depuis.
    pub fn tell(&self, done: Result<(), String>) {
        let told = done.err().map(|code| sentence(&code));
        let here = Screen::Conversation(self.id.clone());
        if told.is_some() && !self.session.screens.get().contains(&here) {
            self.session.notice.set(told);
        } else {
            say(&self.trouble, &told.unwrap_or_default());
        }
    }

    pub fn reply(&self, message: &Message) {
        self.quit();
        self.sender.writing.reply_to.set(Some(message.id.clone()));
        self.enter();
    }

    pub fn edit(&self, message: &Message, text: &str) {
        self.editing.replace(Some(message.clone()));
        self.fill(text);
        self.show();
        self.enter();
    }

    /// Ne modifie plus, ou ne répond plus. `false` : il n'y avait rien à arrêter.
    pub fn quit(&self) -> bool {
        if self.editing.take().is_some() {
            self.fill(&self.sender.writing.text.get());
            self.show();
            return true;
        }
        let reply_to = &self.sender.writing.reply_to;
        let was_replying = reply_to.get().is_some();
        reply_to.set(None);
        was_replying
    }

    fn give_up(self: &Rc<Self>) {
        self.quit();
        self.enter();
    }

    /// Fait quelque chose d'un message, et dit si ça n'a pas marché. Fermer l'app attend la fin.
    pub fn does(self: &Rc<Self>, work: impl AsyncFnOnce(&Sender) -> Result<(), String> + 'static) {
        let composer = self.clone();
        self.session.run(async move |_| {
            let done = work(&composer.sender).await;
            composer.tell(done);
        });
    }

    pub fn sender(&self) -> Rc<Sender> {
        self.sender.clone()
    }

    fn send(self: &Rc<Self>) {
        self.enter();
        let editing = self.editing.borrow().clone();
        if let Some(message) = editing {
            self.save(message, self.written().trim().to_owned());
        } else if !self.sender.writing.is_empty() {
            say(&self.trouble, "");
            self.does(async |sender| sender.send().await);
        }
    }

    fn save(self: &Rc<Self>, message: Message, text: String) {
        if text.is_empty() {
            return;
        }
        self.quit();
        say(&self.trouble, "");
        if text == message.text {
            return;
        }
        let composer = self.clone();
        self.session.run(async move |_| {
            let saved = composer.sender.edit(&message, &text).await;
            // La modification revient, si la personne n'en a pas commencé une autre.
            if saved.is_err() && composer.editing.borrow().is_none() {
                composer.edit(&message, &text);
            }
            composer.tell(saved);
        });
    }

    /// Efface un message qui ne partira pas. Son texte revient dans le champ.
    pub fn discard(self: &Rc<Self>, shown: Shown) {
        let composer = self.clone();
        self.does(async move |sender| {
            let gone = sender.discard(&shown).await;
            if composer.widget.is_mapped() {
                composer.enter();
            }
            gone
        });
    }

    fn offer(self: &Rc<Self>) {
        let menu = Menu::new();
        for (said, pictures) in [(words::ATTACH_PICTURES, true), (words::ATTACH_FILES, false)] {
            let composer = self.clone();
            menu.add(said, move || composer.pick(pictures));
        }
        let composer = self.clone();
        menu.add(words::SCHEDULE, move || composer.plan());
        menu.open(&self.widget, &menu::place(&self.attach, &self.widget), gtk::Align::Start);
    }

    /// Dans la fenêtre du système. « Photo ou vidéo » allège, « Fichier » envoie tel quel.
    fn pick(self: &Rc<Self>, pictures: bool) {
        let said = if pictures { words::ATTACH_PICTURES } else { words::ATTACH_FILES };
        let dialog = gtk::FileDialog::builder().title(said).modal(true).build();
        if pictures {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some(said));
            for ending in files::PICTURES.iter().chain(&files::FILMS) {
                filter.add_suffix(ending);
            }
            dialog.set_default_filter(Some(&filter));
        }
        let window = self.widget.root().and_downcast::<gtk::Window>();
        let composer = self.clone();
        glib::spawn_future_local(async move {
            // Fermée sans rien choisir : rien à dire.
            let Ok(all) = dialog.open_multiple_future(window.as_ref()).await else { return };
            let all = all.iter::<gio::File>().flatten().collect();
            composer.take(all, !pictures).await;
        });
    }

    /// Joint ces fichiers.
    async fn take(self: &Rc<Self>, all: Vec<gio::File>, as_is: bool) {
        let lot = given::sort(all).await;
        // L'ami a pu nous retirer pendant le choix.
        if !self.widget.is_visible() {
            return;
        }
        let trouble = if lot.folder {
            Some(words::FOLDER_REFUSED)
        } else {
            lot.unreadable.then_some(words::FILE_UNREADABLE)
        };
        self.join(lot.files, as_is);
        if let Some(trouble) = trouble {
            say(&self.trouble, trouble);
        }
    }

    fn join(self: &Rc<Self>, all: Vec<Given>, as_is: bool) {
        if self.editing.borrow().is_some() {
            self.quit();
        }
        say(&self.trouble, "");
        for one in all {
            let name = one.name.clone();
            let new = || {
                Chosen::new(&name, &self.session, async move |engine| {
                    one.prepare(engine, as_is).await
                })
            };
            if !self.sender.writing.add(new) {
                say(&self.trouble, words::TOO_MANY_FILES);
                break;
            }
        }
        self.enter();
    }

    /// Celui-ci ne pourra pas partir.
    fn refuse(&self, one: &Rc<Chosen>) {
        // Deux signes du même fichier : le premier l'a déjà retiré.
        if self.sender.writing.chosen.get().contains(one) {
            self.sender.writing.remove(one);
            self.tell(one.failure.get().map_or(Ok(()), Err));
        }
    }

    fn paste(self: &Rc<Self>, clipboard: gdk::Clipboard) {
        let composer = self.clone();
        glib::spawn_future_local(async move {
            let now = glib::Priority::DEFAULT;
            if given::holds_files(&clipboard.formats()) {
                let list = clipboard.read_value_future(gdk::FileList::static_type(), now).await;
                let all = list.ok().and_then(|list| list.get::<gdk::FileList>().ok());
                match all.map(|all| all.files()) {
                    Some(all) if !all.is_empty() => composer.take(all, false).await,
                    _ => say(&composer.trouble, words::FILE_UNREADABLE),
                }
                return;
            }
            let image = clipboard.read_texture_future().await.ok().flatten();
            composer.draw(image).await;
        });
    }

    /// Une image collée ou déposée.
    async fn draw(self: &Rc<Self>, image: Option<gdk::Texture>) {
        let given = match image {
            Some(image) => Given::pasted(image).await,
            None => None,
        };
        match given {
            Some(given) if self.widget.is_visible() => self.join(vec![given], false),
            Some(_) => {}
            None => say(&self.trouble, words::FILE_UNREADABLE),
        }
    }

    /// Ce qu'on tire d'une autre fenêtre, n'importe où sur `whole`.
    pub fn accept(self: &Rc<Self>, whole: &gtk::Overlay) {
        self.veil.set_visible(false);
        self.veil.set_can_target(false);
        self.veil.set_xalign(0.5);
        whole.add_overlay(&self.veil);
        let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
        target.set_types(&[gdk::FileList::static_type(), gdk::Texture::static_type()]);
        // Le champ du texte prendrait le nom du fichier.
        target.set_propagation_phase(gtk::PropagationPhase::Capture);
        let composer = Rc::downgrade(self);
        target.connect_accept(move |_, drop| {
            composer.upgrade().is_some_and(|composer| {
                composer.widget.is_visible() && given::holds(&drop.formats())
            })
        });
        let veil = self.veil.downgrade();
        let cover = move |on| {
            if let Some(veil) = veil.upgrade() {
                veil.set_visible(on);
            }
        };
        let uncover = cover.clone();
        target.connect_enter(move |_, _, _| {
            cover(true);
            gdk::DragAction::COPY
        });
        target.connect_leave(move |_| uncover(false));
        let composer = Rc::downgrade(self);
        target.connect_drop(move |_, value, _, _| {
            let Some(composer) = composer.upgrade() else { return false };
            composer.veil.set_visible(false);
            let files = value.get::<gdk::FileList>().ok().map(|all| all.files());
            let image = value.get::<gdk::Texture>().ok();
            glib::spawn_future_local(async move {
                match files {
                    Some(files) => composer.take(files, false).await,
                    None => composer.draw(image).await,
                }
            });
            true
        });
        whole.add_controller(target);
    }

    fn plan(self: &Rc<Self>) {
        if self.sender.writing.is_empty() {
            say(&self.trouble, words::SCHEDULE_NO_MESSAGE);
            return;
        }
        say(&self.trouble, "");
        let sender = self.sender.clone();
        schedule::ask(&self.session, &self.widget, None, move |at, _| {
            let sender = sender.clone();
            async move { sender.schedule(at).await }
        });
    }
}
