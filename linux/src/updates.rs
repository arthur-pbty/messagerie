//! La nouvelle version de l'app. Le site l'annonce et Arthur l'a signée : c'est le moteur qui
//! le vérifie. Rien ne se télécharge sans que la personne le demande.

use std::{
    cell::{Cell, OnceCell, RefCell},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use gtk::{gio, glib};
use messagerie_app::Update;

use crate::{
    live::Live,
    place::Place,
    session::{Session, Stage},
};

/// Au démarrage, le réseau manque parfois : on redemande souvent, c'est une petite page.
const BETWEEN: Duration = Duration::from_secs(3_600);

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    None,
    /// Avec pourquoi la dernière fois n'a pas marché.
    Offered(Option<String>),
    Fetching,
    /// L'app va se fermer et se rouvrir.
    Installing,
}

/// Ferme l'app, puis ouvre ce programme.
type Reopen = Box<dyn Fn(PathBuf)>;

pub struct Updates {
    pub state: Live<State>,
    session: Rc<Session>,
    /// `None` : l'app n'est pas à sa place. Elle ne se remplace pas elle-même.
    place: Option<Arc<Place>>,
    installed: u32,
    /// La clé publique d'Arthur.
    key: Vec<u8>,
    found: RefCell<Option<Arc<Update>>>,
    looked: Cell<Option<Instant>>,
    reopen: OnceCell<Reopen>,
}

impl Updates {
    pub fn new(
        session: &Rc<Session>,
        place: Option<Arc<Place>>,
        installed: u32,
        key: Vec<u8>,
    ) -> Rc<Self> {
        let updates = Rc::new(Self {
            state: Live::default(),
            session: session.clone(),
            place,
            installed,
            key,
            found: RefCell::default(),
            looked: Cell::default(),
            reopen: OnceCell::new(),
        });
        session.stage.watch(&updates, |updates, _| updates.look());
        updates
    }

    /// L'app est installée, à sa place.
    pub fn place(&self) -> Option<&Arc<Place>> {
        self.place.as_ref()
    }

    pub fn on_ready(&self, reopen: impl Fn(PathBuf) + 'static) {
        let _ = self.reopen.set(Box::new(reopen));
    }

    /// À appeler souvent : ne demande au site que de temps en temps.
    pub fn look(self: &Rc<Self>) {
        let is_busy = matches!(self.state.get(), State::Fetching | State::Installing);
        let is_recent = self.looked.get().is_some_and(|last| last.elapsed() < BETWEEN);
        if self.place.is_none() || is_busy || is_recent || self.session.stage.get() != Stage::Ready
        {
            return;
        }
        self.looked.set(Some(Instant::now()));
        let updates = self.clone();
        glib::spawn_future_local(async move {
            updates.ask().await;
        });
    }

    async fn ask(&self) {
        let (installed, key) = (self.installed, self.key.clone());
        let asked = async move |engine: Arc<messagerie_app::Engine>| {
            Ok(engine.update(installed, key).await)
        };
        // Sans réponse, ce qu'on a trouvé avant reste bon.
        let Ok(Some(newer)) = self.session.attempt(asked).await else { return };
        self.found.replace(Some(newer));
        if self.state.get() == State::None {
            self.state.set(State::Offered(None));
        }
    }

    /// Télécharge la nouvelle version, et l'installe.
    pub fn take(self: &Rc<Self>) {
        if !matches!(self.state.get(), State::Offered(_)) {
            return;
        }
        self.session.updating.set(0.);
        self.state.set(State::Fetching);
        let updates = self.clone();
        glib::spawn_future_local(async move {
            if let Err(code) = updates.replace().await {
                updates.state.set(State::Offered(Some(code)));
            }
        });
    }

    async fn replace(&self) -> Result<(), String> {
        // Une autre a pu sortir depuis : le fichier du site ne serait plus celui annoncé.
        self.ask().await;
        let found = self.found.borrow().clone();
        let (Some(found), Some(place)) = (found, self.place.clone()) else { return Ok(()) };
        let (version, to) = (found.version(), place.newer().to_string_lossy().into_owned());
        self.session.attempt(async move |engine| engine.fetch_update(found, to).await).await?;
        self.state.set(State::Installing);
        let program = place.program();
        let done = gio::spawn_blocking(move || place.replace(version)).await;
        match done {
            Ok(Ok(())) => {}
            Ok(Err(error)) if error.kind() == std::io::ErrorKind::Unsupported => {
                return Err("system".to_owned());
            }
            _ => return Err("storage".to_owned()),
        }
        if let Some(reopen) = self.reopen.get() {
            reopen(program);
        }
        Ok(())
    }

    /// L'app est restée ouverte : la nouvelle attendra la prochaine fois.
    pub fn stayed(&self) {
        if self.state.get() == State::Installing {
            self.state.set(State::None);
        }
    }
}
