//! Toute la fenêtre : l'enveloppe, les bandeaux, et l'écran ouvert. S'il y a la place, la
//! liste des discussions reste à côté.

use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    sync::Arc,
};

use adw::prelude::*;
use gtk::{gio, glib};

use super::{
    account, arrival, conversation,
    envelope::Envelope,
    friends,
    installer::Next,
    parts::{self, Banner, Shared, View, button, column, spaced, text},
    picture,
    question::{Answer, Question},
    scheduled, screens, theme,
    tray::Tray,
    viewer,
};
use crate::{
    alerts::Alerts,
    desktop::{self, System},
    lining,
    live::Live,
    place::{self, Place},
    session::{Received, Screen, Stage},
    updates::{State, Updates},
    words,
};

/// En lettres de taille normale.
const WIDE: f64 = 800.;
const SHORT: i32 = 480;
/// Le rabat quand l'écran a mieux à montrer.
const NARROW: i32 = 48;

/// Ce que GTK compte pour un point, en lettres de taille normale.
const DPI: f64 = 96. * 1024.;

/// Ce que montre la fenêtre.
#[derive(Clone, Debug, PartialEq)]
enum Page {
    /// Avant que l'app soit prête.
    Stage(Stage),
    /// Un code de secours à noter, avant tout le reste.
    Code(String),
    Screen(Screen),
}

pub struct Shell(Rc<Inside>);

struct Inside {
    window: adw::ApplicationWindow,
    session: Shared,
    alerts: Rc<Alerts>,
    /// Donnée une fois la fenêtre faite.
    tray: OnceCell<Rc<Tray>>,
    leaving: Cell<bool>,
    system: Rc<System>,
    updates: Rc<Updates>,
    place: Arc<Place>,
    /// L'app s'ouvre encore : la question attend.
    uninstalls: Cell<bool>,
    /// Ce qui s'ouvre une fois l'app fermée.
    next: Rc<RefCell<Next>>,
    flap: Envelope,
    side: adw::Bin,
    middle: adw::Bin,
    choose: gtk::Label,
    banners: gtk::ScrolledWindow,
    unsaved: Banner,
    doubt: Banner,
    newer: Banner,
    /// La liste reste à côté de ce qui est ouvert.
    beside: Live<bool>,
    /// Les écrans ouverts, même recouverts : en revenant, on retrouve ce qu'on y a écrit.
    open: RefCell<Vec<(Page, View)>>,
    shown: RefCell<Option<Page>>,
    pending: Cell<bool>,
    /// Change quand on ferme la fenêtre, et quand on la rouvre.
    turn: Cell<u32>,
}

impl Shell {
    pub fn new(
        app: &adw::Application,
        session: &Shared,
        alerts: &Rc<Alerts>,
        system: &Rc<System>,
        updates: &Rc<Updates>,
        place: &Arc<Place>,
        next: Rc<RefCell<Next>>,
    ) -> Self {
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title(words::APP_NAME)
            .default_width(1000)
            .default_height(700)
            .width_request(360)
            .height_request(300)
            .build();

        let flap = Envelope::new();
        let top = gtk::Overlay::builder().child(&flap).build();
        let bar = gtk::CenterBox::builder().valign(gtk::Align::Start).height_request(36).build();
        bar.set_start_widget(Some(&gtk::WindowControls::new(gtk::PackType::Start)));
        bar.set_end_widget(Some(&gtk::WindowControls::new(gtk::PackType::End)));
        top.add_overlay(&gtk::WindowHandle::builder().child(&bar).build());

        let notice = parts::notice(&session.notice);
        let renewing = session.clone();
        let renew = button(words::ACCOUNT_RENEW_CODE, "link", move || {
            renewing.go(Screen::RenewCode);
        });
        let (unsaved, doubt) = (Banner::new(None), Banner::new(Some(renew)));
        let stack = column(0);
        let taking = updates.clone();
        let newer = Banner::new(Some(button("", "link", move || taking.take())));
        for one in [&notice, &unsaved, &doubt, &newer] {
            stack.append(&one.widget);
        }
        // En grandes lettres, les bandeaux ne doivent pas prendre tout l'écran.
        let banners = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .child(&adw::Clamp::builder().maximum_size(472).child(&stack).build())
            .build();

        let side = adw::Bin::builder().css_classes(["side"]).visible(false).build();
        let middle = adw::Bin::builder().hexpand(true).vexpand(true).build();
        let choose = text(words::CONVERSATIONS_CHOOSE, "soft");
        choose.set_halign(gtk::Align::Center);
        choose.set_hexpand(true);
        let under = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        under.append(&side);
        under.append(&choose);
        under.append(&middle);

        // Réduite d'un coup, la fenêtre prend d'abord sa nouvelle taille : l'écran s'y range après.
        let under = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::External)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .child(&under)
            .build();

        let all = column(0);
        all.append(&top);
        all.append(&banners);
        all.append(&under);
        window.set_content(Some(&all));

        let shell = Rc::new(Inside {
            window,
            session: session.clone(),
            alerts: alerts.clone(),
            tray: OnceCell::new(),
            leaving: Cell::default(),
            system: system.clone(),
            updates: updates.clone(),
            place: place.clone(),
            uninstalls: Cell::default(),
            next,
            flap,
            side,
            middle,
            choose,
            banners,
            unsaved,
            doubt,
            newer,
            beside: Live::default(),
            open: RefCell::default(),
            shown: RefCell::default(),
            pending: Cell::default(),
            turn: Cell::default(),
        });
        shell.follow();
        shell.stay_beside(app, system);
        shell.stay_new(app);
        shell.settle();
        Self(shell)
    }

    pub fn present(&self, token: Option<&str>) {
        self.0.present(token);
    }

    /// Demande s'il faut vraiment enlever l'app.
    pub fn uninstall(&self) {
        self.0.uninstall();
    }
}

impl Inside {
    /// `token` : ce que donne le bureau pour passer devant les autres fenêtres.
    fn present(self: &Rc<Self>, token: Option<&str>) {
        // Relancée pendant qu'elle finissait de se fermer, elle reste.
        self.turn.set(self.turn.get() + 1);
        self.leaving.set(false);
        if self.next.take().is_some() {
            self.updates.stayed();
        }
        if let Some(token) = token {
            self.window.set_startup_id(token);
        }
        self.window.present();
        self.stay();
    }

    /// Ce qui rouvre l'app ou la quitte quand sa fenêtre est fermée.
    fn stay_beside(self: &Rc<Self>, app: &adw::Application, system: &Rc<System>) {
        let acts = |act: fn(&Rc<Self>)| {
            let shell = Rc::downgrade(self);
            move || {
                if let Some(shell) = shell.upgrade() {
                    act(&shell);
                }
            }
        };
        let shell = Rc::downgrade(self);
        let tray = Tray::new(
            system.id(),
            move |token| {
                if let Some(shell) = shell.upgrade() {
                    shell.present(token.as_deref());
                }
            },
            acts(Self::quit),
        );
        let _ = self.tray.set(tray);

        let shell = Rc::downgrade(self);
        system.on_touch(move |conversation, token| {
            if let Some(shell) = shell.upgrade() {
                shell.alerts.clicked(conversation);
                shell.present(token.as_deref());
            }
        });

        let quit = gio::SimpleAction::new("quitter", None);
        let quitting = acts(Self::quit);
        quit.connect_activate(move |_, _| quitting());
        app.add_action(&quit);
        // La session se ferme.
        let quitting = acts(Self::quit);
        let ending = desktop::ending();
        glib::spawn_future_local(async move {
            while ending.recv().await.is_ok() {
                quitting();
            }
        });

        self.alerts.state.watch(self, |shell, _| shell.stay());
        self.session.stage.watch(self, |shell, stage| {
            shell.stay();
            if stage != Stage::Opening && shell.uninstalls.take() {
                shell.uninstall();
            }
        });
        self.stay();
    }

    /// L'app installée se met à jour, et peut s'en aller.
    fn stay_new(self: &Rc<Self>, app: &adw::Application) {
        if self.updates.place().is_none() {
            return;
        }
        let shell = Rc::downgrade(self);
        self.updates.on_ready(move |program| {
            if let Some(shell) = shell.upgrade() {
                // La personne l'a fermée : la nouvelle attendra la prochaine fois.
                if shell.leaving.get() {
                    shell.updates.stayed();
                    return;
                }
                // Cachée pendant ce temps, elle le reste.
                let with = (!shell.window.is_visible()).then_some(place::HIDDEN);
                shell.next.replace(Some((program, with)));
                shell.quit();
            }
        });
        self.updates.state.watch(self, |shell, _| shell.later());
        self.session.updating.watch(self, |shell, _| shell.later());
        parts::minutely(&self.updates, |updates| updates.look());

        let uninstall = gio::SimpleAction::new("desinstaller", None);
        let shell = Rc::downgrade(self);
        uninstall.connect_activate(move |_, _| {
            if let Some(shell) = shell.upgrade() {
                shell.uninstall();
            }
        });
        app.add_action(&uninstall);
    }

    fn uninstall(self: &Rc<Self>) {
        if self.session.stage.get() == Stage::Opening {
            self.uninstalls.set(true);
            return;
        }
        let place = self.place.clone();
        if !place.program().exists() {
            return;
        }
        let question = Question::new(&self.session, words::UNINSTALL_TITLE);
        question.inside.append(&text(words::UNINSTALL_TEXT, ""));
        let erase = gtk::CheckButton::builder().child(&text(words::UNINSTALL_ERASE, "")).build();
        erase.update_property(&[gtk::accessible::Property::Label(words::UNINSTALL_ERASE)]);
        question.inside.append(&spaced(erase.clone(), 16, 4));
        question.inside.append(&text(words::UNINSTALL_ERASE_HINT, "soft"));
        let no = question.leaves(words::CANCEL, "primary");
        let shell = self.clone();
        question.answer(Answer::new(words::UNINSTALL_ACTION, "danger", move || {
            let (shell, place, erases) = (shell.clone(), place.clone(), erase.is_active());
            async move {
                shell.alerts.forget()?;
                place.remove().map_err(|_| "storage")?;
                if erases {
                    shell.session.erase().await?;
                }
                theme::forget();
                shell.quit();
                Ok(())
            }
        }));
        question.present(&self.window, &no);
    }

    /// Jamais ouverte pour rien : cachée sans personne à prévenir, elle se montre.
    fn stay(self: &Rc<Self>) {
        if let Some(tray) = self.tray.get() {
            tray.show(self.alerts.is_wanted() && !self.leaving.get());
        }
        let is_opening = self.session.stage.get() == Stage::Opening;
        if self.window.is_visible() || self.leaving.get() || is_opening || self.alerts.is_wanted() {
            return;
        }
        let shell = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let Some(shell) = shell.upgrade() else { return };
            if !shell.leaving.get() && !shell.alerts.is_wanted() {
                shell.present(None);
            }
        });
    }

    fn hide(&self) {
        self.window.set_visible(false);
        self.session.watched.set(false);
    }

    /// Finit ce que l'app faisait, puis la ferme.
    fn quit(self: &Rc<Self>) {
        if self.leaving.replace(true) {
            return;
        }
        self.hide();
        self.stay();
        let turn = self.turn.get() + 1;
        self.turn.set(turn);
        let (shell, app) = (self.clone(), self.window.application());
        glib::spawn_future_local(async move {
            shell.session.finish().await;
            if shell.turn.get() == turn {
                shell.alerts.leave();
                shell.system.settled().await;
            }
            if shell.turn.get() != turn {
                return;
            }
            shell.session.close();
            if let Some(app) = app {
                app.quit();
            }
        });
    }

    /// Ce qui change l'écran, et les touches.
    fn follow(self: &Rc<Self>) {
        let session = &self.session;
        session.stage.watch(self, |shell, _| shell.later());
        session.screens.watch(self, |shell, _| shell.later());
        session.account.watch(self, |shell, account| {
            if account.is_none() {
                picture::forget();
            }
            shell.later();
        });
        session.invitation.watch(self, |shell, _| shell.later());
        session.conversations.watch(self, |shell, _| shell.later());
        session.accepting.watch(self, |shell, _| shell.later());
        session.notice.watch(self, |shell, _| shell.later());
        session.busy.watch(self, |shell, _| shell.later());

        let shell = Rc::downgrade(self);
        self.window.connect_realize(move |window| {
            let shell = shell.clone();
            if let Some(surface) = window.surface() {
                surface.connect_layout(move |_, _, _| {
                    if let Some(shell) = shell.upgrade() {
                        shell.later();
                    }
                });
            }
        });
        let session = self.session.clone();
        self.window.connect_is_active_notify(move |window| session.watched.set(window.is_active()));

        let keys = gtk::ShortcutController::new();
        for key in ["Escape", "<Alt>Left"] {
            let shell = Rc::downgrade(self);
            let back = gtk::CallbackAction::new(move |_, _| {
                if let Some(shell) = shell.upgrade() {
                    shell.back();
                }
                glib::Propagation::Stop
            });
            keys.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(key),
                Some(back),
            ));
        }
        self.window.add_controller(keys);
        // Le bouton « Précédent » de la souris.
        let mouse = gtk::GestureClick::builder().button(8).build();
        let shell = Rc::downgrade(self);
        mouse.connect_pressed(move |_, _, _, _| {
            if let Some(shell) = shell.upgrade() {
                shell.back();
            }
        });
        self.window.add_controller(mouse);

        if let Some(settings) = gtk::Settings::default() {
            let shell = Rc::downgrade(self);
            settings.connect_gtk_xft_dpi_notify(move |_| {
                if let Some(shell) = shell.upgrade() {
                    shell.later();
                }
            });
        }

        let shell = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            let Some(shell) = shell.upgrade() else { return glib::Propagation::Proceed };
            // Elle disparaît tout de suite, et finit derrière ce qu'elle faisait.
            if shell.alerts.stays() {
                shell.hide();
            } else {
                shell.quit();
            }
            glib::Propagation::Stop
        });
    }

    /// Revient en arrière, ou ferme la question ouverte.
    fn back(&self) {
        if let Some(question) = self.window.visible_dialog() {
            question.close();
        } else if matches!(*self.shown.borrow(), Some(Page::Screen(_))) {
            self.session.back();
        }
    }

    /// Une fois que tout a fini de changer.
    fn later(self: &Rc<Self>) {
        if self.pending.replace(true) {
            return;
        }
        let shell = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let Some(shell) = shell.upgrade() {
                shell.pending.set(false);
                shell.settle();
            }
        });
    }

    fn settle(&self) {
        let session = &self.session;
        let (stage, account) = (session.stage.get(), session.account.get());
        let screens = session.screens.get();
        let screen = screens.last().cloned().unwrap_or(Screen::Welcome);
        // Ce qui passe avant tout le reste.
        let first = match (&stage, account.as_ref().and_then(|one| one.unconfirmed_code.clone())) {
            (Stage::Ready, None) => None,
            (Stage::Ready, Some(code)) => Some(Page::Code(code)),
            (stage, _) => Some(Page::Stage(*stage)),
        };
        let width = self.window.width();
        let letters = gtk::Settings::default().map_or(-1, |all| all.gtk_xft_dpi());
        // Négatif : pas réglé.
        let letters = if letters > 0 { f64::from(letters) / DPI } else { 1. };
        let is_list = screen == Screen::Conversations;
        let beside = first.is_none()
            && f64::from(width) >= WIDE * letters
            && !matches!(screen, Screen::Viewer(_))
            && (is_list || screen.conversation().is_some());

        self.beside.set(beside);
        let list = Page::Screen(Screen::Conversations);
        let main = first.clone().unwrap_or_else(|| Page::Screen(screen.clone()));
        let list_shown = beside.then(|| self.view(&list)).flatten();
        let main_shown = if beside && is_list { None } else { self.view(&main) };

        self.side.set_size_request((width * 2 / 5).clamp(288, 384), -1);
        self.side.set_visible(beside);
        self.choose.set_visible(beside && is_list);
        self.middle.set_visible(!(beside && is_list));
        // Un écran ne peut pas être à deux endroits, même un instant.
        let places = [(&self.side, &list_shown), (&self.middle, &main_shown)];
        let places = places.map(|(bin, view)| (bin, view.as_ref().map(|(widget, _)| widget)));
        let moved = places.into_iter().filter(|(bin, now)| bin.child().as_ref() != *now);
        let moved: Vec<_> = moved.collect();
        moved.iter().for_each(|(bin, _)| bin.set_child(gtk::Widget::NONE));
        moved.iter().for_each(|(bin, now)| bin.set_child(*now));
        self.open.borrow_mut().retain(|(page, _)| {
            Some(page) == first.as_ref()
                || matches!(page, Page::Screen(one) if screens.contains(one))
                || (beside && *page == list)
        });

        let invitation = session.invitation.get();
        let mixed = session.busy.get()
            || session.accepting.get()
            || matches!(invitation, Some(Received::Opening));
        let owner = self.owner(&screen);
        let owner = owner.as_deref().unwrap_or(lining::EXAMPLE_ID);
        self.flap.show(owner, self.tall(&main, beside), mixed);
        self.banners.set_max_content_height((self.window.height() * 2 / 5).max(1));
        let unsaved = account.as_ref().is_some_and(|one| one.unsaved);
        self.unsaved.show(unsaved.then_some(words::UNSAVED));
        let calm = first.is_none() && matches!(screen, Screen::Conversations | Screen::Account);
        let doubt = calm && account.as_ref().is_some_and(|one| one.recovery_in_doubt);
        self.doubt.show(doubt.then_some(words::RECOVERY_IN_DOUBT));
        let is_told = self.tell_newer(&screen, first.is_none());
        self.banners.set_visible(session.notice.get().is_some() || unsaved || doubt || is_told);

        if self.shown.replace(Some(main.clone())).as_ref() != Some(&main)
            && let Some((_, enter)) = main_shown.or(list_shown)
        {
            // Le clavier suit, une fois l'écran dessiné.
            glib::idle_add_local_once(move || enter());
        }
    }

    fn view(&self, page: &Page) -> Option<(gtk::Widget, Rc<dyn Fn()>)> {
        let kept = self.open.borrow().iter().position(|(one, _)| one == page);
        if kept.is_none() {
            let made = self.make(page)?;
            self.open.borrow_mut().push((page.clone(), made));
        }
        let open = self.open.borrow();
        let (_, view) = open.iter().find(|(one, _)| one == page)?;
        Some((view.widget.clone(), view.enter.clone()))
    }

    fn make(&self, page: &Page) -> Option<View> {
        let session = &self.session;
        Some(match page {
            Page::Stage(Stage::Opening | Stage::Ready) => screens::opening(),
            Page::Stage(Stage::Failed(trouble)) => screens::unavailable(session, *trouble),
            Page::Screen(Screen::Welcome) => screens::welcome(session),
            Page::Code(code) => account::save_code(session, code),
            Page::Screen(Screen::SignUp) => account::sign_up(session),
            Page::Screen(Screen::Login) => account::login(session),
            Page::Screen(Screen::Arrival) => arrival::arrival(session),
            Page::Screen(Screen::Recover) => account::recover(session),
            Page::Screen(Screen::Account) => account::account(session, &self.alerts)?,
            Page::Screen(Screen::RenewCode) => account::renew_code(session),
            Page::Screen(Screen::DeleteAccount) => account::delete_account(session),
            Page::Screen(Screen::Conversations) => {
                friends::conversations(session, &self.alerts, &self.beside)
            }
            Page::Screen(Screen::AddFriend) => friends::add(session),
            Page::Screen(Screen::Invited) => friends::invited(session),
            Page::Screen(Screen::Friend(id)) => friends::card(session, id)?,
            Page::Screen(Screen::Viewer(shelf)) => viewer::viewer(session, shelf),
            Page::Screen(Screen::Scheduled(id)) => scheduled::scheduled(session, id)?,
            Page::Screen(Screen::Conversation(id)) => {
                conversation::conversation(session, id, &self.beside)?
            }
        })
    }

    /// L'enveloppe est celle de la personne dont parle l'écran.
    fn owner(&self, screen: &Screen) -> Option<String> {
        if let Some(id) = screen.conversation() {
            let all = self.session.conversations.get();
            return all.iter().find(|one| one.id == id).map(|one| one.friend.clone());
        }
        match (screen, self.session.invitation.get()) {
            (Screen::Invited, Some(Received::Open { from, .. })) => Some(from.id),
            _ => self.session.account.get().map(|account| account.id),
        }
    }

    /// Proposée là où l'on ne fait rien d'autre. En route, elle se voit partout : l'app va se
    /// fermer.
    fn tell_newer(&self, screen: &Screen, is_ready: bool) -> bool {
        let is_calm = matches!(screen, Screen::Welcome | Screen::Conversations | Screen::Account);
        let (told, link) = match self.updates.state.get() {
            State::Fetching => (Some(words::UPDATE_FETCHING), None),
            State::Installing => (Some(words::UPDATE_INSTALLING), None),
            State::Offered(error) if is_calm && is_ready => match error {
                None => (Some(words::UPDATE_OFFER), Some(words::UPDATE_TAKE)),
                Some(code) => (Some(words::update_failed(&code)), Some(words::RETRY)),
            },
            _ => (None, None),
        };
        self.newer.show(told);
        self.newer.link(link);
        let is_fetching = self.updates.state.get() == State::Fetching;
        self.newer.progress(is_fetching.then(|| self.session.updating.get()));
        told.is_some()
    }

    fn tall(&self, page: &Page, beside: bool) -> i32 {
        let height = self.window.height();
        // Pas encore à l'écran.
        let height = if height == 0 { self.window.default_height() } else { height };
        match page {
            _ if beside || height < SHORT => NARROW,
            Page::Screen(Screen::Conversation(_) | Screen::Viewer(_)) => NARROW,
            Page::Stage(_) | Page::Screen(Screen::Welcome | Screen::Invited) => {
                (height * 3 / 10).clamp(160, 272)
            }
            _ => 112,
        }
    }
}
