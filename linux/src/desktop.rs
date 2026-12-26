//! Le bureau autour de l'app : ses notifications, et ce qu'il lance à l'ouverture de la session.

use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashMap,
    io::{self, ErrorKind},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    thread,
    time::Duration,
};

use gtk::{
    gio::{self, DBusConnection},
    glib::{self, Variant, prelude::*},
};
use tokio::{
    runtime,
    signal::unix::{SignalKind, signal},
};

use crate::{
    alerts,
    live::Live,
    notices::{Board, Manner, Notice},
    place::Place,
    words,
};

const SERVICE: &str = "org.freedesktop.Notifications";
const PLACE: &str = "/org/freedesktop/Notifications";
/// En millisecondes.
const LONGEST_ANSWER: i32 = 5_000;
/// À l'ouverture de la session, le service peut mettre du temps à venir.
const LONGEST_SHOW: i32 = 60_000;
/// Pour retirer ce qui est affiché, avant de fermer l'app.
const LONGEST_LEAVE: Duration = Duration::from_secs(2);

enum Order {
    Show(Notice),
    Remove(String),
    /// Dit quand tout ce qui précède est fait.
    Tell(async_channel::Sender<()>),
}

/// Une notification confiée au bureau.
struct Placed {
    number: u32,
    /// `false` : elle a disparu toute seule. Le bureau peut encore la garder dans sa liste.
    is_shown: bool,
}

/// Une notification touchée : sa discussion, et de quoi passer devant les autres fenêtres.
type Touched = Box<dyn Fn(&str, Option<String>)>;

pub struct System {
    /// Le nom de l'app, pour le bureau.
    id: &'static str,
    program: Option<PathBuf>,
    place: Arc<Place>,
    /// Il y a un service pour montrer les notifications, ou le bureau sait en lancer un.
    pub is_there: Live<bool>,
    /// Le bureau sait le lancer quand il en faut un.
    can_start: Cell<bool>,
    /// Ce service est ouvert.
    pub is_open: Cell<bool>,
    /// Une à la fois : retirer une notification demande le numéro que rend son affichage.
    orders: async_channel::Sender<Order>,
    placed: RefCell<HashMap<String, Placed>>,
    /// Ce que le bureau n'a pas pu montrer, en attendant qu'il revienne.
    missed: RefCell<HashMap<String, Notice>>,
    /// La dernière fermée : certains bureaux le disent avant de dire qu'elle est touchée.
    closed: RefCell<Option<(u32, String)>>,
    /// Donné juste avant de dire quelle notification est touchée.
    token: RefCell<Option<String>>,
    touched: OnceCell<Touched>,
}

impl System {
    /// `program` : ce qui a lancé l'app.
    pub fn new(id: &'static str, program: Option<PathBuf>, place: Arc<Place>) -> Rc<Self> {
        let (orders, asked) = async_channel::unbounded();
        let system = Rc::new(Self {
            id,
            program,
            place,
            is_there: Live::default(),
            can_start: Cell::default(),
            is_open: Cell::default(),
            orders,
            placed: RefCell::default(),
            missed: RefCell::default(),
            closed: RefCell::default(),
            token: RefCell::default(),
            touched: OnceCell::new(),
        });
        let working = system.clone();
        glib::spawn_future_local(async move {
            // Sans bus, il n'y a pas de notifications.
            let Ok(bus) = gio::bus_get_future(gio::BusType::Session).await else { return };
            working.listen(&bus).await;
            while let Ok(order) = asked.recv().await {
                match order {
                    Order::Show(notice) => working.place(&bus, &notice).await,
                    Order::Remove(id) => working.withdraw(&bus, &id).await,
                    Order::Tell(done) => {
                        let _ = done.send(()).await;
                    }
                }
            }
        });
        system
    }

    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Attend que le bureau ait fait tout ce qu'on lui a demandé, mais pas longtemps.
    pub async fn settled(&self) {
        let (done, told) = async_channel::bounded(1);
        let _ = self.orders.try_send(Order::Tell(done));
        let _ = glib::future_with_timeout(LONGEST_LEAVE, told.recv()).await;
    }

    pub fn on_touch(&self, touched: impl Fn(&str, Option<String>) + 'static) {
        let _ = self.touched.set(Box::new(touched));
    }

    async fn listen(self: &Rc<Self>, bus: &DBusConnection) {
        let named = "org.freedesktop.DBus";
        let asked = bus.call_future(
            Some(named),
            "/org/freedesktop/DBus",
            named,
            "ListActivatableNames",
            None,
            None,
            gio::DBusCallFlags::NONE,
            LONGEST_ANSWER,
        );
        let all = asked.await.ok().and_then(|all| all.get::<(Vec<String>,)>());
        self.can_start.set(all.is_some_and(|(all,)| all.iter().any(|one| one == SERVICE)));
        self.is_there.set(self.can_start.get());

        let (came, went) = (Rc::downgrade(self), Rc::downgrade(self));
        // Aussi longtemps que l'app.
        let _ = gio::bus_watch_name_on_connection(
            bus,
            SERVICE,
            gio::BusNameWatcherFlags::NONE,
            move |_, _, _| {
                if let Some(system) = came.upgrade() {
                    system.is_open.set(true);
                    system.is_there.set(true);
                    for (_, notice) in system.missed.take() {
                        system.show(&notice);
                    }
                }
            },
            move |_, _| {
                if let Some(system) = went.upgrade() {
                    // Un autre aura ses propres numéros.
                    system.placed.take();
                    system.closed.take();
                    system.is_open.set(false);
                    system.is_there.set(system.can_start.get());
                }
            },
        );
        let system = Rc::downgrade(self);
        let told = bus.subscribe_to_signal(
            Some(SERVICE),
            Some(SERVICE),
            None,
            Some(PLACE),
            None,
            gio::DBusSignalFlags::NONE,
            move |signal| {
                if let Some(system) = system.upgrade() {
                    system.told(signal.signal_name, signal.parameters);
                }
            },
        );
        std::mem::forget(told);
    }

    fn told(&self, what: &str, given: &Variant) {
        match what {
            "ActivationToken" => {
                let token = given.get::<(u32, String)>().map(|(_, token)| token);
                self.token.replace(token);
            }
            "ActionInvoked" => {
                let Some((number, _)) = given.get::<(u32, String)>() else { return };
                let closed = self.closed.take().filter(|(one, _)| *one == number);
                let id = self.owner(number).or(closed.map(|(_, id)| id));
                let token = self.token.take();
                if let (Some(id), Some(touched)) = (id, self.touched.get()) {
                    touched(&id, token);
                }
            }
            "NotificationClosed" => {
                let Some((number, why)) = given.get::<(u32, u32)>() else { return };
                let Some(id) = self.owner(number) else { return };
                let mut placed = self.placed.borrow_mut();
                // 1 : son temps est passé. Sinon, la personne ou l'app l'a retirée.
                if why == 1 {
                    if let Some(one) = placed.get_mut(&id) {
                        one.is_shown = false;
                    }
                } else {
                    placed.remove(&id);
                    self.closed.replace(Some((number, id)));
                }
            }
            _ => {}
        }
    }

    fn owner(&self, number: u32) -> Option<String> {
        let placed = self.placed.borrow();
        placed.iter().find(|(_, one)| one.number == number).map(|(id, _)| id.clone())
    }

    async fn place(&self, bus: &DBusConnection, notice: &Notice) {
        if let Some(missed) = self.missed.borrow_mut().get_mut(&notice.id)
            && notice.how == Manner::Silent
        {
            *missed = Notice { how: missed.how, ..notice.clone() };
            return;
        }
        let known = self.placed.borrow().get(&notice.id).map(|one| (one.number, one.is_shown));
        let number = match known {
            Some((number, true)) => number,
            // Retirée, ou partie toute seule : un simple changement ne la fait pas revenir.
            _ if notice.how == Manner::Silent => return,
            Some(_) => {
                self.withdraw(bus, &notice.id).await;
                0
            }
            None => 0,
        };
        let is_quiet = notice.how != Manner::Loud;
        let mut hints = HashMap::from([
            ("desktop-entry", self.id.to_variant()),
            ("category", "im.received".to_variant()),
            // Ni pressée, ni négligeable.
            ("urgency", 1_u8.to_variant()),
            ("suppress-sound", is_quiet.to_variant()),
        ]);
        if !is_quiet {
            hints.insert("sound-name", "message-new-instant".to_variant());
        }
        let asked = (
            words::APP_NAME,
            number,
            self.id,
            notice.name.as_str(),
            notice.text.as_str(),
            vec!["default", words::OPEN],
            hints,
            // Le temps que veut le bureau.
            -1_i32,
        );
        let answer = self.ask(bus, "Notify", &asked.to_variant(), LONGEST_SHOW).await;
        if let Some((number,)) = answer.and_then(|answer| answer.get::<(u32,)>()) {
            let placed = Placed { number, is_shown: true };
            self.missed.borrow_mut().remove(&notice.id);
            self.placed.borrow_mut().insert(notice.id.clone(), placed);
        } else {
            self.missed.borrow_mut().insert(notice.id.clone(), notice.clone());
        }
    }

    async fn withdraw(&self, bus: &DBusConnection, id: &str) {
        self.missed.borrow_mut().remove(id);
        let placed = self.placed.borrow_mut().remove(id);
        if let Some(placed) = placed {
            self.ask(bus, "CloseNotification", &(placed.number,).to_variant(), LONGEST_ANSWER)
                .await;
        }
    }

    /// `None` : le bureau n'a pas voulu, ou n'a pas répondu.
    async fn ask(
        &self,
        bus: &DBusConnection,
        what: &str,
        given: &Variant,
        longest: i32,
    ) -> Option<Variant> {
        let flags = gio::DBusCallFlags::NONE;
        bus.call_future(Some(SERVICE), PLACE, SERVICE, what, Some(given), None, flags, longest)
            .await
            .ok()
    }
}

impl Board for System {
    fn show(&self, notice: &Notice) {
        let _ = self.orders.try_send(Order::Show(notice.clone()));
    }

    fn remove(&self, id: &str) {
        let _ = self.orders.try_send(Order::Remove(id.to_owned()));
    }
}

impl System {
    fn is_passing(&self) -> bool {
        self.program.as_ref().is_some_and(|one| self.place.is_downloaded(one))
    }

    /// L'app installée, ou celle-ci s'il n'y en a pas.
    fn lasting(&self) -> Option<PathBuf> {
        Some(self.place.program()).filter(|one| one.exists()).or_else(|| self.program.clone())
    }
}

impl alerts::Desktop for System {
    fn allows(&self) -> bool {
        // Le fichier d'une app pas installée peut disparaître : elle ne promet rien.
        self.is_there.get() && !self.is_passing()
    }

    fn open_with_session(&self, on: bool) -> io::Result<()> {
        let program = self.lasting().ok_or(ErrorKind::NotFound)?;
        self.place.open_with_session(&program, on)
    }

    fn keep_with_session(&self) {
        // Ce que le disque refuse ici sera redit au prochain lancement.
        if let Some(program) = self.lasting().filter(|one| !self.place.is_downloaded(one)) {
            let _ = self.place.keep_with_session(&program);
        }
    }
}

/// Dit quand le système demande à l'app de s'arrêter.
pub fn ending() -> async_channel::Receiver<()> {
    let (told, asked) = async_channel::bounded(1);
    // Un fil à lui : il ne fait qu'attendre.
    thread::spawn(move || {
        let waiting = runtime::Builder::new_current_thread().enable_io().build()?;
        waiting.block_on(async {
            let mut asked = signal(SignalKind::terminate())?;
            while asked.recv().await.is_some() && told.send(()).await.is_ok() {}
            io::Result::Ok(())
        })
    });
    asked
}
