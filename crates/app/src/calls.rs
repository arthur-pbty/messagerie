//! Le déroulement d'un appel, de la sonnerie à la ligne qu'il laisse. Le même que
//! `web/src/lib/call.svelte.ts`.
//!
//! Tous les appareils des deux comptes entendent tous les signaux. L'appelant retient
//! le premier appareil qui répond, et le dit : les autres se taisent.
//!
//! Rien ici ne touche au réseau ni au micro : ce qui arrive entre par `on`, qui rend ce
//! qu'il faut faire, dans l'ordre.

use std::collections::BTreeSet;

use messagerie_core::{CallSignal, Heard, Outcome};
use messagerie_proto::{ConversationId, DeviceId, MessageId};
use serde::{Deserialize, Serialize};

const SECOND: u64 = 1_000;
const RING: u64 = 45 * SECOND;
const CONNECT: u64 = 20 * SECOND;
/// Le temps de retrouver le réseau.
const COMEBACK: u64 = 30 * SECOND;
const RETRY: u64 = 5 * SECOND;
const KEEP: u64 = 5 * SECOND;
/// Le temps de lire comment l'appel s'est terminé.
const OVER: u64 = 4 * SECOND;
/// Large : une horloge mal réglée ne doit pas empêcher d'appeler.
const OLD_SECONDS: i64 = 24 * 3_600;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Now {
    /// En millisecondes, depuis un instant quelconque. Ne recule jamais.
    pub tick: u64,
    /// En millisecondes depuis 1970.
    pub wall: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Stage {
    Calling,
    Ringing,
    Connecting,
    Talking,
    Interrupted,
    Over,
}

/// Comment l'appel s'est terminé.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Reason {
    Ended,
    Declined,
    Busy,
    NoAnswer,
    /// Les deux appareils ne se sont pas joints.
    Failed,
    /// Coupé en route.
    Lost,
    /// Un autre de nos appareils s'en occupe.
    Elsewhere,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CallProblem {
    /// La personne n'a pas donné l'accès au micro.
    MicroRefused,
    /// Le micro ne s'ouvre pas : une autre app s'en sert.
    MicroBusy,
    /// L'appel continue sans la caméra.
    Camera,
}

/// L'appel, tel que l'écran le montre.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CallNow {
    pub id: String,
    pub conversation: String,
    pub incoming: bool,
    /// Demandé en visio.
    pub video: bool,
    pub stage: Stage,
    pub reason: Option<Reason>,
    /// Quand la conversation a commencé, en millisecondes depuis 1970.
    pub since: Option<i64>,
    pub micro: bool,
    pub camera: bool,
    /// La caméra du côté de l'écran.
    pub front: bool,
    pub friend_micro: bool,
    pub friend_camera: bool,
    pub problem: Option<CallProblem>,
}

/// Ce que l'app dit de la liaison entre les deux appareils.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum LinkState {
    Connected,
    /// Tombée. Elle peut revenir seule.
    Interrupted,
    /// À relancer, ou perdue pour de bon.
    Lost,
}

/// Ce que l'app de l'ami dit par la liaison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum LinkTold {
    Media { micro: bool, camera: bool },
    Bye,
}

/// Ce que l'app doit faire, dans l'ordre. `call` est l'appel concerné : une liaison par
/// appel, mais un seul micro et une seule caméra.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CallAct {
    /// Ouvrir le micro, la caméra ou les deux, en demandant l'autorisation s'il le faut,
    /// puis `media_opened` avec le même `ask`. La caméra ouverte remplace l'autre.
    Open {
        ask: u32,
        micro: bool,
        camera: bool,
        front: bool,
    },
    CloseCamera,
    /// Tout refermer, même ce qui est en train de s'ouvrir.
    Release,
    /// Créer la liaison, en passant par `relays`, et sa première offre, puis `described`.
    Offer {
        call: String,
    },
    /// Créer la liaison s'il le faut, répondre à cette offre, puis `described`.
    Answer {
        call: String,
        sdp: String,
    },
    /// La réponse à notre offre. `described` sans rien si elle est illisible.
    Accept {
        call: String,
        sdp: String,
    },
    /// Une nouvelle offre pour la même liaison, puis `described`.
    Restart {
        call: String,
    },
    /// Quel son et quelle image partent, et le dire à l'ami.
    Send {
        call: String,
        micro: bool,
        camera: bool,
    },
    /// Dire au revoir, et fermer la liaison.
    Close {
        call: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct KeptCall {
    pub conversation: ConversationId,
    pub call: MessageId,
    pub video: bool,
    /// `None` : personne n'a encore répondu.
    pub answered_at: Option<i64>,
    /// La dernière fois que l'appel allait bien.
    pub last_seen: i64,
}

impl KeptCall {
    pub fn outcome(&self) -> Outcome {
        self.answered_at.map_or(Outcome::Missed, |from| talked(from, self.last_seen))
    }
}

fn talked(from: i64, to: i64) -> Outcome {
    let seconds = (to - from + 500).max(0) / 1_000;
    Outcome::Answered { seconds: u32::try_from(seconds).unwrap_or(u32::MAX) }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Do {
    Act(CallAct),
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
    /// Au cas où l'app se fermerait.
    Keep(Option<KeptCall>),
}

#[derive(Clone, Debug)]
pub(crate) enum Event {
    Start {
        id: MessageId,
        conversation: ConversationId,
        video: bool,
    },
    Heard(Vec<Heard>),
    Answer {
        camera: bool,
    },
    Decline,
    HangUp,
    Dismiss,
    ToggleMicro,
    ToggleCamera,
    SwitchCamera,
    /// La réponse à `Open`. `micro` : pourquoi il ne s'est pas ouvert.
    Opened {
        ask: u32,
        micro: Option<CallProblem>,
        camera: bool,
    },
    /// Débranché, ou pris par une autre app.
    MicroLost,
    CameraLost,
    /// `None` : la liaison n'a pas pu être décrite.
    Described {
        call: MessageId,
        sdp: Option<String>,
    },
    /// Un `ring` ou un `accept` est arrivé au serveur, ou non.
    Said {
        call: MessageId,
        ok: bool,
    },
    Link {
        call: MessageId,
        state: LinkState,
    },
    Told {
        call: MessageId,
        told: LinkTold,
    },
    NetworkBack,
    /// Cet ami n'en est plus un.
    Gone(ConversationId),
    /// Le compte s'en va d'ici : l'appel aussi.
    Quit,
    Tick,
}

#[derive(Clone, Debug)]
struct Ring {
    call: MessageId,
    conversation: ConversationId,
    device: DeviceId,
    video: bool,
    sdp: String,
    at: i64,
}

/// Pourquoi l'app ouvre le micro ou la caméra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opening {
    /// Au début de l'appel.
    Call {
        camera: bool,
    },
    Micro,
    Camera,
    /// L'autre caméra. Si elle refuse, on revient à la première.
    Other,
}

struct Call {
    id: MessageId,
    conversation: ConversationId,
    incoming: bool,
    video: bool,
    stage: Stage,
    reason: Option<Reason>,
    since: Option<i64>,
    micro: bool,
    camera: bool,
    front: bool,
    friend: (bool, bool),
    problem: Option<CallProblem>,
    /// Nous avons répondu.
    answered: bool,
    /// Notre réponse est partie chez l'ami.
    accepted: bool,
    /// L'appareil au bout de l'appel.
    other: Option<DeviceId>,
    /// Son offre, si c'est lui qui appelle.
    offer: String,
    /// Le micro est ouvert, même coupé.
    has_micro: bool,
    opening: Option<(u32, Opening)>,
    /// La liaison existe.
    linked: bool,
    /// L'ami a pu entendre sonner.
    rang: bool,
    /// Son appel, arrivé pendant que nous préparions le nôtre.
    crossed: Option<Ring>,
    /// Nos autres appareils qui ont répondu aussi.
    rivals: BTreeSet<DeviceId>,
    deadline: Option<(u64, Reason)>,
    beat: Option<u64>,
    retry: Option<u64>,
    /// La dernière offre de l'ami pour refaire la liaison.
    offered: Option<String>,
    rebuilding: bool,
    /// Quand la liaison est tombée.
    down_since: Option<i64>,
}

impl Call {
    fn new(id: MessageId, conversation: ConversationId, video: bool, from: Option<Ring>) -> Self {
        let incoming = from.is_some();
        let (other, offer) = from.map_or((None, String::new()), |it| (Some(it.device), it.sdp));
        Self {
            id,
            conversation,
            incoming,
            video,
            stage: if incoming { Stage::Ringing } else { Stage::Calling },
            reason: None,
            since: None,
            micro: true,
            camera: false,
            front: true,
            friend: (true, false),
            problem: None,
            answered: false,
            accepted: false,
            other,
            offer,
            has_micro: false,
            opening: None,
            linked: false,
            rang: false,
            crossed: None,
            rivals: BTreeSet::new(),
            deadline: None,
            beat: None,
            retry: None,
            offered: None,
            rebuilding: false,
            down_since: None,
        }
    }

    fn is_over(&self) -> bool {
        self.stage == Stage::Over
    }

    fn shown(&self) -> CallNow {
        CallNow {
            id: self.id.to_string(),
            conversation: self.conversation.to_string(),
            incoming: self.incoming,
            video: self.video,
            stage: self.stage,
            reason: self.reason,
            since: self.since,
            micro: self.micro,
            camera: self.camera,
            front: self.front,
            friend_micro: self.friend.0,
            friend_camera: self.friend.1,
            problem: self.problem,
        }
    }
}

/// Un appel à la fois.
#[derive(Default)]
pub(crate) struct Calls {
    current: Option<Call>,
    /// Pour ne pas sonner après coup.
    finished: BTreeSet<MessageId>,
    /// Les appels que cet appareil a passés, et quittés.
    left: BTreeSet<MessageId>,
    /// Quand la fin de l'appel quitte l'écran.
    closing: Option<u64>,
    asks: u32,
    now: Now,
    todo: Vec<Do>,
}

impl Calls {
    pub fn shown(&self) -> Option<CallNow> {
        self.current.as_ref().map(Call::shown)
    }

    /// Quand rappeler `on` avec `Event::Tick`, sur l'horloge de `Now::tick`.
    pub fn next(&self) -> Option<u64> {
        let call = self.current.as_ref();
        let timers = call.map(|call| [call.deadline.map(|(at, _)| at), call.beat, call.retry]);
        timers.into_iter().flatten().chain([self.closing]).flatten().min()
    }

    pub fn on(&mut self, now: Now, event: Event) -> Vec<Do> {
        self.now = now;
        self.take(event);
        std::mem::take(&mut self.todo)
    }

    fn take(&mut self, event: Event) {
        match event {
            Event::Start { id, conversation, video } => self.start(id, conversation, video),
            Event::Heard(heard) => heard.into_iter().for_each(|heard| self.heard(heard)),
            Event::Answer { camera } => self.answer(camera),
            Event::Decline => {
                if self.stage() == Some(Stage::Ringing) {
                    self.decline();
                }
            }
            Event::HangUp => self.hang_up(),
            Event::Dismiss => {
                if self.stage() == Some(Stage::Over) {
                    self.forget();
                }
            }
            Event::ToggleMicro => self.toggle_micro(),
            Event::ToggleCamera => self.toggle_camera(),
            Event::SwitchCamera => self.switch_camera(),
            Event::Opened { ask, micro, camera } => self.opened(ask, micro, camera),
            Event::MicroLost => self.micro_lost(),
            Event::CameraLost => self.camera_lost(),
            Event::Described { call, sdp } => self.described(call, sdp),
            Event::Said { call, ok } => self.said(call, ok),
            Event::Link { call, state } => self.link(call, state),
            Event::Told { call, told } => self.told(call, told),
            Event::NetworkBack => self.restart(),
            Event::Gone(conversation) => {
                if self.current.as_ref().is_some_and(|call| call.conversation == conversation) {
                    self.quit();
                }
            }
            Event::Quit => self.quit(),
            Event::Tick => self.tick(),
        }
    }

    /// Celui qui sonne, ou est en cours.
    fn active(&mut self) -> Option<&mut Call> {
        self.current.as_mut().filter(|call| !call.is_over())
    }

    /// Celui-ci, s'il est en cours.
    fn this(&mut self, id: MessageId) -> Option<&mut Call> {
        self.active().filter(|call| call.id == id)
    }

    fn stage(&self) -> Option<Stage> {
        self.current.as_ref().map(|call| call.stage)
    }

    fn act(&mut self, act: CallAct) {
        self.todo.push(Do::Act(act));
    }

    fn say(&mut self, conversation: ConversationId, call: MessageId, signal: CallSignal) {
        self.todo.push(Do::Say { conversation, call, signal });
    }

    /// À l'ami de l'appel en cours.
    fn tell(&mut self, signal: CallSignal) {
        if let Some((conversation, id)) = self.active().map(|call| (call.conversation, call.id)) {
            self.say(conversation, id, signal);
        }
    }

    fn within(&mut self, delay: u64, reason: Reason) {
        let at = self.now.tick + delay;
        if let Some(call) = self.active() {
            call.deadline = Some((at, reason));
        }
    }

    fn forget(&mut self) {
        self.current = None;
        self.closing = None;
    }

    // ————— Le début

    fn start(&mut self, id: MessageId, conversation: ConversationId, video: bool) {
        if self.active().is_some() {
            return;
        }
        self.forget();
        self.current = Some(Call::new(id, conversation, video, None));
        self.open(Opening::Call { camera: video });
    }

    fn open(&mut self, opening: Opening) {
        self.asks += 1;
        let ask = self.asks;
        let Some(call) = self.active() else { return };
        call.opening = Some((ask, opening));
        let (micro, camera) = match opening {
            Opening::Call { camera } => (true, camera),
            Opening::Micro => (true, false),
            Opening::Camera | Opening::Other => (false, true),
        };
        let front = call.front != (opening == Opening::Other);
        if matches!(opening, Opening::Call { .. }) {
            call.problem = None;
        }
        self.act(CallAct::Open { ask, micro, camera, front });
    }

    fn opened(&mut self, ask: u32, micro: Option<CallProblem>, camera: bool) {
        let Some(call) = self.active() else {
            // Raccroché pendant qu'Android demandait l'autorisation.
            return self.act(CallAct::Release);
        };
        let Some((_, opening)) = call.opening.take_if(|(asked, _)| *asked == ask) else { return };
        match opening {
            Opening::Call { .. } if micro.is_some() => {
                call.problem = micro;
                self.act(CallAct::Release);
                // Il sonne toujours : la personne peut autoriser le micro et répondre.
                if let Some(call) = self.active().filter(|call| call.incoming) {
                    call.stage = Stage::Ringing;
                } else {
                    self.finish(Reason::Failed);
                }
            }
            Opening::Call { camera: wanted } => {
                call.has_micro = true;
                call.camera = camera;
                call.problem = (wanted && !camera).then_some(CallProblem::Camera);
                if call.incoming { self.accept() } else { self.connect() }
            }
            Opening::Micro if micro.is_some() => call.problem = micro,
            Opening::Micro => {
                call.has_micro = true;
                call.problem = None;
                call.micro = true;
                self.send();
            }
            Opening::Other if !camera => self.open(Opening::Camera),
            Opening::Other | Opening::Camera => {
                if opening == Opening::Other {
                    call.front = !call.front;
                }
                call.camera = camera;
                call.problem = (!camera).then_some(CallProblem::Camera);
                self.send();
            }
        }
    }

    /// Crée la liaison, avec ce qui est déjà ouvert.
    fn connect(&mut self) {
        let Some(call) = self.active() else { return };
        call.linked = true;
        let (id, sdp) = (call.id.to_string(), std::mem::take(&mut call.offer));
        let act = if call.incoming {
            CallAct::Answer { call: id, sdp }
        } else {
            CallAct::Offer { call: id }
        };
        self.act(act);
        self.send();
    }

    fn accept(&mut self) {
        if let Some(call) = self.active() {
            call.answered = true;
            self.connect();
        }
    }

    fn described(&mut self, id: MessageId, sdp: Option<String>) {
        let Some(call) = self.this(id) else { return };
        let Some(sdp) = sdp else {
            // Une relance ratée : la suivante y arrivera peut-être.
            if call.since.is_none() {
                self.end(Reason::Failed);
            } else if call.incoming {
                self.rebuilt(None);
            }
            return;
        };
        match (call.incoming, call.since) {
            (true, None) => {
                call.accepted = true;
                self.tell(CallSignal::Accept { sdp });
            }
            (true, Some(_)) => self.rebuilt(Some(sdp)),
            (false, Some(_)) => {
                if call.stage == Stage::Interrupted {
                    self.tell(CallSignal::Restart { sdp });
                }
            }
            (false, None) => self.ring(sdp),
        }
    }

    fn ring(&mut self, sdp: String) {
        let at = self.now.wall / 1_000;
        let Some(call) = self.active() else { return };
        if let Some(crossed) = call.crossed.take()
            && !self.finished.contains(&crossed.call)
        {
            return self.give_way(crossed);
        }
        let Some(call) = self.active() else { return };
        call.rang = true;
        let video = call.video;
        self.keep();
        self.tell(CallSignal::Ring { video, sdp, at });
    }

    fn said(&mut self, id: MessageId, ok: bool) {
        let Some(call) = self.this(id) else { return };
        match (call.stage, ok) {
            (Stage::Calling, true) => self.within(RING, Reason::NoAnswer),
            (Stage::Calling, false) => self.finish(Reason::Failed),
            (Stage::Connecting, true) if call.incoming => self.within(CONNECT, Reason::Failed),
            (Stage::Connecting, false) if call.incoming => self.end(Reason::Failed),
            _ => {}
        }
    }

    // ————— Ce que disent les autres

    fn heard(&mut self, heard: Heard) {
        let Heard { conversation, call: id, from_me, device, signal } = heard;
        if self.this(id).is_some() {
            if from_me {
                self.heard_from_me(device, &signal);
            } else {
                self.heard_from_friend(device, signal);
            }
            return;
        }
        match signal {
            CallSignal::Ring { video, sdp, at } if !from_me => {
                self.rung(Ring { call: id, conversation, device, video, sdp, at });
            }
            CallSignal::End => drop(self.finished.insert(id)),
            // Sa réponse a croisé notre fin.
            CallSignal::Accept { .. } if !from_me && self.left.contains(&id) => {
                self.say(conversation, id, CallSignal::End);
            }
            _ => {}
        }
    }

    fn rung(&mut self, ring: Ring) {
        let old = (self.now.wall / 1_000).saturating_sub(ring.at).saturating_abs() > OLD_SECONDS;
        if old || self.finished.contains(&ring.call) {
            return;
        }
        if let Some(call) = self.active().filter(|call| call.conversation == ring.conversation) {
            // Les deux s'appellent au même instant : le même des deux appels reste, vu des
            // deux côtés.
            if call.stage == Stage::Calling {
                if !call.rang {
                    call.crossed = Some(ring);
                    // Comparés écrits, comme le fait le site.
                } else if ring.call.to_string() < call.id.to_string() {
                    self.give_way(ring);
                }
                return;
            }
            // Son app s'est fermée puis rouverte : l'ancien appel est fini pour elle.
            if call.other == Some(ring.device) {
                self.finish(Reason::Ended);
            }
        }
        if self.active().is_some() {
            self.finished.insert(ring.call);
            return self.say(ring.conversation, ring.call, CallSignal::Busy);
        }
        self.forget();
        self.current = Some(Call::new(ring.call, ring.conversation, ring.video, Some(ring)));
        self.within(RING, Reason::Cancelled);
    }

    /// Abandonne notre appel pour répondre au sien, avec ce qui est déjà ouvert.
    fn give_way(&mut self, ring: Ring) {
        let Some(mut call) = self.current.take() else { return };
        // Ses autres appareils sonnent encore pour celui-ci.
        if call.rang {
            self.say(call.conversation, call.id, CallSignal::End);
        }
        self.todo.push(Do::Keep(None));
        if call.linked {
            self.act(CallAct::Close { call: call.id.to_string() });
        }
        self.finished.insert(call.id);
        self.left.insert(call.id);
        let mut new = Call::new(ring.call, ring.conversation, ring.video, Some(ring));
        new.stage = Stage::Connecting;
        (new.has_micro, new.micro) = (call.has_micro, call.micro);
        (new.camera, new.front, new.problem) = (call.camera, call.front, call.problem);
        new.opening = call.opening.take();
        self.current = Some(new);
        self.accept();
    }

    fn heard_from_me(&mut self, device: DeviceId, signal: &CallSignal) {
        let Some(call) = self.active().filter(|call| call.incoming) else { return };
        match signal {
            CallSignal::Accept { .. } if call.answered => drop(call.rivals.insert(device)),
            CallSignal::Accept { .. } | CallSignal::Decline | CallSignal::Busy
                if !call.answered =>
            {
                self.finish(Reason::Elsewhere);
            }
            _ => {}
        }
    }

    fn heard_from_friend(&mut self, device: DeviceId, signal: CallSignal) {
        let Some(call) = self.active() else { return };
        if call.stage == Stage::Calling {
            if !call.rang {
                return;
            }
            match signal {
                CallSignal::Decline => self.end(Reason::Declined),
                CallSignal::Busy => self.end(Reason::Busy),
                CallSignal::Accept { sdp } => {
                    call.other = Some(device);
                    call.stage = Stage::Connecting;
                    let id = call.id.to_string();
                    self.tell(CallSignal::Taken { device });
                    self.within(CONNECT, Reason::Failed);
                    self.act(CallAct::Accept { call: id, sdp });
                }
                _ => {}
            }
            return;
        }
        if call.other != Some(device) {
            return;
        }
        match signal {
            CallSignal::End if call.stage == Stage::Interrupted => self.finish(Reason::Lost),
            // Il avait répondu, puis son app a renoncé.
            CallSignal::End if call.since.is_none() && !call.incoming => {
                self.finish(Reason::Failed);
            }
            CallSignal::End if call.since.is_none() => self.finish(Reason::Cancelled),
            CallSignal::End => self.finish(Reason::Ended),
            // Sans avoir répondu : c'est un autre appareil, ou cette app avant d'être
            // rouverte.
            CallSignal::Taken { device }
                if call.incoming && (!call.answered || call.rivals.contains(&device)) =>
            {
                self.finish(Reason::Elsewhere);
            }
            CallSignal::Restart { sdp } if call.incoming && call.since.is_some() => {
                call.offered = Some(sdp);
                self.rebuild();
            }
            CallSignal::Restarted { sdp } if !call.incoming && call.since.is_some() => {
                let id = call.id.to_string();
                self.act(CallAct::Accept { call: id, sdp });
            }
            _ => {}
        }
    }

    // ————— La liaison

    fn link(&mut self, id: MessageId, state: LinkState) {
        let now = self.now;
        let Some(call) = self.this(id) else { return };
        match state {
            LinkState::Connected => {
                (call.deadline, call.retry, call.down_since) = (None, None, None);
                call.since.get_or_insert(now.wall);
                call.stage = Stage::Talking;
                if !call.incoming {
                    call.beat = Some(now.tick + KEEP);
                    self.keep();
                }
            }
            LinkState::Lost if call.since.is_none() => self.end(Reason::Failed),
            _ if call.stage == Stage::Talking => {
                call.stage = Stage::Interrupted;
                call.down_since = Some(now.wall);
                self.within(COMEBACK, Reason::Lost);
                self.restart();
            }
            _ => {}
        }
    }

    fn told(&mut self, id: MessageId, told: LinkTold) {
        let Some(call) = self.this(id) else { return };
        match told {
            LinkTold::Media { micro, camera } => call.friend = (micro, camera),
            LinkTold::Bye if call.since.is_some() => self.finish(Reason::Ended),
            LinkTold::Bye => {}
        }
    }

    /// Refait la liaison. L'appelant seul le propose : deux offres se croiseraient.
    fn restart(&mut self) {
        let at = self.now.tick + RETRY;
        let Some(call) = self.active() else { return };
        if !call.incoming && call.stage == Stage::Interrupted {
            call.retry = Some(at);
            let call = call.id.to_string();
            self.act(CallAct::Restart { call });
        }
    }

    /// Répond à l'offre la plus récente : les autres ont été abandonnées.
    fn rebuild(&mut self) {
        let Some(call) = self.active().filter(|call| !call.rebuilding) else { return };
        let Some(sdp) = call.offered.take() else { return };
        call.rebuilding = true;
        let call = call.id.to_string();
        self.act(CallAct::Answer { call, sdp });
    }

    fn rebuilt(&mut self, sdp: Option<String>) {
        if let Some(call) = self.active() {
            call.rebuilding = false;
        }
        if let Some(sdp) = sdp {
            self.tell(CallSignal::Restarted { sdp });
        }
        self.rebuild();
    }

    // ————— Ce que fait la personne

    fn answer(&mut self, camera: bool) {
        if let Some(call) = self.active().filter(|call| call.stage == Stage::Ringing) {
            call.stage = Stage::Connecting;
            self.open(Opening::Call { camera });
        }
    }

    fn decline(&mut self) {
        self.tell(CallSignal::Decline);
        self.finish(Reason::Ended);
    }

    fn hang_up(&mut self) {
        // Même pendant qu'Android demande l'autorisation : l'ami attend.
        let Some(call) = self.active() else { return };
        match (call.incoming && !call.answered, call.stage) {
            (true, _) => self.decline(),
            (false, Stage::Calling) => self.end(Reason::Cancelled),
            _ => self.end(Reason::Ended),
        }
    }

    fn toggle_micro(&mut self) {
        let Some(call) = self.active() else { return };
        if !call.micro && !call.has_micro {
            // Perdu en route. Couper, en revanche, n'attend jamais.
            if call.opening.is_none() {
                self.open(Opening::Micro);
            }
            return;
        }
        call.micro = !call.micro;
        self.send();
    }

    fn toggle_camera(&mut self) {
        let Some(call) = self.active().filter(|call| call.opening.is_none()) else { return };
        if call.camera {
            call.camera = false;
            self.act(CallAct::CloseCamera);
            self.send();
        } else {
            self.open(Opening::Camera);
        }
    }

    /// De la caméra avant à la caméra arrière.
    fn switch_camera(&mut self) {
        if self.active().is_some_and(|call| call.camera && call.opening.is_none()) {
            self.open(Opening::Other);
        }
    }

    fn micro_lost(&mut self) {
        let Some(call) = self.active() else { return };
        call.has_micro = false;
        if call.micro {
            call.micro = false;
            call.problem = Some(CallProblem::MicroBusy);
            self.send();
        }
    }

    fn camera_lost(&mut self) {
        let Some(call) = self.active().filter(|call| call.camera) else { return };
        call.camera = false;
        call.problem = Some(CallProblem::Camera);
        self.act(CallAct::CloseCamera);
        self.send();
    }

    /// Ce qui part, et ce que l'ami en sait.
    fn send(&mut self) {
        let Some(call) = self.active().filter(|call| call.linked) else { return };
        let (micro, camera) = (call.micro, call.camera);
        let call = call.id.to_string();
        self.act(CallAct::Send { call, micro, camera });
    }

    // ————— La fin

    /// Termine, et le dit à l'ami s'il est au courant de cet appel.
    fn end(&mut self, reason: Reason) {
        let Some(call) = self.active() else { return };
        if call.incoming && call.answered && !call.accepted {
            // Pour lui et nos autres appareils, ça sonne encore.
            self.tell(CallSignal::Decline);
        } else if if call.incoming { call.answered } else { call.rang } {
            self.tell(CallSignal::End);
        }
        self.finish(reason);
    }

    fn finish(&mut self, reason: Reason) {
        let now = self.now;
        let Some(call) = self.active() else { return };
        call.stage = Stage::Over;
        call.reason = Some(reason);
        (call.deadline, call.beat, call.retry) = (None, None, None);
        (call.camera, call.has_micro, call.opening) = (false, false, None);
        let (id, conversation, incoming) = (call.id, call.conversation, call.incoming);
        let (video, since, linked) = (call.video, call.since, call.linked);
        let until = call.down_since.unwrap_or(now.wall);
        let logged = !incoming && call.rang;
        let crossed = call.crossed.take();
        // Il sonnait encore : il n'y a rien à expliquer.
        let silent = reason == Reason::Elsewhere || (incoming && !call.answered);
        // Pourquoi il n'a pas commencé reste à lire.
        let brief = since.is_some() || matches!(call.problem, None | Some(CallProblem::Camera));

        if linked {
            self.act(CallAct::Close { call: id.to_string() });
        }
        self.act(CallAct::Release);
        if logged {
            // Seul l'appelant l'écrit : il n'y en a qu'une.
            let outcome = match (since, reason) {
                (Some(from), _) => talked(from, until),
                (None, Reason::Declined) => Outcome::Declined,
                _ => Outcome::Missed,
            };
            self.todo.push(Do::Log { conversation, call: id, video, outcome });
            self.todo.push(Do::Keep(None));
        }
        self.finished.insert(id);
        if !incoming {
            self.left.insert(id);
        }
        if silent {
            self.forget();
        } else if brief {
            self.closing = Some(now.tick + OVER);
        }
        // Le sien attendait que le nôtre sonne : c'est à lui de sonner.
        if let Some(crossed) = crossed {
            self.rung(crossed);
        }
    }

    fn quit(&mut self) {
        // Raccrocher peut laisser sonner l'appel que l'ami passait en même temps.
        while self.active().is_some() {
            self.hang_up();
        }
        self.forget();
    }

    fn keep(&mut self) {
        let wall = self.now.wall;
        let Some(call) = self.active() else { return };
        let kept = KeptCall {
            conversation: call.conversation,
            call: call.id,
            video: call.video,
            answered_at: call.since,
            last_seen: call.down_since.unwrap_or(wall),
        };
        self.todo.push(Do::Keep(Some(kept)));
    }

    fn tick(&mut self) {
        let tick = self.now.tick;
        let due = |at: &mut u64| *at <= tick;
        if self.closing.take_if(due).is_some() {
            return self.forget();
        }
        let Some(call) = self.active() else { return };
        if let Some((_, reason)) = call.deadline.take_if(|(at, _)| *at <= tick) {
            return self.end(reason);
        }
        if let Some(at) = call.beat.as_mut().filter(|at| **at <= tick) {
            *at = tick + KEEP;
            self.keep();
        }
        if self.active().is_some_and(|call| call.retry.take_if(due).is_some()) {
            self.restart();
        }
    }
}

#[cfg(test)]
mod tests;
