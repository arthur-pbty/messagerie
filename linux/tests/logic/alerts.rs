//! « Me prévenir », contre un vrai serveur et un faux bureau.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    io,
    rc::Rc,
};

use messagerie_linux::{
    alerts::{Alerts, Desktop, State},
    notices::{Board, Notice},
    session::Screen,
    words,
};

use crate::{
    computer::{Computer, World, on_screen},
    support::draft,
};

/// Le bureau : ce qu'il affiche et ce qu'on lui a demandé.
struct FakeDesktop {
    shown: RefCell<HashMap<String, Notice>>,
    opens: Cell<bool>,
    allows: Cell<bool>,
    /// Le dossier ne se laisse pas écrire.
    locked: Cell<bool>,
}

impl FakeDesktop {
    fn new() -> Rc<Self> {
        Rc::new(Self {
            shown: RefCell::default(),
            opens: Cell::default(),
            allows: Cell::new(true),
            locked: Cell::default(),
        })
    }

    fn says(&self, id: &str) -> Option<String> {
        self.shown.borrow().get(id).map(|one| format!("{} : {}", one.name, one.text))
    }
}

impl Board for FakeDesktop {
    fn show(&self, notice: &Notice) {
        self.shown.borrow_mut().insert(notice.id.clone(), notice.clone());
    }

    fn remove(&self, id: &str) {
        self.shown.borrow_mut().remove(id);
    }
}

impl Desktop for FakeDesktop {
    fn allows(&self) -> bool {
        self.allows.get()
    }

    fn open_with_session(&self, on: bool) -> io::Result<()> {
        if self.locked.get() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.opens.set(on);
        Ok(())
    }

    fn keep_with_session(&self) {
        self.opens.set(true);
    }
}

fn start(one: &Computer, desktop: &Rc<FakeDesktop>) -> Rc<Alerts> {
    Alerts::new(one.dir.path(), &one.session, desktop.clone())
}

#[test]
fn it_is_offered_once() {
    on_screen(async {
        let (mut one, desktop) = (World::new().computer(), FakeDesktop::new());
        let alerts = start(&one, &desktop);
        one.ready().await;
        assert_eq!(alerts.state.get(), State::Silent);
        one.sign_up("Zoé").await;
        assert_eq!((alerts.state.get(), alerts.stays()), (State::Offered, false));

        alerts.turn_off().unwrap();
        assert_eq!((alerts.state.get(), alerts.stays()), (State::Off, false));
        assert!(!desktop.opens.get());
        assert_eq!(start(&one, &desktop).state.get(), State::Off);

        alerts.turn_on().unwrap();
        assert_eq!((alerts.state.get(), alerts.stays()), (State::On, true));
        assert!(desktop.opens.get());
        // L'app relancée s'en souvient, et le redit au bureau : elle a pu changer de dossier.
        one.restart();
        let after = FakeDesktop::new();
        let again = start(&one, &after);
        one.until("prévient encore", |_| again.state.get() == State::On && after.opens.get()).await;

        // Le compte parti, il n'y a plus personne à prévenir.
        let left = one.session.attempt(async |engine| engine.logout().await);
        one.session.leaving(left).await.unwrap();
        one.until("le départ", |session| session.account.get().is_none()).await;
        assert_eq!((again.state.get(), again.stays()), (State::Silent, false));
        assert!(!after.opens.get());
        one.sign_up("Zoé").await;
        assert_eq!(again.state.get(), State::Offered);
    });
}

#[test]
fn the_desktop_can_refuse() {
    on_screen(async {
        let (one, desktop) = (World::new().computer(), FakeDesktop::new());
        let alerts = start(&one, &desktop);
        one.sign_up("Zoé").await;
        desktop.locked.set(true);
        assert_eq!(alerts.turn_on().unwrap_err(), "storage");
        assert_eq!((alerts.state.get(), alerts.stays()), (State::Offered, false));

        desktop.locked.set(false);
        alerts.turn_on().unwrap();
        // Le service de notifications s'est arrêté.
        desktop.allows.set(false);
        alerts.refresh();
        assert_eq!((alerts.state.get(), alerts.stays()), (State::Silent, false));
    });
}

#[test]
fn a_message_shows_until_the_app_does() {
    on_screen(async {
        let world = World::new();
        let (lea, tom, desktop) = (world.computer(), world.computer(), FakeDesktop::new());
        let id = lea.befriend(&tom).await;
        let alerts = start(&lea, &desktop);
        alerts.turn_on().unwrap();
        let write = async |text: &str| {
            let (id, text) = (id.clone(), draft(text));
            tom.session.attempt(async |engine| engine.send(id, text).await).await.unwrap();
        };
        let unread = |count| {
            move |session: &messagerie_linux::session::Session| {
                session.conversations.get()[0].unread == count
            }
        };

        write("un").await;
        lea.until("la notification", |_| desktop.says(&id).is_some()).await;
        assert_eq!(desktop.says(&id).unwrap(), format!("Tom : {}", words::NEW_MESSAGE));
        lea.session.watched.set(true);
        assert_eq!(desktop.says(&id), None);

        // Devant l'app, rien ne s'affiche.
        write("deux").await;
        lea.until("le message", unread(2)).await;
        assert_eq!(desktop.says(&id), None);

        lea.session.watched.set(false);
        write("trois").await;
        let three = format!("Tom : {}", words::unread(3));
        lea.until("trois messages", |_| desktop.says(&id).as_ref() == Some(&three)).await;
        alerts.turn_off().unwrap();
        assert_eq!(desktop.says(&id), None);
        write("quatre").await;
        lea.until("le message", unread(4)).await;
        assert_eq!(desktop.says(&id), None);
    });
}

#[test]
fn a_notice_opens_its_conversation() {
    on_screen(async {
        let world = World::new();
        let (mut lea, tom, desktop) = (world.computer(), world.computer(), FakeDesktop::new());
        let id = lea.befriend(&tom).await;
        let alerts = start(&lea, &desktop);
        let top = |one: &Computer| one.session.screens.get().last().cloned().unwrap();
        lea.session.go(Screen::Account);
        alerts.clicked(&id);
        assert_eq!(top(&lea), Screen::Conversation(id.clone()));
        // L'ami n'est plus là.
        lea.session.go(Screen::Account);
        alerts.clicked("parti");
        assert_eq!(top(&lea), Screen::Account);

        // L'app était fermée : la discussion s'ouvre une fois prête.
        lea.restart();
        let again = start(&lea, &desktop);
        again.clicked(&id);
        lea.until("la discussion", |session| {
            session.screens.get().last() == Some(&Screen::Conversation(id.clone()))
        })
        .await;
    });
}
