//! Le moteur : un seul travail à la fois, et une boucle qui suit le serveur.

use std::{
    collections::BTreeSet,
    future::Future,
    path::Path,
    sync::{
        Arc, LazyLock, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use messagerie_core::{CallSignal, Client, Draft, Error, RecoveryCode, Update};
use messagerie_proto::{ConversationId, MessageId};
use tokio::{
    pin,
    runtime::{Builder, Runtime},
    sync::MutexGuard,
    time::sleep,
};
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

use crate::{
    Account, Conversation, Device, Disk, Failure, Invitation, Invited, Message, News, Opened, Page,
    Told, ToldChange,
    cutter::Cutter,
    http::{Http, Pool},
};

/// Une demande plus longue ne retient plus ce qui se fait sans réseau.
const PATIENCE: Duration = Duration::from_millis(300);
/// Après chaque échec, de plus en plus tard.
const RETRIES: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(30),
];

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    let mut builder = Builder::new_multi_thread();
    // Argon2 occupe un fil entier pendant une connexion : il en faut un autre.
    builder.worker_threads(2).thread_name("moteur").enable_all();
    builder.build().expect("le système refuse deux fils d'exécution")
});

/// L'écran. Appelé depuis un fil du moteur, qui attend : répondre tout de suite.
#[uniffi::export(with_foreign)]
pub trait Listener: Send + Sync {
    fn news(&self, news: News);
}

type Core = Client<Http, Disk>;

/// Un seul par compte et par appareil.
#[derive(uniffi::Object)]
pub struct Engine(Arc<Inside>);

struct Inside {
    core: tokio::sync::Mutex<Core>,
    cutter: Arc<Cutter>,
    pool: Arc<Pool>,
    device_name: String,
    listener: Arc<dyn Listener>,
    online: AtomicBool,
    /// L'app est à l'écran.
    active: AtomicBool,
    /// L'attente en cours : d'une nouveauté, d'un compte, ou du prochain essai.
    pause: Mutex<CancellationToken>,
    closed: CancellationToken,
    /// Ce que l'écran montre déjà.
    published: Mutex<Option<News>>,
}

/// Refait ce travail tant qu'il a été coupé, après ce qui attendait.
macro_rules! repeat {
    ($inside:expr, $core:ident => $work:expr) => {{
        let inside: &Inside = $inside;
        loop {
            let mut $core = inside.core.lock().await;
            inside.cutter.allow();
            let done = $work.await;
            let cut = inside.cutter.forbid();
            if cut && matches!(done, Err(Error::Network)) {
                continue;
            }
            break inside.answer(&$core, done);
        }
    }};
}

/// Ce que le noyau fait une seule fois : le refaire donnerait autre chose.
macro_rules! once {
    ($inside:expr, $core:ident => $work:expr) => {{
        let inside: &Inside = $inside;
        let mut $core = inside.core.lock().await;
        let done = $work.await;
        inside.answer(&$core, done)
    }};
}

/// Ce qui se passe du réseau n'a pas à l'attendre : un message pas encore enregistré
/// est perdu si l'app se ferme.
macro_rules! soon {
    ($inside:expr, $core:ident => $work:expr) => {{
        let inside: &Inside = $inside;
        let mut $core = inside.soon().await;
        let done = $work.await;
        inside.answer(&$core, done)
    }};
}

#[uniffi::export]
impl Engine {
    /// `key` fait 32 octets. `server` est comme `https://messagerie.example`.
    #[uniffi::constructor]
    pub async fn open(
        dir: String,
        key: Vec<u8>,
        server: String,
        device_name: String,
        listener: Arc<dyn Listener>,
    ) -> Result<Arc<Self>, Failure> {
        let key = Zeroizing::new(key);
        let work = async move {
            let key = key.as_slice().try_into().map_err(|_| Error::Storage)?;
            let disk =
                Disk::open(&Path::new(&dir).join("messagerie.db"), key).map_err(Error::from)?;
            let (pool, cutter) = (Arc::new(Pool::new(server)), Arc::<Cutter>::default());
            let http = Http { pool: pool.clone(), cutter: Some(cutter.clone()) };
            let inside = Arc::new(Inside {
                core: tokio::sync::Mutex::new(Client::open(http, disk).await?),
                cutter,
                pool,
                device_name,
                listener,
                online: AtomicBool::new(true),
                active: AtomicBool::new(false),
                pause: Mutex::default(),
                closed: CancellationToken::new(),
                published: Mutex::default(),
            });
            inside.publish(&*inside.core.lock().await, None, Vec::new());
            RUNTIME.spawn(follow(inside.clone()));
            Ok(Arc::new(Self(inside)))
        };
        finish(work).await
    }

    /// L'app est à l'écran, ou non. En arrière-plan, le moteur finit ce qui est en
    /// cours, puis ne demande plus rien.
    pub fn set_active(&self, active: bool) {
        if self.0.active.swap(active, Ordering::SeqCst) != active {
            // Après une veille, les vieilles connexions sont mortes sans le dire.
            if active {
                self.0.pool.renew();
            }
            self.0.hurry();
        }
    }

    /// Le téléphone est passé du Wi-Fi à la 4G, ou retrouve le réseau.
    pub fn network_changed(&self) {
        self.0.pool.renew();
        self.0.hurry();
    }

    pub async fn account(&self) -> Option<Account> {
        let inside = self.0.clone();
        let work = async move { Ok(account(&*inside.soon().await)) };
        finish(work).await.ok().flatten()
    }

    pub async fn register(&self, name: String, password: String) -> Result<Account, Failure> {
        let (inside, password) = (self.0.clone(), Zeroizing::new(password));
        finish(async move {
            once!(&inside, core => core.register(&name, &password, &inside.device_name))?;
            inside.connected().await
        })
        .await
    }

    /// Efface le code de secours de l'appareil, une fois noté.
    pub async fn confirm_code(&self) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            soon!(&inside, core => async {
                core.confirm_code().await;
                Ok(())
            })
        })
        .await
    }

    pub async fn login(&self, id: String, password: String) -> Result<Account, Failure> {
        let (inside, password) = (self.0.clone(), Zeroizing::new(password));
        finish(async move {
            once!(&inside, core => core.login(&id, &password, &inside.device_name))?;
            inside.connected().await
        })
        .await
    }

    pub async fn recover(
        &self,
        id: String,
        code: String,
        new_password: String,
    ) -> Result<Account, Failure> {
        let inside = self.0.clone();
        let (code, password) = (Zeroizing::new(code), Zeroizing::new(new_password));
        finish(async move {
            once!(&inside, core => core.recover(&id, &code, &password, &inside.device_name))?;
            inside.connected().await
        })
        .await
    }

    pub async fn devices(&self) -> Result<Vec<Device>, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let devices = repeat!(&inside, core => core.devices())?;
            Ok(devices.into_iter().map(Device::from).collect())
        })
        .await
    }

    pub async fn disconnect(&self, id: String) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move { once!(&inside, core => core.disconnect(&id)) }).await
    }

    pub async fn logout(&self) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move { once!(&inside, core => core.logout()) }).await
    }

    pub async fn delete_account(&self, password: String) -> Result<(), Failure> {
        let (inside, password) = (self.0.clone(), Zeroizing::new(password));
        finish(async move { once!(&inside, core => core.delete_account(&password)) }).await
    }

    /// Le nouveau code est dans `unconfirmed_code`.
    pub async fn renew_recovery_code(&self, password: String) -> Result<Account, Failure> {
        let (inside, password) = (self.0.clone(), Zeroizing::new(password));
        finish(async move {
            once!(&inside, core => core.renew_recovery_code(&password))?;
            inside.connected().await
        })
        .await
    }

    pub async fn invite(&self) -> Result<Invitation, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let messagerie_core::Invitation { secret, expires_in } =
                once!(&inside, core => core.invite())?;
            Ok(Invitation { secret, expires_in })
        })
        .await
    }

    pub async fn open_invitation(&self, secret: String) -> Result<Opened, Failure> {
        let inside = self.0.clone();
        finish(async move {
            match once!(&inside, core => core.open_invitation(&secret)) {
                Ok(from) => Ok(Opened::Invited { from: Invited::new(&from) }),
                Err(Error::AlreadyFriends(id)) => {
                    Ok(Opened::AlreadyFriends { conversation: id.to_string() })
                }
                Err(error) => Err(error),
            }
        })
        .await
    }

    pub async fn pending_invitation(&self) -> Option<Invited> {
        let inside = self.0.clone();
        let work =
            async move { Ok(inside.soon().await.pending_invitation().as_ref().map(Invited::new)) };
        finish(work).await.ok().flatten()
    }

    pub async fn forget_invitation(&self) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            soon!(&inside, core => async {
                core.forget_invitation().await;
                Ok(())
            })
        })
        .await
    }

    /// Rend l'ID de la discussion.
    pub async fn accept_invitation(&self) -> Result<String, Failure> {
        let inside = self.0.clone();
        finish(async move { Ok(once!(&inside, core => core.accept_invitation())?.to_string()) })
            .await
    }

    pub async fn set_nickname(&self, id: String, nickname: Option<String>) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            repeat!(&inside, core => core.set_nickname(&id, nickname.as_deref()))
        })
        .await
    }

    pub async fn remove_friend(&self, id: String) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            once!(&inside, core => core.remove_friend(&id))
        })
        .await
    }

    /// Répond dès que le message est enregistré ici. Il part ensuite tout seul.
    pub async fn send(
        &self,
        id: String,
        text: String,
        reply_to: Option<String>,
    ) -> Result<Message, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            let reply_to = reply_to.as_deref().map(message).transpose()?;
            let draft = Draft { text, reply_to, ..Draft::default() };
            let sent = soon!(&inside, core => core.compose(&id, draft))?;
            inside.hurry();
            Ok(Message::from(&sent))
        })
        .await
    }

    /// La dernière page, ou celle qui précède `before`, un `seq`.
    pub async fn messages(&self, id: String, before: Option<i64>) -> Result<Page, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            let before = before.and_then(|seq| u64::try_from(seq).ok());
            let page = repeat!(&inside, core => core.messages(&id, before))?;
            Ok(Page {
                messages: page.messages.iter().map(Message::from).collect(),
                more: page.more,
            })
        })
        .await
    }

    /// Les derniers messages gardés sur l'appareil, tout de suite. `messages` donne
    /// ensuite la vraie page.
    pub async fn kept(&self, id: String) -> Result<Page, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            let page = soon!(&inside, core => core.kept(&id))?;
            Ok(Page { messages: page.messages.iter().map(Message::from).collect(), more: false })
        })
        .await
    }

    pub async fn mark_read(&self, id: String) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            repeat!(&inside, core => core.mark_read(&id))
        })
        .await
    }

    /// Efface un message qui ne partira pas.
    pub async fn discard(&self, id: String, refused: String) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let (id, refused) = (conversation(&id)?, message(&refused)?);
            soon!(&inside, core => core.discard(&id, &refused))
        })
        .await
    }

    /// Dit à l'ami que nous écrivons. Vaut quelques secondes, et se perd sans bruit.
    pub async fn typing(&self, id: String) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            if inside.online.load(Ordering::SeqCst) {
                let mut core = inside.core.lock().await;
                inside.cutter.allow();
                let _ = core.typing(&id).await;
                inside.cutter.forbid();
            }
            Ok(())
        })
        .await
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.0.closed.cancel();
    }
}

/// Va toujours au bout, même si l'écran qui attendait la réponse a disparu : arrêté en
/// plein travail, le noyau ne saurait plus où il en est.
async fn finish<R: Send + 'static>(
    work: impl Future<Output = Result<R, Error>> + Send + 'static,
) -> Result<R, Failure> {
    let done = RUNTIME.spawn(work).await;
    done.unwrap_or(Err(Error::Server)).map_err(Failure::from)
}

impl Inside {
    /// Prend la main sans attendre le réseau, quitte à couper ce qui s'en sert.
    async fn soon(&self) -> MutexGuard<'_, Core> {
        let turn = self.core.lock();
        pin!(turn);
        tokio::select! {
            core = &mut turn => return core,
            () = sleep(PATIENCE) => {}
        }
        let _impatience = self.cutter.hurry();
        turn.await
    }

    async fn connected(&self) -> Result<Account, Error> {
        self.hurry();
        account(&*self.core.lock().await).ok_or(Error::SessionRevoked)
    }

    /// Reprend tout de suite, au lieu d'attendre une nouveauté ou le prochain essai.
    fn hurry(&self) {
        self.pause.lock().unwrap_or_else(PoisonError::into_inner).cancel();
    }

    fn new_pause(&self) -> CancellationToken {
        let pause = CancellationToken::new();
        *self.pause.lock().unwrap_or_else(PoisonError::into_inner) = pause.clone();
        pause
    }

    /// D'abord ce qui a changé : l'écran est à jour quand la réponse arrive.
    fn answer<R>(&self, core: &Core, done: Result<R, Error>) -> Result<R, Error> {
        self.publish(core, None, Vec::new());
        // L'attente en cours ne sait peut-être pas encore que le réseau est tombé.
        if matches!(done, Err(Error::Network)) {
            self.hurry();
        }
        done
    }

    /// Dit à l'écran ce qui a changé depuis la dernière fois.
    fn publish(&self, core: &Core, update: Option<&Update>, typing: Vec<String>) {
        let state = News {
            account: account(core),
            known: core.knows_friends(),
            conversations: core.conversations().into_iter().map(Conversation::from).collect(),
            messages: Vec::new(),
            changes: Vec::new(),
            reload: Vec::new(),
            typing: Vec::new(),
            online: self.online.load(Ordering::SeqCst),
        };
        let mut news = News { typing, ..state.clone() };
        if let Some(update) = update {
            let told = |(id, new): &(ConversationId, _)| Told {
                conversation: id.to_string(),
                message: Message::from(new),
            };
            news.messages = update.messages.iter().map(told).collect();
            news.changes =
                update.changes.iter().map(|(id, new)| ToldChange::new(id, new)).collect();
            news.reload = update.reload.iter().map(ToString::to_string).collect();
        }
        let mut published = self.published.lock().unwrap_or_else(PoisonError::into_inner);
        if published.as_ref() == Some(&news) {
            return;
        }
        *published = Some(state);
        self.listener.news(news);
    }

    /// Rend `true` s'il en reste. `stale` reçoit les discussions à relire.
    async fn step(
        &self,
        urgent: bool,
        stale: &mut BTreeSet<ConversationId>,
    ) -> Result<bool, Error> {
        let mut core = if urgent { self.soon().await } else { self.core.lock().await };
        if core.account().is_none() {
            return Ok(false);
        }
        self.cutter.allow();
        let done = core.sync().await;
        let cut = self.cutter.forbid();
        if cut && matches!(done, Err(Error::Network)) {
            return Ok(true);
        }
        let update = match done {
            Ok(update) => update,
            Err(error) => {
                self.publish(&core, None, Vec::new());
                return Err(error);
            }
        };
        self.online.store(true, Ordering::SeqCst);
        self.publish(&core, Some(&update), Vec::new());
        stale.extend(&update.reload);
        Ok(update.more)
    }

    /// Relit les derniers messages de ces discussions : l'appareil les garde, pour les
    /// montrer sans réseau même si la personne ne les a pas ouvertes.
    async fn keep(&self, stale: &mut BTreeSet<ConversationId>) -> Result<(), Error> {
        while let Some(id) = stale.first().copied() {
            let mut core = self.core.lock().await;
            self.cutter.allow();
            let done = core.messages(&id, None).await;
            let cut = self.cutter.forbid();
            match done {
                Err(Error::Network) if cut => continue,
                Err(Error::Network) => return Err(Error::Network),
                // Retirée entre-temps, ou en panne : elle seule.
                _ => stale.remove(&id),
            };
            self.publish(&core, None, Vec::new());
        }
        Ok(())
    }

    /// Ce que les appareils des amis viennent de dire.
    async fn hear(&self) -> Result<(), Error> {
        let mut core = self.soon().await;
        let heard = core.signals().await?;
        let typing = heard
            .iter()
            .filter(|heard| !heard.from_me && matches!(heard.signal, CallSignal::Typing));
        let typing: Vec<_> = typing.map(|heard| heard.conversation.to_string()).collect();
        self.publish(&core, None, typing);
        Ok(())
    }

    /// Attend une nouveauté. Rend `true` si un signal attend.
    async fn wait(&self, pause: &CancellationToken) -> Result<bool, Error> {
        let http = Http { pool: self.pool.clone(), cutter: None };
        let waiter = self.core.lock().await.waiter(http);
        match waiter {
            Some(waiter) if self.active.load(Ordering::SeqCst) => tokio::select! {
                heard = waiter.wait() => heard,
                () = pause.cancelled() => Ok(false),
            },
            _ => {
                pause.cancelled().await;
                Ok(false)
            }
        }
    }

    /// Un échange complet, puis l'attente du suivant.
    async fn turn(
        &self,
        called: bool,
        pause: &CancellationToken,
        stale: &mut BTreeSet<ConversationId>,
    ) -> Result<bool, Error> {
        let mut more = self.step(called, stale).await?;
        if called {
            self.hear().await?;
        }
        while more {
            more = self.step(false, stale).await?;
        }
        self.keep(stale).await?;
        self.wait(pause).await
    }
}

/// Reçoit et envoie, tant que le moteur existe.
async fn follow(inside: Arc<Inside>) {
    let closed = inside.closed.clone();
    let following = async {
        let (mut called, mut failures, mut stale) = (false, 0, BTreeSet::new());
        loop {
            // Avant de commencer : un message écrit pendant l'échange ne doit pas
            // attendre la nouveauté suivante.
            let pause = inside.new_pause();
            match inside.turn(called, &pause, &mut stale).await {
                Ok(heard) => (called, failures) = (heard, 0),
                Err(_) => {
                    called = false;
                    if pause.is_cancelled() {
                        continue;
                    }
                    inside.online.store(false, Ordering::SeqCst);
                    inside.publish(&*inside.core.lock().await, None, Vec::new());
                    let later = RETRIES[failures.min(RETRIES.len() - 1)];
                    failures += 1;
                    let active = inside.active.load(Ordering::SeqCst);
                    tokio::select! {
                        () = pause.cancelled() => {}
                        () = sleep(later), if active => {}
                    }
                }
            }
        }
    };
    tokio::select! {
        () = closed.cancelled() => {}
        () = following => {}
    }
}

fn account(core: &Core) -> Option<Account> {
    let state = core.account()?;
    Some(Account {
        id: state.account_id.to_string(),
        name: state.name.clone(),
        unconfirmed_code: state.unconfirmed_code.as_ref().map(RecoveryCode::reveal),
        recovery_in_doubt: state.recovery_in_doubt,
        unsaved: core.unsaved(),
    })
}

/// Une discussion inconnue n'est celle d'aucun ami.
fn conversation(id: &str) -> Result<ConversationId, Error> {
    id.parse().map_err(|_| Error::NotFriends)
}

fn message(id: &str) -> Result<MessageId, Error> {
    id.parse().map_err(|_| Error::InvalidMessage)
}
