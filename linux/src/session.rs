//! L'app ouverte : ce que les écrans montrent, et ce qu'ils demandent. Sur le fil de l'écran.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::{Rc, Weak},
    sync::Arc,
    time::{Duration, Instant},
};

use async_channel::Sender;
use gtk::glib;
use messagerie_app::{
    Account, CallAct, CallNow, Conversation, Engine, Failure, Invited, Listener, News, Opened,
    Outgoing, Page, Posted,
};
use tokio::sync::{Mutex, RwLock};

use crate::{
    discussion::{Answer, Discussion, Pages},
    live::Live,
    vault::{Refusal, Vault},
    words,
};

/// Le temps qu'on montre « Écrit… » sans nouveau signe de l'ami.
const TYPING_SHOWN: Duration = Duration::from_secs(6);
/// Moins que ce temps : tant qu'on écrit, l'ami le voit sans interruption.
const TOLD_EVERY: Duration = Duration::from_secs(4);
/// Un message commencé est gardé sans attendre la fermeture : l'ordinateur peut s'éteindre.
const DRAFT_KEPT_AFTER: Duration = Duration::from_secs(1);
/// Fermée, l'app ne reste pas plus longtemps à finir ce qu'elle faisait.
const LONGEST_FINISH: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Opening,
    Ready,
    Failed(Trouble),
}

/// Pourquoi l'app ne s'ouvre pas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Le disque est plein, ou le trousseau fermé.
    Passing,
    /// L'app n'a pas pu lire ce que cet ordinateur garde.
    Unreadable,
    /// Plusieurs fois de suite : réessayer n'y changera rien.
    Stuck,
}

/// Un écran, et ce qu'il montre.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    Welcome,
    SignUp,
    Login,
    Recover,
    Invited,
    Conversations,
    AddFriend,
    Account,
    RenewCode,
    DeleteAccount,
    /// Ceux qui n'existent qu'avec cette discussion.
    Conversation(String),
    Friend(String),
}

impl Screen {
    pub fn conversation(&self) -> Option<&str> {
        match self {
            Self::Conversation(id) | Self::Friend(id) => Some(id),
            _ => None,
        }
    }
}

/// Un lien d'ami reçu.
#[derive(Clone, Debug, PartialEq)]
pub enum Received {
    Opening,
    /// `error` : ce qui a empêché de l'accepter.
    Open {
        from: Invited,
        error: Option<String>,
    },
    Failed {
        secret: String,
        error: String,
    },
}

/// Un message commencé.
#[derive(Default)]
pub struct Writing {
    pub text: Live<String>,
}

impl Writing {
    /// Un message qui n'est pas parti rend son texte, devant la suite.
    pub fn give_back(&self, written: &str) {
        let since = self.text.get();
        let whole =
            if since.is_empty() { written.to_owned() } else { format!("{written}\n{since}") };
        self.text.set(whole);
    }
}

pub struct Session {
    dir: PathBuf,
    server: String,
    /// Le nom de cet ordinateur, montré dans « Tes appareils ».
    device: String,
    vault: Vault,
    pub stage: Live<Stage>,
    pub account: Live<Option<Account>>,
    pub conversations: Live<Rc<Vec<Conversation>>>,
    /// `false` : la liste des amis n'est pas encore connue.
    pub known: Live<bool>,
    pub online: Live<bool>,
    /// Les discussions où l'ami est en train d'écrire.
    pub typing: Live<Vec<String>>,
    pub invitation: Live<Option<Received>>,
    pub accepting: Live<bool>,
    /// Une phrase à montrer en haut de l'écran, une fois.
    pub notice: Live<Option<String>>,
    /// Un formulaire attend sa réponse.
    pub busy: Live<bool>,
    /// Les écrans ouverts, le dernier au-dessus. Le premier dépend du compte.
    pub screens: Live<Vec<Screen>>,
    /// Ce qui est commencé, par discussion.
    drafts: RefCell<HashMap<String, Rc<Writing>>>,
    /// Ceux que le moteur n'a pas encore gardés.
    unsaved: RefCell<HashSet<String>>,
    /// Leur enregistrement est déjà prévu.
    planned: Cell<bool>,
    /// Un enregistrement à la fois : le dernier doit gagner.
    drafting: Mutex<()>,
    /// Tenu par ce que la fermeture ne doit pas couper.
    saving: Arc<RwLock<()>>,
    /// Les discussions ouvertes, à prévenir de ce qui arrive.
    ears: RefCell<Vec<Weak<Discussion>>>,
    /// Le dernier signe de chaque ami, pour ne pas effacer le suivant.
    signs: RefCell<HashMap<String, usize>>,
    told: RefCell<HashMap<String, Instant>>,
    engine: RefCell<Option<Arc<Engine>>>,
    active: Cell<bool>,
    /// La fenêtre est devant : ce qu'elle montre est lu.
    pub watched: Live<bool>,
    departing: Cell<bool>,
    /// Un lien ouvert avant que l'app soit prête.
    linked: RefCell<Option<String>>,
}

/// Répond tout de suite au moteur. L'écran, lui, écoute dans l'ordre.
struct Listening(Sender<News>);

impl Listener for Listening {
    fn news(&self, news: News) {
        // Fermée, l'app n'écoute plus.
        let _ = self.0.try_send(news);
    }

    fn leaving(&self, _: Vec<Outgoing>, _: Option<Posted>) {}

    fn progress(&self, _: String, _: f32) {}

    fn call(&self, _: Option<CallNow>) {}

    fn act(&self, _: CallAct) {}
}

impl Session {
    pub fn new(dir: PathBuf, server: &str, device: &str, vault: Vault) -> Rc<Self> {
        Rc::new(Self {
            dir,
            server: server.to_owned(),
            device: device.to_owned(),
            vault,
            stage: Live::new(Stage::Opening),
            account: Live::default(),
            conversations: Live::default(),
            known: Live::default(),
            online: Live::new(true),
            typing: Live::default(),
            invitation: Live::default(),
            accepting: Live::default(),
            notice: Live::default(),
            busy: Live::default(),
            screens: Live::new(vec![Screen::Welcome]),
            drafts: RefCell::default(),
            unsaved: RefCell::default(),
            planned: Cell::default(),
            drafting: Mutex::default(),
            saving: Arc::default(),
            ears: RefCell::default(),
            signs: RefCell::default(),
            told: RefCell::default(),
            engine: RefCell::default(),
            active: Cell::default(),
            watched: Live::default(),
            departing: Cell::default(),
            linked: RefCell::default(),
        })
    }

    pub fn server(&self) -> &str {
        &self.server
    }

    pub fn open(self: &Rc<Self>) {
        let before = self.stage.get();
        self.stage.set(Stage::Opening);
        let session = self.clone();
        glib::spawn_future_local(async move {
            let Err(trouble) = session.start().await else { return };
            let again = matches!(before, Stage::Failed(Trouble::Unreadable | Trouble::Stuck));
            let stuck = again && trouble == Trouble::Unreadable;
            session.stage.set(Stage::Failed(if stuck { Trouble::Stuck } else { trouble }));
        });
    }

    async fn start(self: &Rc<Self>) -> Result<(), Trouble> {
        let key = self.vault.key().await.map_err(|refusal| match refusal {
            Refusal::Unreadable => Trouble::Unreadable,
            Refusal::Closed => Trouble::Passing,
        })?;
        let (sender, news) = async_channel::unbounded();
        self.listen(news);
        let dir = self.dir.to_string_lossy().into_owned();
        let (server, device) = (self.server.clone(), self.device.clone());
        let opened = Engine::open(dir, key.to_vec(), server, device, Arc::new(Listening(sender)));
        let engine = opened.await.map_err(|Failure::Refused { code }| match code.as_str() {
            "unreadable" => Trouble::Unreadable,
            _ => Trouble::Passing,
        })?;
        self.engine.replace(Some(engine.clone()));
        engine.set_active(self.active.get());
        let drafts = engine.drafts().await.map_err(|_| Trouble::Passing)?;
        for (id, text) in drafts {
            self.started(&id, text);
        }
        let kept = engine.pending_invitation().await;
        // Peut passer devant la nouvelle qui le dit.
        self.account.set(engine.account().await);
        self.invitation.set(kept.clone().map(|from| Received::Open { from, error: None }));
        if self.screens.get().first() != Some(&self.first_screen()) {
            self.home();
        }
        self.stage.set(Stage::Ready);
        self.forget_gone();
        let linked = self.linked.take();
        match (linked, kept) {
            (Some(secret), _) => self.open_link(&secret),
            (None, Some(kept)) => self.reopen(kept),
            (None, None) => {}
        }
        Ok(())
    }

    /// Entend le moteur jusqu'à ce qu'il se ferme.
    fn listen(self: &Rc<Self>, news: async_channel::Receiver<News>) {
        let session = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            while let Ok(news) = news.recv().await {
                let Some(session) = session.upgrade() else { break };
                session.heard(&news);
            }
        });
    }

    /// Efface ce que l'appareil garde, quand il n'arrive plus à le lire.
    pub async fn start_over(self: &Rc<Self>) -> Result<(), String> {
        self.vault.forget().await.map_err(|_| "storage".to_owned())?;
        self.open();
        Ok(())
    }

    /// À attendre avant `close` : finit un formulaire, un envoi, un message commencé.
    pub async fn finish(&self) {
        let all = async {
            self.keep_drafts().await;
            drop(self.saving.write().await);
            // Un envoi raté rend son texte.
            self.keep_drafts().await;
        };
        let _ = glib::future_with_timeout(LONGEST_FINISH, all).await;
    }

    pub fn close(&self) {
        self.engine.take();
    }

    pub fn set_active(&self, active: bool) {
        self.active.set(active);
        if let Some(engine) = &*self.engine.borrow() {
            engine.set_active(active);
        }
    }

    pub fn network_changed(&self) {
        if let Some(engine) = &*self.engine.borrow() {
            engine.network_changed();
        }
    }

    /// Une discussion à ouvrir. Elle entend ce qui arrive tant qu'elle existe.
    pub fn discuss(self: &Rc<Self>, id: &str) -> Rc<Discussion> {
        let pages = Kept { session: Rc::downgrade(self), id: id.to_owned() };
        let discussion = Discussion::new(id, pages);
        let mut ears = self.ears.borrow_mut();
        ears.retain(|one| one.strong_count() > 0);
        ears.push(Rc::downgrade(&discussion));
        discussion
    }

    fn heard(self: &Rc<Self>, news: &News) {
        let is_ready = self.stage.get() == Stage::Ready;
        // Une session fermée entend encore un instant.
        if is_ready && self.engine.borrow().is_none() {
            return;
        }
        self.known.set(news.known);
        let before = self.conversations.get();
        self.conversations.set(Rc::new(news.conversations.clone()));
        self.online.set(news.online);
        for id in &news.typing {
            self.show_typing(id);
        }
        // Ce qu'il écrivait est arrivé. Pendant une relecture, seule la liste le dit.
        for now in &news.conversations {
            let Some(last) = now.last.as_ref().filter(|last| !last.from_me) else { continue };
            let known =
                before.iter().find(|one| one.id == now.id).and_then(|one| one.last.as_ref());
            if known.is_none_or(|known| known.id != last.id) {
                self.hide_typing(&now.id);
            }
        }
        let before = self.account.get();
        self.account.set(news.account.clone());
        if is_ready {
            match (before, &news.account) {
                (None, Some(_)) => self.entered(),
                (Some(_), None) => self.gone(),
                _ => {}
            }
        }
        let ears: Vec<_> = self.ears.borrow().iter().filter_map(Weak::upgrade).collect();
        ears.iter().for_each(|one| one.heard(news));
        if is_ready {
            self.forget_gone();
        }
    }

    /// Ferme les écrans des discussions retirées, d'ici ou d'un autre appareil.
    fn forget_gone(&self) {
        if !self.known.get() && self.account.get().is_some() {
            return;
        }
        let all = self.conversations.get();
        let is_here = |id: &str| all.iter().any(|one| one.id == id);
        self.remove_screens(|screen| screen.conversation().is_some_and(|id| !is_here(id)));
        self.drafts.borrow_mut().retain(|id, _| is_here(id));
    }

    fn remove_screens(&self, which: impl Fn(&Screen) -> bool) {
        let mut screens = self.screens.get();
        screens.retain(|one| !which(one));
        self.screens.set(screens);
    }

    fn entered(self: &Rc<Self>) {
        self.home();
        if matches!(self.invitation.get(), Some(Received::Open { .. })) {
            self.push(Screen::Invited);
            self.accept(true);
        }
    }

    fn gone(&self) {
        self.drafts.take();
        self.unsaved.take();
        self.typing.set(Vec::new());
        self.told.take();
        self.home();
        if !self.departing.replace(false) {
            self.push(Screen::Login);
            self.notice.set(Some(words::ERROR_SESSION_REVOKED.to_owned()));
        }
    }

    fn first_screen(&self) -> Screen {
        if self.account.get().is_some() { Screen::Conversations } else { Screen::Welcome }
    }

    /// Ferme tout, sauf le premier écran.
    pub fn home(&self) {
        self.screens.set(vec![self.first_screen()]);
    }

    fn push(&self, screen: Screen) {
        let mut screens = self.screens.get();
        if screens.last() != Some(&screen) {
            screens.push(screen);
        }
        self.screens.set(screens);
    }

    pub fn go(&self, screen: Screen) {
        self.notice.set(None);
        self.push(screen);
    }

    pub fn back(&self) {
        self.notice.set(None);
        let mut screens = self.screens.get();
        if screens.len() > 1 {
            screens.pop();
        }
        self.screens.set(screens);
    }

    /// Ferme cet écran, s'il est encore devant : la personne est peut-être déjà revenue.
    pub fn leave(&self, screen: &Screen) {
        if self.screens.get().last() == Some(screen) {
            self.back();
        }
    }

    /// Une seule discussion à la fois : la précédente laisse sa place d'un coup.
    pub fn open_conversation(&self, id: &str) {
        self.notice.set(None);
        self.screens.set(vec![self.first_screen(), Screen::Conversation(id.to_owned())]);
    }

    /// Le message commencé dans cette discussion.
    pub fn draft(self: &Rc<Self>, id: &str) -> Rc<Writing> {
        let kept = self.drafts.borrow().get(id).cloned();
        kept.unwrap_or_else(|| self.started(id, String::new()))
    }

    fn started(self: &Rc<Self>, id: &str, text: String) -> Rc<Writing> {
        let writing = Rc::new(Writing { text: Live::new(text) });
        let of = id.to_owned();
        writing.text.watch(self, move |session, _| {
            session.unsaved.borrow_mut().insert(of.clone());
            if !session.planned.replace(true) {
                let session = session.clone();
                glib::spawn_future_local(async move {
                    glib::timeout_future(DRAFT_KEPT_AFTER).await;
                    session.planned.set(false);
                    session.keep_drafts().await;
                });
            }
        });
        self.drafts.borrow_mut().insert(id.to_owned(), writing.clone());
        writing
    }

    async fn keep_drafts(&self) {
        let _alone = self.drafting.lock().await;
        for id in self.unsaved.take() {
            let writing = self.drafts.borrow().get(&id).cloned();
            if let Some(writing) = writing {
                let text = writing.text.get();
                let of = id.clone();
                let kept = self.attempt(async |engine| engine.keep_draft(of, text).await).await;
                // Le disque est peut-être plein : à refaire à la prochaine frappe, ou en fermant.
                if kept.is_err() {
                    self.unsaved.borrow_mut().insert(id);
                }
            }
        }
    }

    /// Lance un travail que la fermeture de l'app attendra.
    pub fn run(self: &Rc<Self>, work: impl AsyncFnOnce(Rc<Self>) + 'static) {
        let (session, held) = (self.clone(), self.saving.clone().try_read_owned());
        glib::spawn_future_local(async move {
            work(session).await;
            drop(held);
        });
    }

    /// Demande quelque chose au moteur.
    pub async fn ask<T>(
        &self,
        work: impl AsyncFnOnce(Arc<Engine>) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let engine = self.engine.borrow().clone();
        let closed = || Failure::Refused { code: "server".to_owned() };
        work(engine.ok_or_else(closed)?).await
    }

    /// Demande quelque chose au moteur. Rend le code de l'erreur, s'il y en a une.
    pub async fn attempt<T>(
        &self,
        work: impl AsyncFnOnce(Arc<Engine>) -> Result<T, Failure>,
    ) -> Result<T, String> {
        self.ask(work).await.map_err(|Failure::Refused { code }| code)
    }

    /// Le compte va disparaître de cet appareil, et la personne l'a voulu. La réponse peut
    /// passer devant la nouvelle : c'est `gone` qui clôt un départ réussi.
    pub async fn leaving<T, E>(&self, work: impl Future<Output = Result<T, E>>) -> Result<T, E> {
        self.departing.set(true);
        let done = work.await;
        if done.is_err() {
            self.departing.set(false);
        }
        done
    }

    /// Un lien d'ami, collé ou ouvert depuis une autre app.
    pub fn open_link(self: &Rc<Self>, secret: &str) {
        if self.stage.get() != Stage::Ready {
            self.linked.replace(Some(secret.to_owned()));
            return;
        }
        self.invitation.set(Some(Received::Opening));
        // Déjà ouvert plus bas, il y serait deux fois.
        self.remove_screens(|screen| *screen == Screen::Invited);
        self.go(Screen::Invited);
        let (session, secret) = (self.clone(), secret.to_owned());
        glib::spawn_future_local(async move {
            let asked = secret.clone();
            match session.attempt(async |engine| engine.open_invitation(asked).await).await {
                Ok(Opened::Invited { from }) => {
                    session.invitation.set(Some(Received::Open { from, error: None }));
                }
                Ok(Opened::AlreadyFriends { conversation }) => {
                    session.close_invitation(Some(&conversation));
                    session.notice.set(Some(words::ERROR_ALREADY_FRIENDS.to_owned()));
                }
                Err(error) => session.invitation.set(Some(Received::Failed { secret, error })),
            }
        });
    }

    /// Au lancement, un lien gardé qui ne marche plus est oublié sans rien dire.
    fn reopen(self: &Rc<Self>, kept: Invited) {
        let (session, before) = (self.clone(), self.invitation.get());
        glib::spawn_future_local(async move {
            let opened = session.attempt(async |engine| engine.open_invitation(kept.secret).await);
            let opened = opened.await;
            // La personne a déjà répondu.
            if session.invitation.get() != before {
                return;
            }
            match opened {
                Ok(Opened::AlreadyFriends { conversation }) => {
                    session.close_invitation(Some(&conversation));
                }
                Ok(Opened::Invited { .. }) if session.screens.get().len() == 1 => {
                    session.go(Screen::Invited);
                }
                Err(error) if is_gone(&error) => session.refuse(),
                _ => {}
            }
        });
    }

    /// `joining` : la personne vient d'ouvrir son compte pour cela.
    pub fn accept(self: &Rc<Self>, joining: bool) {
        let Some(Received::Open { from, .. }) = self.invitation.get() else { return };
        if self.accepting.get() {
            return;
        }
        self.accepting.set(true);
        let session = self.clone();
        glib::spawn_future_local(async move {
            let accepted = session.attempt(async |engine| engine.accept_invitation().await).await;
            session.accepting.set(false);
            match accepted {
                Ok(conversation) => session.close_invitation(Some(&conversation)),
                Err(error) if joining && error == "expired_invitation" => {
                    session.close_invitation(None);
                    session.notice.set(Some(words::invited_too_late(&from.name)));
                }
                Err(error) if is_gone(&error) => {
                    let failed = Received::Failed { secret: from.secret, error };
                    session.invitation.set(Some(failed));
                }
                Err(error) => {
                    session.invitation.set(Some(Received::Open { from, error: Some(error) }));
                }
            }
        });
    }

    /// Le lien reste valable : il peut être rouvert plus tard.
    pub fn refuse(self: &Rc<Self>) {
        self.close_invitation(None);
        let session = self.clone();
        glib::spawn_future_local(async move {
            // Oublié au prochain lancement, sinon.
            let _ = session.attempt(async |engine| engine.forget_invitation().await).await;
        });
    }

    fn close_invitation(&self, conversation: Option<&str>) {
        self.invitation.set(None);
        // Ailleurs, la personne fait déjà autre chose.
        let here = self.screens.get().last() == Some(&Screen::Invited);
        match conversation.filter(|_| here) {
            Some(id) => self.open_conversation(id),
            None => self.remove_screens(|screen| *screen == Screen::Invited),
        }
    }

    /// À appeler à chaque touche.
    pub fn wrote(self: &Rc<Self>, id: &str) {
        if self.told.borrow().get(id).is_some_and(|at| at.elapsed() < TOLD_EVERY) {
            return;
        }
        self.told.borrow_mut().insert(id.to_owned(), Instant::now());
        let (session, id) = (self.clone(), id.to_owned());
        glib::spawn_future_local(async move {
            // L'ami ne le verra pas, c'est tout.
            let _ = session.attempt(async |engine| engine.typing(id).await).await;
        });
    }

    /// Le message est parti : la suite est un nouveau message.
    pub fn sent(&self, id: &str) {
        self.told.borrow_mut().remove(id);
    }

    fn show_typing(self: &Rc<Self>, id: &str) {
        let sign = {
            let mut signs = self.signs.borrow_mut();
            let last = signs.entry(id.to_owned()).or_default();
            *last += 1;
            *last
        };
        let mut typing = self.typing.get();
        if !typing.iter().any(|one| one == id) {
            typing.push(id.to_owned());
            self.typing.set(typing);
        }
        let (session, id) = (Rc::downgrade(self), id.to_owned());
        glib::spawn_future_local(async move {
            glib::timeout_future(TYPING_SHOWN).await;
            let Some(session) = session.upgrade() else { return };
            let is_last = session.signs.borrow().get(&id) == Some(&sign);
            if is_last {
                session.hide_typing(&id);
            }
        });
    }

    fn hide_typing(&self, id: &str) {
        let mut typing = self.typing.get();
        typing.retain(|one| one != id);
        self.typing.set(typing);
    }
}

/// Réessayer n'y changera rien.
pub fn is_gone(error: &str) -> bool {
    matches!(error, "expired_invitation" | "own_invitation")
}

/// Les messages d'une discussion, demandés au moteur.
struct Kept {
    session: Weak<Session>,
    id: String,
}

impl Kept {
    fn page(
        &self,
        work: impl AsyncFnOnce(Arc<Engine>, String) -> Result<Page, Failure> + 'static,
    ) -> Answer<Page> {
        let (session, id) = (self.session.upgrade(), self.id.clone());
        Box::pin(async move {
            let closed = || Failure::Refused { code: "server".to_owned() };
            session.ok_or_else(closed)?.ask(async |engine| work(engine, id).await).await
        })
    }
}

impl Pages for Kept {
    fn ask(&self, before: Option<i64>) -> Answer<Page> {
        self.page(async move |engine, id| engine.messages(id, before).await)
    }

    fn kept(&self) -> Answer<Page> {
        self.page(async |engine, id| engine.kept(id).await)
    }
}
