//! « Me prévenir », le seul réglage : l'app reste ouverte une fois sa fenêtre fermée, et le
//! bureau annonce ce qui arrive quand la personne n'est pas devant.

use std::{
    cell::{Cell, RefCell},
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
};

use messagerie_app::{News, Posted};

use crate::{
    live::Live,
    notices::{Board, Notices},
    session::{Ear, Session, Stage},
};

/// Ce que le bureau fait pour prévenir.
pub trait Desktop: Board {
    /// Il sait montrer des notifications.
    fn allows(&self) -> bool;

    /// L'app a pu changer de dossier depuis : le bureau l'apprend, sans rien rallumer.
    fn keep_with_session(&self);

    /// Lance l'app, cachée, à chaque ouverture de la session.
    fn open_with_session(&self, on: bool) -> io::Result<()>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Rien à proposer : pas de compte, ou pas de notifications ici.
    #[default]
    Silent,
    /// Jamais demandé : à proposer sur l'accueil.
    Offered,
    Off,
    On,
}

pub struct Alerts {
    pub state: Live<State>,
    session: Rc<Session>,
    desktop: Rc<dyn Desktop>,
    notices: Notices,
    file: PathBuf,
    /// `None` : jamais répondu.
    answer: Cell<Option<bool>>,
    /// Depuis le lancement, le bureau sait ce qu'on attend de lui.
    retold: Cell<bool>,
    /// La discussion touchée avant que l'app soit prête.
    early: RefCell<Option<String>>,
}

impl Alerts {
    /// `dir` : où se garde la réponse.
    pub fn new(dir: &Path, session: &Rc<Session>, desktop: Rc<impl Desktop + 'static>) -> Rc<Self> {
        let file = dir.join("prevenir");
        // Illisible, c'est comme si on n'avait rien demandé.
        let answer = match fs::read_to_string(&file).as_deref() {
            Ok("oui") => Some(true),
            Ok("non") => Some(false),
            _ => None,
        };
        let alerts = Rc::new(Self {
            state: Live::default(),
            session: session.clone(),
            notices: Notices::new(desktop.clone()),
            desktop,
            file,
            answer: Cell::new(answer),
            retold: Cell::default(),
            early: RefCell::default(),
        });
        session.listens(&alerts);
        session.stage.watch(&alerts, |alerts, _| alerts.settle());
        session.account.watch(&alerts, |alerts, _| alerts.settle());
        session.known.watch(&alerts, |alerts, _| alerts.settle());
        session.watched.watch(&alerts, |alerts, watched| {
            if watched {
                alerts.notices.seen();
            }
            alerts.refresh();
        });
        alerts.settle();
        alerts
    }

    /// Fermer la fenêtre ne ferme pas l'app.
    pub fn stays(&self) -> bool {
        self.is_wanted() && self.desktop.allows()
    }

    /// L'app cachée a une raison de le rester, même si le bureau s'est arrêté un instant.
    pub fn is_wanted(&self) -> bool {
        let is_open = !matches!(self.session.stage.get(), Stage::Failed(_));
        self.answer.get() == Some(true) && is_open
    }

    /// L'erreur est un code.
    pub fn turn_on(&self) -> Result<(), String> {
        self.keep(Some(true))
    }

    pub fn turn_off(&self) -> Result<(), String> {
        self.keep(Some(false))
    }

    /// L'app s'en va de cet ordinateur : si elle revient, elle redemandera.
    pub fn forget(&self) -> Result<(), String> {
        match self.answer.get() {
            None => Ok(()),
            Some(_) => self.keep(None),
        }
    }

    /// L'app se ferme : plus personne n'ouvrirait ses notifications.
    pub fn leave(&self) {
        self.notices.seen();
    }

    /// Le bureau a pu changer.
    pub fn refresh(&self) {
        let state = if self.session.account.get().is_none() || !self.desktop.allows() {
            State::Silent
        } else {
            match self.answer.get() {
                None => State::Offered,
                Some(false) => State::Off,
                Some(true) => State::On,
            }
        };
        self.state.set(state);
    }

    fn keep(&self, answer: Option<bool>) -> Result<(), String> {
        let kept =
            self.desktop.open_with_session(answer == Some(true)).and_then(|()| match answer {
                Some(yes) => fs::write(&self.file, if yes { "oui" } else { "non" }),
                None => fs::remove_file(&self.file),
            });
        kept.map_err(|_| "storage")?;
        self.answer.set(answer);
        if answer != Some(true) {
            self.notices.seen();
        }
        self.refresh();
        Ok(())
    }

    fn settle(&self) {
        if self.session.stage.get() != Stage::Ready {
            self.refresh();
            return;
        }
        let has_account = self.session.account.get().is_some();
        // Ce que le disque refuse ici sera redit au prochain lancement.
        if !has_account {
            self.notices.forget();
            // Ce choix était celui du compte parti.
            if self.answer.get().is_some() {
                let _ = self.keep(None);
            }
        } else if self.answer.get() == Some(true) && !self.retold.get() {
            // L'app a pu changer de dossier depuis.
            self.desktop.keep_with_session();
        }
        self.retold.set(true);
        self.refresh();
        if self.is_ready()
            && let Some(touched) = self.early.take()
        {
            self.clicked(&touched);
        }
    }

    /// Les discussions du compte sont connues, ou il n'y en a pas.
    fn is_ready(&self) -> bool {
        self.session.stage.get() == Stage::Ready
            && (self.session.account.get().is_none() || self.session.known.get())
    }

    /// Une notification touchée : sa discussion s'ouvre, dès que l'app est prête.
    pub fn clicked(&self, conversation: &str) {
        if !self.is_ready() {
            self.early.replace(Some(conversation.to_owned()));
            return;
        }
        // L'ami n'est peut-être plus là.
        if self.session.conversations.get().iter().any(|one| one.id == conversation) {
            self.session.open_conversation(conversation);
        }
    }
}

impl Ear for Alerts {
    fn heard(&self, news: &News) {
        let is_away = !self.session.watched.get();
        self.notices.heard(news, self.is_wanted() && is_away);
    }

    fn posted(&self, _: &Posted) {}
}
