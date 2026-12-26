//! Le moteur : un seul travail à la fois, et une boucle qui suit le serveur.

use std::{
    collections::{BTreeSet, HashMap},
    future::Future,
    path::Path,
    sync::{
        Arc, LazyLock, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use messagerie_core::{
    Body, CallSignal, Changed, Client, Error, Method, RecoveryCode, Request, Transport, Update,
    Waiter,
};
use messagerie_proto::{ConversationId, MessageId};
use tokio::{
    pin,
    runtime::{Builder, Runtime},
    sync::{MutexGuard, Notify, watch},
    time::sleep,
};
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

use crate::{
    Account, CallAct, CallNow, Conversation, Device, Disk, Draft, Failure, Friendship, Invitation,
    Invited, Message, News, Opened, Outgoing, Page, Posted, Told, ToldChange,
    calls::Event,
    cutter::Cutter,
    files::Lanes,
    http::{Http, LONGEST_REQUEST, Pool},
    line::{Line, follow_calls},
    outbox::Outbox,
    shelf::Shelf,
};

/// Une demande plus longue ne retient plus ce qui se fait sans réseau.
const PATIENCE: Duration = Duration::from_millis(300);
/// Ni l'écoute des nouveautés : pendant ce temps, un appel ne sonnerait pas.
const LISTENER_PATIENCE: Duration = Duration::from_secs(2);
/// Les messages commencés, dans la base.
const DRAFT: &str = "draft/";
/// Après chaque échec, de plus en plus tard.
pub(crate) const RETRIES: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(30),
];

pub(crate) static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    let mut builder = Builder::new_multi_thread();
    // Argon2 occupe un fil entier pendant une connexion : il en faut un autre.
    builder.worker_threads(2).thread_name("moteur").enable_all();
    builder.build().expect("le système refuse deux fils d'exécution")
});

/// L'écran. Appelé depuis un fil du moteur, qui attend : répondre tout de suite.
#[uniffi::export(with_foreign)]
pub trait Listener: Send + Sync {
    fn news(&self, news: News);

    /// Tout ce qui attend l'envoi d'un fichier, dans l'ordre. `posted` vient d'en partir.
    fn leaving(&self, leaving: Vec<Outgoing>, posted: Option<Posted>);

    /// Ce fichier part, ou arrive. `done` va de 0 à 1.
    fn progress(&self, file: String, done: f32);

    /// L'appel a changé. `None` : il n'y en a plus.
    fn call(&self, call: Option<CallNow>);

    /// À faire pour l'appel, dans l'ordre.
    fn act(&self, act: CallAct);
}

pub(crate) type Core = Client<Http, Disk>;

/// Un seul par compte et par appareil.
#[derive(uniffi::Object)]
pub struct Engine(pub(crate) Arc<Inside>);

pub(crate) struct Inside {
    pub core: tokio::sync::Mutex<Core>,
    pub cutter: Arc<Cutter>,
    pub pool: Arc<Pool>,
    pub disk: Disk,
    pub shelf: Shelf,
    pub outbox: Outbox,
    pub lanes: Lanes,
    pub line: Line,
    /// Le réseau est peut-être revenu.
    pub returned: Notify,
    pub device_name: String,
    pub listener: Arc<dyn Listener>,
    online: AtomicBool,
    /// L'app est à l'écran.
    pub active: AtomicBool,
    /// Combien de réveils en cours : app fermée, elle guette un court instant.
    pub awake: AtomicU64,
    /// Le numéro du dernier échange commencé avec le serveur.
    pub begun: AtomicU64,
    /// Et du dernier qui est allé au bout.
    pub ended: watch::Sender<u64>,
    /// L'attente en cours : d'une nouveauté, d'un compte, ou du prochain essai.
    pause: Mutex<CancellationToken>,
    pub closed: CancellationToken,
    /// Ce que l'écran montre déjà.
    published: Mutex<Option<News>>,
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
            let disk = Disk::open(&Path::new(&dir).join("messagerie.db"), key)?;
            let kept = disk.clone();
            Self::start(dir, key, disk, server, device_name, listener)
                .await
                .map_err(|error| if kept.is_damaged() { Error::Unreadable } else { error })
        };
        finish(work).await
    }

    /// L'app est à l'écran, ou non. En arrière-plan, le moteur finit ce qui est en
    /// cours, appel compris, puis ne demande plus rien.
    pub fn set_active(&self, active: bool) {
        if self.0.active.swap(active, Ordering::SeqCst) != active {
            // Après une veille, les vieilles connexions sont mortes sans le dire.
            if active {
                self.0.pool.renew();
            } else {
                self.0.shelf.forget_brief();
            }
            self.0.hurry();
            self.0.returned.notify_waiters();
        }
    }

    /// Le téléphone est passé du Wi-Fi à la 4G, ou retrouve le réseau.
    pub fn network_changed(&self) {
        self.0.pool.renew();
        self.0.hurry();
        self.0.returned.notify_waiters();
        self.0.call(Event::NetworkBack);
    }

    /// La dernière version de l'app, si le serveur en propose une.
    pub async fn newest(&self) -> Option<u32> {
        let http = self.0.aside(LONGEST_REQUEST);
        let path = "/android/version.txt".to_owned();
        let asked =
            Request { method: Method::Get, path, token: None, body: Vec::new(), binary: false };
        let work = async move { http.send(asked).await.map_err(|_| Error::Network) };
        let answer = finish(work).await.ok().filter(|answer| answer.status == 200)?;
        str::from_utf8(&answer.body).ok()?.trim().parse().ok()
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
        finish(async move {
            inside.leave_call().await;
            once!(&inside, core => core.logout())
        })
        .await
    }

    pub async fn delete_account(&self, password: String) -> Result<(), Failure> {
        let (inside, password) = (self.0.clone(), Zeroizing::new(password));
        finish(async move {
            inside.leave_call().await;
            once!(&inside, core => core.delete_account(&password))
        })
        .await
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

    /// Les messages commencés, par discussion.
    pub async fn drafts(&self) -> Result<HashMap<String, String>, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let kept = inside.disk.list(DRAFT)?.into_iter().filter_map(|(key, text)| {
                let id = key.strip_prefix(DRAFT)?.to_owned();
                Some((id, String::from_utf8(text.to_vec()).ok()?))
            });
            Ok(kept.collect())
        })
        .await
    }

    /// Garde ce message commencé. Vide : il n'y en a plus.
    pub async fn keep_draft(&self, id: String, text: String) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            // L'ami vient peut-être d'être retiré.
            let published = inside.published.lock().unwrap_or_else(PoisonError::into_inner);
            let here =
                published.iter().flat_map(|news| &news.conversations).any(|one| one.id == id);
            if here {
                let text = Some(text).filter(|text| !text.is_empty());
                let text = text.map(|text| Zeroizing::new(text.into_bytes()));
                inside.disk.put(format!("{DRAFT}{id}"), text)?;
            }
            Ok(())
        })
        .await
    }

    /// Répond dès que le message est enregistré ici. Il part ensuite tout seul.
    pub async fn send(&self, id: String, draft: Draft) -> Result<Message, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            let draft = draft.try_into()?;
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
            soon!(&inside, core => core.discard(&id, &refused))?;
            inside.release(&id.to_string(), Some(&refused.to_string()));
            Ok(())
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
pub(crate) async fn finish<R: Send + 'static>(
    work: impl Future<Output = Result<R, Error>> + Send + 'static,
) -> Result<R, Failure> {
    let done = RUNTIME.spawn(work).await;
    done.unwrap_or(Err(Error::Server)).map_err(Failure::from)
}

impl Engine {
    async fn start(
        dir: String,
        key: &[u8; 32],
        disk: Disk,
        server: String,
        device_name: String,
        listener: Arc<dyn Listener>,
    ) -> Result<Arc<Self>, Error> {
        let (pool, cutter) = (Arc::new(Pool::new(server)), Arc::<Cutter>::default());
        let http =
            Http { pool: pool.clone(), cutter: Some(cutter.clone()), patience: LONGEST_REQUEST };
        let shelf = Shelf::open(Path::new(&dir).join("files"), key).map_err(|_| Error::Storage)?;
        let core = Client::open(http, disk.clone()).await?;
        if core.account().is_none() {
            shelf.clear();
        }
        let (line, errands) = Line::new();
        let inside = Arc::new(Inside {
            line,
            core: tokio::sync::Mutex::new(core),
            outbox: Outbox::open(&disk)?,
            disk,
            shelf,
            lanes: Lanes::default(),
            returned: Notify::new(),
            cutter,
            pool,
            device_name,
            listener,
            online: AtomicBool::new(true),
            active: AtomicBool::new(false),
            awake: AtomicU64::new(0),
            begun: AtomicU64::new(0),
            ended: watch::Sender::default(),
            pause: Mutex::default(),
            closed: CancellationToken::new(),
            published: Mutex::default(),
        });
        inside.publish(&*inside.core.lock().await, None, Vec::new());
        inside.shelf.tidy(&inside.outbox.files());
        follow_calls(&inside, errands);
        RUNTIME.spawn(follow(inside.clone()));
        inside.resume();
        Ok(Arc::new(Self(inside)))
    }
}

impl Inside {
    /// Prend la main sans attendre le réseau, quitte à couper ce qui s'en sert.
    pub async fn soon(&self) -> MutexGuard<'_, Core> {
        self.within(PATIENCE).await
    }

    async fn within(&self, patience: Duration) -> MutexGuard<'_, Core> {
        let turn = self.core.lock();
        pin!(turn);
        tokio::select! {
            core = &mut turn => return core,
            () = sleep(patience) => {}
        }
        let _impatience = self.cutter.hurry();
        turn.await
    }

    pub async fn connected(&self) -> Result<Account, Error> {
        self.hurry();
        account(&*self.core.lock().await).ok_or(Error::SessionRevoked)
    }

    /// Reprend tout de suite, au lieu d'attendre une nouveauté ou le prochain essai.
    pub fn hurry(&self) {
        self.pause.lock().unwrap_or_else(PoisonError::into_inner).cancel();
    }

    fn new_pause(&self) -> CancellationToken {
        let pause = CancellationToken::new();
        *self.pause.lock().unwrap_or_else(PoisonError::into_inner) = pause.clone();
        pause
    }

    /// D'abord ce qui a changé : l'écran est à jour quand la réponse arrive.
    pub fn answer<R>(&self, core: &Core, done: Result<R, Error>) -> Result<R, Error> {
        self.publish(core, None, Vec::new());
        // L'attente en cours ne sait peut-être pas encore que le réseau est tombé.
        if matches!(done, Err(Error::Network)) {
            self.hurry();
        }
        done
    }

    /// Dit à l'écran ce qui a changé depuis la dernière fois.
    fn publish(&self, core: &Core, update: Option<&Update>, typing: Vec<String>) {
        self.publish_with(core, update, typing, Vec::new());
    }

    fn publish_with(
        &self,
        core: &Core,
        update: Option<&Update>,
        typing: Vec<String>,
        missed: Vec<Told>,
    ) {
        let state = News {
            account: account(core),
            known: core.knows_friends(),
            conversations: core.conversations().into_iter().map(Conversation::from).collect(),
            messages: Vec::new(),
            changes: Vec::new(),
            reload: Vec::new(),
            missed: Vec::new(),
            typing: Vec::new(),
            online: self.online.load(Ordering::SeqCst),
        };
        let mut news = News { typing, missed, ..state.clone() };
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
        if let Some(update) = update {
            for (id, change) in &update.changes {
                if change.what == Changed::Deleted {
                    self.release(&id.to_string(), Some(&change.message.to_string()));
                }
            }
        }
        if let Some(id) = self.line.conversation() {
            let friends =
                |one: &Conversation| one.id == id && one.friendship == Friendship::Friends;
            if let Ok(id) = conversation(&id)
                && !news.conversations.iter().any(friends)
            {
                self.call(Event::Gone(id));
            }
        }
        let mut published = self.published.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(before) = published.as_ref() {
            self.let_go(before, &news);
        }
        if published.as_ref() == Some(&news) {
            return;
        }
        *published = Some(state);
        self.listener.news(news);
    }

    /// Efface les fichiers de ce qui vient de disparaître : un ami retiré, ou le compte.
    fn let_go(&self, before: &News, now: &News) {
        if before.account.is_some() && now.account.is_none() {
            self.outbox.clear();
            self.shelf.clear();
            self.listener.leaving(Vec::new(), None);
            return;
        }
        let here: BTreeSet<_> = now.conversations.iter().map(|one| &one.id).collect();
        let gone: BTreeSet<_> = before
            .conversations
            .iter()
            .filter(|one| !here.contains(&one.id))
            .map(|one| one.id.clone())
            .collect();
        if !gone.is_empty() {
            for id in &gone {
                self.release(id, None);
                let _ = self.disk.put(format!("{DRAFT}{id}"), None);
            }
            self.abandon(&gone);
        }
    }

    /// Les demandes qui se font à côté du noyau.
    pub fn aside(&self, patience: Duration) -> Http {
        Http { pool: self.pool.clone(), cutter: None, patience }
    }

    /// Rend `true` s'il en reste. `stale` reçoit les discussions à relire.
    async fn step(
        &self,
        urgent: bool,
        stale: &mut BTreeSet<ConversationId>,
    ) -> Result<bool, Error> {
        let mut core = self.within(if urgent { PATIENCE } else { LISTENER_PATIENCE }).await;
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
        if !self.online.swap(true, Ordering::SeqCst) {
            self.returned.notify_waiters();
        }
        self.publish(&core, Some(&update), Vec::new());
        stale.extend(&update.reload);
        Ok(update.more)
    }

    /// Relit les derniers messages de ces discussions : l'appareil les garde, pour les
    /// montrer sans réseau même si la personne ne les a pas ouvertes. Une fois `enough`, le
    /// reste attend le tour suivant.
    async fn keep(
        &self,
        stale: &mut BTreeSet<ConversationId>,
        enough: &AtomicBool,
    ) -> Result<(), Error> {
        while let Some(id) = stale.first().copied() {
            let mut core = self.core.lock().await;
            self.cutter.allow();
            let done = self.reread(&mut core, &id).await;
            let cut = self.cutter.forbid();
            let mut missed = Vec::new();
            match done {
                Err(Error::Network) if cut && enough.load(Ordering::SeqCst) => return Ok(()),
                Err(Error::Network) if cut => continue,
                Err(Error::Network) => return Err(Error::Network),
                // Retirée entre-temps, ou en panne : elle seule.
                Err(_) => {}
                Ok(found) => missed = found,
            }
            stale.remove(&id);
            self.publish_with(&core, None, Vec::new(), missed);
        }
        Ok(())
    }

    /// Et oublie les fichiers des messages effacés sans qu'on l'ait appris un par un. Rend
    /// ceux de l'ami, s'il y en a de non lus.
    async fn reread(&self, core: &mut Core, id: &ConversationId) -> Result<Vec<Told>, Error> {
        let last = core.messages(id, None).await?.messages;
        let conversation = id.to_string();
        let unread = core.conversations().iter().any(|one| one.id == *id && one.unread > 0);
        let missed: Vec<_> = last
            .iter()
            .filter(|one| unread && !one.from_me && one.seq.is_some())
            .map(|one| Told { conversation: conversation.clone(), message: Message::from(one) })
            .collect();
        let mut held = self.held(&conversation);
        // Pas encore parti : le serveur ne le connaît pas, mais il n'est pas effacé.
        held.retain(|held| !last.iter().any(|one| one.id == *held && one.seq.is_none()));
        if held.is_empty() {
            return Ok(missed);
        }
        let found = core.find(id, &held).await?;
        let alive = |held: &MessageId| {
            let found = found.iter().find(|found| found.id == *held);
            found.is_some_and(|found| found.body != Body::Deleted)
        };
        for gone in held.iter().filter(|held| !alive(held)) {
            self.release(&conversation, Some(&gone.to_string()));
        }
        Ok(missed)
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
        drop(core);
        self.heard(heard.into_iter().filter(|one| one.signal != CallSignal::Typing).collect());
        Ok(())
    }

    /// Il faut guetter les nouveautés : l'app est à l'écran, en appel, ou réveillée.
    fn follows(&self) -> bool {
        self.active.load(Ordering::SeqCst)
            || self.awake.load(Ordering::SeqCst) > 0
            || self.line.busy()
    }

    /// Fait ce que `keep` doit faire en guettant déjà la suite, qui l'interrompt. Rend `true`
    /// si un signal attend.
    async fn wait(
        &self,
        number: u64,
        pause: &CancellationToken,
        stale: &mut BTreeSet<ConversationId>,
    ) -> Result<bool, Error> {
        let waiter = self.soon().await.waiter(self.aside(LONGEST_REQUEST));
        let news = self.news(waiter, pause);
        pin!(news);
        let enough = AtomicBool::new(false);
        {
            let kept = self.keep(stale, &enough);
            pin!(kept);
            tokio::select! {
                done = &mut kept => done?,
                heard = &mut news => {
                    enough.store(true, Ordering::SeqCst);
                    // Le noyau doit finir ce qu'il fait : on ne coupe que sa demande.
                    let _impatience = self.cutter.hurry();
                    kept.await?;
                    return heard;
                }
            }
        }
        self.ended.send_replace(number);
        news.await
    }

    async fn news(
        &self,
        waiter: Option<Waiter<Http>>,
        pause: &CancellationToken,
    ) -> Result<bool, Error> {
        match waiter {
            Some(waiter) if self.follows() => tokio::select! {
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
        let number = self.begun.fetch_add(1, Ordering::SeqCst) + 1;
        let mut more = self.step(called, stale).await?;
        // Réveillée : peut-être pour un appel, et il n'y a pas de temps à perdre à l'attendre.
        if called || self.awake.load(Ordering::SeqCst) > 0 {
            self.hear().await?;
        }
        while more {
            more = self.step(false, stale).await?;
        }
        self.wait(number, pause, stale).await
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
                    let follows = inside.follows();
                    tokio::select! {
                        () = pause.cancelled() => {}
                        () = sleep(later), if follows => {}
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
pub(crate) fn conversation(id: &str) -> Result<ConversationId, Error> {
    id.parse().map_err(|_| Error::NotFriends)
}

pub(crate) fn message(id: &str) -> Result<MessageId, Error> {
    id.parse().map_err(|_| Error::InvalidMessage)
}
