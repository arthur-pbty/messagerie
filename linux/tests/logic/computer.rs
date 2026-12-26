//! Un ordinateur neuf avec l'app, contre un serveur d'essai.

use std::{
    mem::ManuallyDrop,
    path::Path,
    rc::Rc,
    sync::LazyLock,
    time::{Duration, Instant},
};

use gtk::glib;
use messagerie_app::Account;
use messagerie_linux::{
    discussion::Discussion,
    session::{Received, Session, Stage},
    vault::Vault,
};
use tempfile::TempDir;
use tokio::runtime::Runtime;

pub use crate::support::PASSWORD;
use crate::support::Server;

static SERVERS: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().unwrap());

/// Comme l'app : tout se passe sur le fil de l'écran, dans l'ordre.
pub fn on_screen<R>(work: impl Future<Output = R>) -> R {
    // Jamais jetée, comme celle de l'app : le moteur peut encore y répondre après l'essai.
    let context = ManuallyDrop::new(glib::MainContext::new());
    context.with_thread_default(|| context.block_on(work)).unwrap()
}

pub async fn pause(time: Duration) {
    glib::timeout_future(time).await;
}

/// Ceux qui ont le même serveur.
pub struct World(Rc<Server>);

impl World {
    pub fn new() -> Self {
        Self(Rc::new(SERVERS.block_on(Server::start())))
    }

    pub fn computer(&self) -> Computer {
        let dir = TempDir::new().unwrap();
        let session = started(dir.path(), &self.0.url());
        Computer { server: self.0.clone(), dir, session }
    }
}

fn started(dir: &Path, server: &str) -> Rc<Session> {
    // Sans trousseau : celui de la personne n'est pas pour les essais.
    let vault = Vault::new(dir.to_owned(), None);
    let session = Session::new(dir.to_owned(), server, "PC d'essai", vault);
    session.set_active(true);
    session.open();
    session
}

pub struct Computer {
    /// Jeté, le serveur perdrait ses fichiers.
    server: Rc<Server>,
    pub dir: TempDir,
    pub session: Rc<Session>,
}

impl Computer {
    /// L'app est tuée, puis relancée.
    pub fn restart(&mut self) {
        self.session.close();
        self.session = started(self.dir.path(), &self.server.url());
    }

    pub async fn until(&self, what: &str, seen: impl Fn(&Session) -> bool) {
        self.find(what, |session| seen(session).then_some(())).await;
    }

    pub async fn find<T>(&self, what: &str, found: impl Fn(&Session) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(found) = found(&self.session) {
                return found;
            }
            let (stage, screens) = (self.session.stage.get(), self.session.screens.get());
            let (notice, sending) = (self.session.notice.get(), self.session.sending.get());
            assert!(
                Instant::now() < end,
                "jamais vu : {what}. À la place : {stage:?}, {screens:?}, {notice:?}, {sending:?}"
            );
            pause(Duration::from_millis(10)).await;
        }
    }

    pub async fn ready(&self) {
        self.until("prête", |session| session.stage.get() == Stage::Ready).await;
    }

    /// Crée un compte et confirme son code.
    pub async fn sign_up(&self, name: &str) -> Account {
        self.ready().await;
        let register = async |engine: std::sync::Arc<messagerie_app::Engine>| {
            engine.register(name.to_owned(), PASSWORD.to_owned()).await
        };
        self.session.attempt(register).await.unwrap();
        self.session.attempt(async |engine| engine.confirm_code().await).await.unwrap();
        self.find("le compte", |session| {
            session.account.get().filter(|account| account.unconfirmed_code.is_none())
        })
        .await
    }

    pub async fn invite(&self) -> String {
        self.session.attempt(async |engine| engine.invite().await).await.unwrap().secret
    }

    /// Devient ami avec `other`. Rend l'ID de leur discussion.
    pub async fn befriend(&self, other: &Computer) -> String {
        self.sign_up("Léa").await;
        let secret = self.invite().await;
        other.sign_up("Tom").await;
        other.session.open_link(&secret);
        other
            .until("l'invitation", |session| {
                matches!(session.invitation.get(), Some(Received::Open { .. }))
            })
            .await;
        other.session.accept(false);
        self.find("l'ami", |session| session.conversations.get().first().map(|one| one.id.clone()))
            .await
    }

    /// Attend que ce que montre la discussion convienne.
    pub async fn reads(
        &self,
        what: &str,
        discussion: &Discussion,
        seen: impl Fn(&[messagerie_linux::rows::Shown]) -> bool,
    ) {
        self.until(what, |_| seen(&discussion.messages.get())).await;
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        self.session.close();
    }
}
