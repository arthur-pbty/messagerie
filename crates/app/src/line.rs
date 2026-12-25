//! L'appel, relié au reste : les signaux au serveur, l'horloge, le disque et l'app.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use messagerie_core::{CallSignal, Error, Heard, Outcome};
use messagerie_proto::{ConversationId, MessageId};
use tokio::{
    sync::{
        Notify,
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
        oneshot,
    },
    time::{Instant, sleep, sleep_until, timeout},
};
use zeroize::Zeroizing;

use crate::{
    CallNow, CallProblem, Disk, Engine, Failure, LinkState, LinkTold, Listener, Stage,
    calls::{Calls, Do, Event, KeptCall, Now},
    engine::{Inside, RUNTIME, conversation, finish},
    files::lock,
};

const KEPT: &str = "call";
/// Un signal en retard ne sert plus à rien, et retient les suivants.
const LONGEST_SIGNAL: Duration = Duration::from_secs(10);
/// Une relance chasse la précédente.
const LONGEST_RESTART: Duration = Duration::from_secs(4);
/// Le temps de prévenir l'ami avant de quitter le compte.
const LONGEST_GOODBYE: Duration = Duration::from_secs(3);

/// Ce qui prend du temps, à faire dans l'ordre.
enum Errand {
    Say {
        conversation: ConversationId,
        call: MessageId,
        signal: CallSignal,
    },
    Log {
        conversation: ConversationId,
        call: MessageId,
        video: bool,
        outcome: Outcome,
    },
    Keep(Option<KeptCall>),
    /// Tout ce qui précède est fait.
    Done(oneshot::Sender<()>),
}

pub(crate) struct Line {
    state: Mutex<State>,
    began: Instant,
    /// Un délai a changé.
    changed: Notify,
    errands: UnboundedSender<Errand>,
}

#[derive(Default)]
struct State {
    calls: Calls,
    shown: Option<CallNow>,
}

pub(crate) struct Errands(UnboundedReceiver<Errand>);

impl Line {
    pub fn new() -> (Self, Errands) {
        let (errands, received) = unbounded_channel();
        let line = Self {
            state: Mutex::default(),
            began: Instant::now(),
            changed: Notify::new(),
            errands,
        };
        (line, Errands(received))
    }

    fn on(&self, listener: &dyn Listener, event: Event) {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let now = Now { tick: millis(self.began.elapsed()), wall: millis(since).cast_signed() };
        let mut state = lock(&self.state);
        // Sous le verrou, pour que tout parte dans l'ordre.
        for todo in state.calls.on(now, event) {
            let errand = match todo {
                Do::Act(act) => {
                    listener.act(act);
                    continue;
                }
                Do::Say { conversation, call, signal } => {
                    Errand::Say { conversation, call, signal }
                }
                Do::Log { conversation, call, video, outcome } => {
                    Errand::Log { conversation, call, video, outcome }
                }
                Do::Keep(kept) => Errand::Keep(kept),
            };
            let _ = self.errands.send(errand);
        }
        let shown = state.calls.shown();
        if state.shown != shown {
            state.shown.clone_from(&shown);
            listener.call(shown);
        }
        drop(state);
        self.changed.notify_one();
    }

    pub fn busy(&self) -> bool {
        lock(&self.state).shown.as_ref().is_some_and(|call| call.stage != Stage::Over)
    }

    /// L'ami au bout de l'appel, s'il y en a un.
    pub fn conversation(&self) -> Option<String> {
        lock(&self.state).shown.as_ref().map(|call| call.conversation.clone())
    }

    /// Attend que tout soit dit et écrit, mais pas trop longtemps.
    async fn quiet(&self) {
        let (done, waiting) = oneshot::channel();
        if self.errands.send(Errand::Done(done)).is_ok() {
            let _ = timeout(LONGEST_GOODBYE, waiting).await;
        }
    }
}

fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

impl Inside {
    pub fn call(&self, event: Event) {
        let before = self.line.busy();
        self.line.on(&*self.listener, event);
        if before != self.line.busy() {
            self.hurry();
        }
    }

    pub fn heard(&self, heard: Vec<Heard>) {
        if !heard.is_empty() {
            self.call(Event::Heard(heard));
        }
    }

    /// Avant de quitter le compte : ensuite, plus rien ne part.
    pub async fn leave_call(&self) {
        self.call(Event::Quit);
        self.line.quiet().await;
    }

    async fn say(&self, to: &ConversationId, call: &MessageId, signal: CallSignal) -> bool {
        let again = matches!(signal, CallSignal::Restart { .. } | CallSignal::Restarted { .. });
        let patience = if again { LONGEST_RESTART } else { LONGEST_SIGNAL };
        let returned = self.returned.notified();
        // Le noyau ne retient rien d'un signal : l'abandonner en route ne casse rien.
        let sent = async { self.soon().await.signal(to, call, signal).await.is_ok() };
        tokio::select! {
            sent = sent => sent,
            () = sleep(patience) => false,
            () = returned, if again => false,
        }
    }

    async fn run(&self, errand: Errand) {
        match errand {
            Errand::Say { conversation, call, signal } => {
                let answers = matches!(signal, CallSignal::Ring { .. } | CallSignal::Accept { .. });
                let ok = self.say(&conversation, &call, signal).await;
                if answers {
                    self.call(Event::Said { call, ok });
                }
            }
            Errand::Log { conversation, call, video, outcome } => {
                // Plus amis : il n'y a plus où l'écrire.
                let logged: Result<(), Error> =
                    soon!(self, core => core.log_call(&conversation, call, video, outcome));
                if logged.is_ok() {
                    self.hurry();
                }
            }
            Errand::Keep(kept) => {
                let bytes = kept.map(|kept| {
                    let mut bytes = Zeroizing::default();
                    ciborium::into_writer(&kept, &mut *bytes).map(|()| bytes)
                });
                let _ = self.disk.put(KEPT.to_owned(), bytes.and_then(Result::ok));
            }
            Errand::Done(done) => drop(done.send(())),
        }
    }

    /// L'appel que l'app n'a pas pu finir la dernière fois a sa ligne.
    fn settle(&self) {
        let Some(kept) = kept(&self.disk) else { return };
        let outcome = kept.outcome();
        let KeptCall { conversation, call, video, .. } = kept;
        let _ = self.line.errands.send(Errand::Log { conversation, call, video, outcome });
        let _ = self.line.errands.send(Errand::Keep(None));
    }
}

fn kept(disk: &Disk) -> Option<KeptCall> {
    let (_, bytes) = disk.list(KEPT).ok()?.into_iter().find(|(key, _)| key == KEPT)?;
    ciborium::from_reader(bytes.as_slice()).ok()
}

/// Fait vivre les appels, tant que le moteur existe.
pub(crate) fn follow_calls(inside: &Arc<Inside>, Errands(mut errands): Errands) {
    inside.settle();
    let running = inside.clone();
    RUNTIME.spawn(async move {
        let run = async {
            while let Some(errand) = errands.recv().await {
                running.run(errand).await;
            }
        };
        tokio::select! {
            () = running.closed.cancelled() => {}
            () = run => {}
        }
    });
    let ticking = inside.clone();
    RUNTIME.spawn(async move {
        loop {
            let next = lock(&ticking.line.state).calls.next();
            let at = next.map(|at| ticking.line.began + Duration::from_millis(at));
            tokio::select! {
                () = ticking.closed.cancelled() => return,
                () = ticking.line.changed.notified() => {}
                () = sleep_until(at.unwrap_or(ticking.line.began)), if at.is_some() => {
                    ticking.call(Event::Tick);
                }
            }
        }
    });
}

/// Par où passer quand deux appareils ne se joignent pas directement.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct Relay {
    pub urls: Vec<String>,
    pub username: String,
    pub credential: String,
}

#[uniffi::export]
impl Engine {
    /// Appelle cet ami. Sans effet pendant un autre appel.
    pub fn call(&self, id: String, video: bool) -> Result<(), Failure> {
        let conversation = conversation(&id)?;
        self.0.call(Event::Start { id: MessageId::random(), conversation, video });
        Ok(())
    }

    pub fn answer_call(&self, camera: bool) {
        self.0.call(Event::Answer { camera });
    }

    pub fn decline_call(&self) {
        self.0.call(Event::Decline);
    }

    pub fn hang_up(&self) {
        self.0.call(Event::HangUp);
    }

    /// La personne a lu comment l'appel s'est terminé.
    pub fn dismiss_call(&self) {
        self.0.call(Event::Dismiss);
    }

    pub fn toggle_micro(&self) {
        self.0.call(Event::ToggleMicro);
    }

    pub fn toggle_camera(&self) {
        self.0.call(Event::ToggleCamera);
    }

    /// De la caméra avant à la caméra arrière.
    pub fn switch_camera(&self) {
        self.0.call(Event::SwitchCamera);
    }

    /// La réponse à `CallAct::Open`. `micro` : pourquoi il ne s'est pas ouvert.
    pub fn media_opened(&self, ask: u32, micro: Option<CallProblem>, camera: bool) {
        self.0.call(Event::Opened { ask, micro, camera });
    }

    /// Débranché, ou pris par une autre app.
    pub fn micro_lost(&self) {
        self.0.call(Event::MicroLost);
    }

    pub fn camera_lost(&self) {
        self.0.call(Event::CameraLost);
    }

    /// L'offre ou la réponse demandée. `None` : elle n'a pas pu être faite.
    pub fn described(&self, call: String, sdp: Option<String>) {
        if let Ok(call) = call.parse() {
            self.0.call(Event::Described { call, sdp });
        }
    }

    pub fn call_link(&self, call: String, state: LinkState) {
        if let Ok(call) = call.parse() {
            self.0.call(Event::Link { call, state });
        }
    }

    pub fn call_told(&self, call: String, told: LinkTold) {
        if let Ok(call) = call.parse() {
            self.0.call(Event::Told { call, told });
        }
    }

    /// Vide si le serveur n'en a pas ou ne répond pas : la plupart des appels passent
    /// quand même.
    pub async fn relays(&self) -> Vec<Relay> {
        let inside = self.0.clone();
        let work = async move {
            let relay = timeout(LONGEST_RESTART, async { inside.soon().await.relay().await }).await;
            let relay = relay.unwrap_or(Err(Error::Network))?;
            Ok(Relay { urls: relay.urls, username: relay.username, credential: relay.credential })
        };
        finish(work).await.into_iter().filter(|relay| !relay.urls.is_empty()).collect()
    }
}
