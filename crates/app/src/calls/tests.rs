//! Le déroulement des appels, avec de faux réseaux et une fausse horloge. Les mêmes
//! essais que `web/tests/core/call.test.ts`.

use std::collections::VecDeque;

use super::*;

struct Phone {
    account: &'static str,
    device: DeviceId,
    calls: Calls,
    online: bool,
    said: Vec<&'static str>,
    lines: Vec<(MessageId, bool, Outcome)>,
    kept: Option<KeptCall>,
    micro: bool,
    camera: bool,
    /// Ce que répond Android à qui demande le micro ou la caméra.
    refuses: (Option<CallProblem>, bool),
    /// Android demande encore à la personne.
    asking: bool,
    asked: Vec<(u32, bool, bool)>,
}

/// Une liaison qui s'établit dès que l'appelant a la réponse.
struct Link {
    phone: usize,
    call: MessageId,
    friend: Option<usize>,
    telling: Option<LinkTold>,
    connected: bool,
    closed: bool,
}

type Said = (MessageId, ConversationId, CallSignal);

struct World {
    phones: Vec<Phone>,
    links: Vec<Link>,
    queue: VecDeque<(u64, usize, Event)>,
    /// Les signaux qui attendent encore d'être livrés.
    held: Option<Vec<(usize, Event)>>,
    last: Option<(usize, Said)>,
    works: bool,
    tick: u64,
    wall: i64,
    ids: u8,
}

const HOUR: i64 = 3_600_000;

fn friends(one: &str, other: &str) -> ConversationId {
    let mut both = [one, other];
    both.sort_unstable();
    let mut bytes = [0; 16];
    bytes[..7].copy_from_slice(both.join("+").as_bytes());
    ConversationId::from_bytes(bytes)
}

fn between(id: ConversationId, account: &str) -> bool {
    String::from_utf8_lossy(id.as_bytes()).contains(account)
}

fn kind(signal: &CallSignal) -> &'static str {
    match signal {
        CallSignal::Ring { .. } => "ring",
        CallSignal::Accept { .. } => "accept",
        CallSignal::Taken { .. } => "taken",
        CallSignal::Decline => "decline",
        CallSignal::Busy => "busy",
        CallSignal::End => "end",
        CallSignal::Restart { .. } => "restart",
        CallSignal::Restarted { .. } => "restarted",
        _ => "autre",
    }
}

impl World {
    fn new(accounts: &[&'static str]) -> Self {
        let mut world = Self {
            phones: Vec::new(),
            links: Vec::new(),
            queue: VecDeque::new(),
            held: None,
            last: None,
            works: true,
            tick: 1_000,
            wall: 1_800_000_000_000,
            ids: 0,
        };
        for account in accounts {
            world.phone(account);
        }
        world
    }

    fn phone(&mut self, account: &'static str) -> usize {
        let index = self.phones.len();
        self.phones.push(Phone {
            account,
            device: DeviceId::from_bytes([index as u8 + 1; 16]),
            calls: Calls::default(),
            online: true,
            said: Vec::new(),
            lines: Vec::new(),
            kept: None,
            micro: false,
            camera: false,
            refuses: (None, false),
            asking: false,
            asked: Vec::new(),
        });
        index
    }

    fn id(&mut self) -> MessageId {
        self.ids += 1;
        // Ni croissants, ni décroissants.
        MessageId::from_bytes([
            self.ids.wrapping_mul(97),
            self.ids,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ])
    }

    fn start(&mut self, phone: usize, friend: &str, video: bool) -> MessageId {
        let (id, conversation) = (self.id(), friends(self.phones[phone].account, friend));
        self.on(phone, Event::Start { id, conversation, video });
        id
    }

    fn on(&mut self, phone: usize, event: Event) {
        let now = Now { tick: self.tick, wall: self.wall };
        for todo in self.phones[phone].calls.on(now, event) {
            self.perform(phone, todo);
        }
    }

    fn soon(&mut self, phone: usize, event: Event) {
        self.queue.push_back((self.tick, phone, event));
    }

    fn perform(&mut self, at: usize, todo: Do) {
        match todo {
            Do::Act(act) => self.act(at, act),
            Do::Keep(kept) => self.phones[at].kept = kept,
            Do::Log { call, video, outcome, .. } => {
                self.phones[at].lines.push((call, video, outcome));
            }
            Do::Say { conversation, call, signal } => {
                let answers = matches!(signal, CallSignal::Ring { .. } | CallSignal::Accept { .. });
                let ok = self.phones[at].online;
                if ok {
                    self.phones[at].said.push(kind(&signal));
                    self.deliver(at, (call, conversation, signal));
                }
                if answers {
                    self.soon(at, Event::Said { call, ok });
                }
            }
        }
    }

    /// Tous les appareils des deux comptes entendent tout, sauf le leur.
    fn deliver(&mut self, from: usize, said: Said) {
        self.last = Some((from, said.clone()));
        for to in 0..self.phones.len() {
            if to != from && between(said.1, self.phones[to].account) {
                let event = self.hear(from, to, &said);
                match &mut self.held {
                    Some(held) => held.push((to, event)),
                    None => self.queue.push_back((self.tick + 1, to, event)),
                }
            }
        }
    }

    fn hear(&self, from: usize, to: usize, (call, conversation, signal): &Said) -> Event {
        Event::Heard(vec![Heard {
            conversation: *conversation,
            call: *call,
            from_me: self.phones[from].account == self.phones[to].account,
            device: self.phones[from].device,
            signal: signal.clone(),
        }])
    }

    fn release(&mut self) {
        for (to, event) in self.held.take().unwrap_or_default() {
            self.on(to, event);
        }
    }

    fn act(&mut self, at: usize, act: CallAct) {
        let parse = |id: &str| id.parse::<MessageId>().unwrap();
        match act {
            CallAct::Open { ask, micro, camera, .. } => {
                self.phones[at].asked.push((ask, micro, camera));
                if !self.phones[at].asking {
                    self.allow(at);
                }
            }
            CallAct::CloseCamera => self.phones[at].camera = false,
            CallAct::Release => {
                let phone = &mut self.phones[at];
                (phone.micro, phone.camera) = (false, false);
                phone.asked.clear();
            }
            CallAct::Offer { call } => {
                let call = parse(&call);
                self.link(at, call);
                self.describe(at, call);
            }
            CallAct::Answer { call, sdp } => {
                let call = parse(&call);
                let friend = self.named(&sdp);
                let mine = self.mine(at, call).unwrap_or_else(|| self.link(at, call));
                self.links[mine].friend = friend;
                match friend {
                    Some(_) => self.describe(at, call),
                    None => self.soon(at, Event::Described { call, sdp: None }),
                }
            }
            CallAct::Accept { call, sdp } => {
                let call = parse(&call);
                let Some(friend) = self.named(&sdp) else {
                    return self.soon(at, Event::Described { call, sdp: None });
                };
                if !self.works {
                    return;
                }
                let mine = self.mine(at, call).unwrap();
                self.links[mine].friend = Some(friend);
                self.links[friend].friend = Some(mine);
                for link in [mine, friend] {
                    self.links[link].connected = true;
                    self.on_link(link, LinkState::Connected);
                }
                for link in [mine, friend] {
                    self.tell(link);
                }
            }
            CallAct::Restart { call } => self.describe(at, parse(&call)),
            CallAct::Send { call, micro, camera } => {
                let mine = self.mine(at, parse(&call)).unwrap();
                self.links[mine].telling = Some(LinkTold::Media { micro, camera });
                self.tell(mine);
            }
            CallAct::Close { call } => {
                let mine = self.mine(at, parse(&call)).unwrap();
                self.links[mine].telling = Some(LinkTold::Bye);
                self.tell(mine);
                self.links[mine].closed = true;
            }
        }
    }

    fn link(&mut self, phone: usize, call: MessageId) -> usize {
        let new =
            Link { phone, call, friend: None, telling: None, connected: false, closed: false };
        self.links.push(new);
        self.links.len() - 1
    }

    fn mine(&self, phone: usize, call: MessageId) -> Option<usize> {
        self.links.iter().position(|link| link.phone == phone && link.call == call)
    }

    fn named(&self, sdp: &str) -> Option<usize> {
        sdp.strip_prefix("sdp-")?.parse().ok().filter(|link| *link < self.links.len())
    }

    fn describe(&mut self, at: usize, call: MessageId) {
        let sdp = format!("sdp-{}", self.mine(at, call).unwrap());
        self.soon(at, Event::Described { call, sdp: Some(sdp) });
    }

    fn on_link(&mut self, link: usize, state: LinkState) {
        let Link { phone, call, closed, .. } = self.links[link];
        if !closed {
            self.soon(phone, Event::Link { call, state });
        }
    }

    fn tell(&mut self, link: usize) {
        let Link { friend, telling, connected, closed, .. } = self.links[link];
        if let (true, false, Some(friend), Some(told)) = (connected, closed, friend, telling)
            && !self.links[friend].closed
        {
            let (phone, call) = (self.links[friend].phone, self.links[friend].call);
            self.soon(phone, Event::Told { call, told });
        }
    }

    /// Android répond à tout ce qui attend.
    fn allow(&mut self, at: usize) {
        self.phones[at].asking = false;
        for (ask, micro, camera) in std::mem::take(&mut self.phones[at].asked) {
            let phone = &mut self.phones[at];
            let refused = phone.refuses.0.filter(|_| micro);
            phone.micro |= micro && refused.is_none();
            let camera = camera && refused.is_none() && !phone.refuses.1;
            phone.camera |= camera;
            self.soon(at, Event::Opened { ask, micro: refused, camera });
        }
    }

    fn advance(&mut self, by: u64) {
        let end = self.tick + by;
        loop {
            let first = self.queue.iter().enumerate().min_by_key(|(at, (when, ..))| (*when, *at));
            let first = first.map(|(at, (when, ..))| (*when, at));
            let timer =
                (0..self.phones.len()).filter_map(|at| Some((self.phones[at].calls.next()?, at)));
            let timer = timer.min();
            let queued = first.is_some_and(|(when, _)| timer.is_none_or(|(at, _)| when <= at));
            let Some(when) = (if queued { first } else { timer }).filter(|(when, _)| *when <= end)
            else {
                break;
            };
            self.wall += when.0.saturating_sub(self.tick) as i64;
            self.tick = self.tick.max(when.0);
            if queued {
                let (_, phone, event) = self.queue.remove(when.1).unwrap();
                self.on(phone, event);
            } else {
                self.on(when.1, Event::Tick);
            }
        }
        self.wall += (end - self.tick) as i64;
        self.tick = end;
    }

    fn settle(&mut self) {
        self.advance(50);
    }

    fn seconds(&mut self, count: u64) {
        self.advance(count * SECOND);
    }

    fn now(&self, phone: usize) -> Option<CallNow> {
        self.phones[phone].calls.shown()
    }

    fn call(&self, phone: usize) -> CallNow {
        self.now(phone).expect("un appel")
    }

    fn stages<const N: usize>(&self, phones: [usize; N]) -> [Option<Stage>; N] {
        phones.map(|phone| self.phones[phone].calls.stage())
    }

    fn ending(&self, phone: usize) -> (Stage, Option<Reason>) {
        let call = self.call(phone);
        (call.stage, call.reason)
    }

    /// Les micros et les caméras ouverts, partout.
    fn open(&self) -> usize {
        self.phones.iter().map(|phone| usize::from(phone.micro) + usize::from(phone.camera)).sum()
    }

    fn outcomes(&self, phone: usize) -> Vec<Outcome> {
        self.phones[phone].lines.iter().map(|(_, _, outcome)| *outcome).collect()
    }

    /// La liaison entre les deux appareils tombe.
    fn cut(&mut self) {
        for link in 0..self.links.len() {
            self.links[link].connected = false;
            self.on_link(link, LinkState::Interrupted);
        }
        self.advance(0);
    }

    fn answer(&mut self, phone: usize, camera: bool) {
        self.on(phone, Event::Answer { camera });
    }

    fn hang_up(&mut self, phone: usize) {
        self.on(phone, Event::HangUp);
    }
}

const LEA: usize = 0;
const ZOE: usize = 1;
const TALKING: [Option<Stage>; 2] = [Some(Stage::Talking); 2];

fn talking() -> World {
    let mut world = World::new(&["lea", "zoe"]);
    world.start(LEA, "zoe", false);
    world.settle();
    world.answer(ZOE, false);
    world.settle();
    assert_eq!(world.stages([LEA, ZOE]), TALKING);
    world
}

#[test]
fn call_answer_talk_hang_up() {
    for first in [LEA, ZOE] {
        let mut world = World::new(&["lea", "zoe"]);
        let id = world.start(LEA, "zoe", false);
        assert_eq!(world.call(LEA).stage, Stage::Calling);
        world.settle();
        let ringing = world.call(ZOE);
        assert_eq!((ringing.stage, ringing.incoming, ringing.video), (Stage::Ringing, true, false));
        // Rien ne part de chez Zoé tant qu'elle n'a pas répondu.
        assert_eq!((world.open(), world.links.len(), world.phones[ZOE].said.len()), (1, 1, 0));
        world.seconds(10);
        world.answer(ZOE, false);
        world.settle();
        assert_eq!((world.stages([LEA, ZOE]), world.open()), (TALKING, 2));
        assert_eq!(world.phones[LEA].kept.as_ref().unwrap().call, id);
        world.seconds(65);
        let kept = world.phones[LEA].kept.clone().unwrap();
        assert!(kept.last_seen - kept.answered_at.unwrap() > 55_000);

        world.hang_up(first);
        world.settle();
        for phone in [LEA, ZOE] {
            assert_eq!(world.ending(phone), (Stage::Over, Some(Reason::Ended)));
        }
        assert_eq!(world.open(), 0);
        assert_eq!(world.outcomes(LEA), [Outcome::Answered { seconds: 65 }]);
        assert!(world.phones[ZOE].lines.is_empty() && world.phones[LEA].kept.is_none());
        world.seconds(5);
        assert_eq!((world.now(LEA), world.now(ZOE)), (None, None));
    }
}

#[test]
fn decline_no_answer_cancel() {
    for reason in [Reason::Declined, Reason::NoAnswer, Reason::Cancelled] {
        let mut world = World::new(&["lea", "zoe"]);
        let id = world.start(LEA, "zoe", true);
        world.settle();
        assert_eq!(world.open(), 2);
        match reason {
            Reason::Declined => world.on(ZOE, Event::Decline),
            Reason::NoAnswer => world.seconds(45),
            _ => world.hang_up(LEA),
        }
        world.settle();
        assert_eq!(world.ending(LEA), (Stage::Over, Some(reason)));
        assert_eq!((world.now(ZOE), world.open()), (None, 0));
        assert!(world.phones[LEA].kept.is_none());
        let outcome = if reason == Reason::Declined { Outcome::Declined } else { Outcome::Missed };
        assert_eq!(world.phones[LEA].lines, [(id, true, outcome)]);
    }
}

#[test]
fn the_first_device_to_answer_wins() {
    let mut world = World::new(&["lea", "zoe", "zoe", "zoe"]);
    let (phone, tablet, laptop) = (1, 2, 3);
    world.start(LEA, "zoe", false);
    world.settle();
    // Les deux répondent avant d'avoir entendu l'autre.
    world.held = Some(Vec::new());
    world.answer(phone, false);
    world.answer(tablet, false);
    world.settle();
    assert_eq!(world.stages([phone, tablet]), [Some(Stage::Connecting); 2]);
    world.release();
    world.settle();
    assert_eq!(world.stages([LEA, phone]), TALKING);
    assert_eq!((world.now(tablet), world.now(laptop), world.open()), (None, None, 2));
    // Qui se tait n'a rien raccroché.
    assert_eq!(world.phones[tablet].said, ["accept"]);
    world.seconds(30);
    assert_eq!(world.stages([LEA, phone]), TALKING);

    // Un refus vaut pour tous les appareils de la personne.
    world.hang_up(LEA);
    world.seconds(5);
    world.start(LEA, "zoe", false);
    world.settle();
    world.on(laptop, Event::Decline);
    world.settle();
    assert_eq!(world.stages([phone, tablet, laptop]), [None; 3]);
}

#[test]
fn answering_while_the_caller_hangs_up_ends_on_both_sides() {
    let mut world = World::new(&["lea", "zoe"]);
    world.start(LEA, "zoe", false);
    world.settle();
    world.held = Some(Vec::new());
    world.hang_up(LEA);
    world.answer(ZOE, false);
    world.settle();
    world.release();
    world.settle();
    for phone in [LEA, ZOE] {
        assert_eq!(world.ending(phone), (Stage::Over, Some(Reason::Cancelled)));
    }
    assert_eq!(world.open(), 0);
    assert_eq!(world.outcomes(LEA), [Outcome::Missed]);

    // La fin s'est perdue : la réponse apprend quand même que c'est fini.
    world.seconds(5);
    world.start(LEA, "zoe", false);
    world.settle();
    world.phones[LEA].online = false;
    world.hang_up(LEA);
    world.settle();
    world.phones[LEA].online = true;
    world.answer(ZOE, false);
    world.settle();
    assert_eq!((world.call(ZOE).stage, world.open()), (Stage::Over, 0));
}

#[test]
fn two_friends_calling_each_other_get_one_call() {
    // Au même instant : les deux ont sonné. Plusieurs fois, car le plus petit numéro gagne.
    for round in 0..6 {
        let mut world = World::new(&["lea", "zoe", "zoe"]);
        world.ids = round * 2;
        world.held = Some(Vec::new());
        world.start(LEA, "zoe", true);
        world.start(ZOE, "lea", false);
        world.settle();
        world.release();
        world.settle();
        assert_eq!(world.stages([LEA, ZOE, 2]), [TALKING[0], TALKING[1], None]);
        assert_eq!(world.call(LEA).id, world.call(ZOE).id);
        assert_eq!((world.call(LEA).camera, world.call(ZOE).camera), (true, false));
        assert_eq!(world.open(), 3);
        world.hang_up(ZOE);
        world.settle();
        assert_eq!(world.phones[LEA].lines.len() + world.phones[ZOE].lines.len(), 1);
        assert!(world.phones.iter().all(|phone| !phone.said.contains(&"busy")));
        assert_eq!(world.open(), 0);
    }

    // L'une sonne pendant que l'autre cherche encore son micro.
    let mut world = World::new(&["lea", "zoe"]);
    world.phones[ZOE].asking = true;
    world.start(ZOE, "lea", false);
    world.start(LEA, "zoe", false);
    world.settle();
    assert_eq!(world.call(ZOE).stage, Stage::Calling);
    world.allow(ZOE);
    world.settle();
    assert_eq!((world.stages([LEA, ZOE]), world.open()), (TALKING, 2));
    assert_eq!(world.phones[ZOE].said, ["accept"]);
}

#[test]
fn both_apps_keep_the_same_of_two_crossed_calls() {
    // Le site compare les numéros écrits, où « - » passe avant les lettres : en comparant
    // les octets, chacun garderait un autre appel.
    let mut world = World::new(&["lea", "zoe"]);
    let written_first = MessageId::from_bytes([0xF8; 16]);
    let smaller = MessageId::from_bytes([0; 16]);
    assert!(written_first.to_string() < smaller.to_string());
    world.held = Some(Vec::new());
    let conversation = friends("lea", "zoe");
    world.on(LEA, Event::Start { id: smaller, conversation, video: false });
    world.on(ZOE, Event::Start { id: written_first, conversation, video: false });
    world.settle();
    world.release();
    world.settle();
    assert_eq!(world.call(LEA).id, written_first.to_string());
}

#[test]
fn a_third_person_hears_that_the_line_is_busy() {
    let mut world = talking();
    let max = world.phone("max");
    world.start(max, "zoe", false);
    world.settle();
    assert_eq!(world.ending(max), (Stage::Over, Some(Reason::Busy)));
    assert_eq!(world.outcomes(max), [Outcome::Missed]);
    assert_eq!(world.stages([LEA, ZOE]), TALKING);
    // Et on ne peut pas en commencer un autre.
    world.start(ZOE, "max", false);
    assert_eq!(world.call(ZOE).conversation, friends("lea", "zoe").to_string());
}

#[test]
fn a_friend_whose_app_closed_can_call_again() {
    let mut world = talking();
    // L'app de Léa s'est fermée d'un coup, puis rouverte.
    world.phones[LEA].calls = Calls::default();
    world.start(LEA, "zoe", false);
    world.settle();
    assert_eq!(world.call(ZOE).stage, Stage::Ringing);
    world.answer(ZOE, false);
    world.settle();
    assert_eq!(world.stages([LEA, ZOE]), TALKING);
}

fn heard(world: &World, call: MessageId, from: usize, signal: CallSignal, from_me: bool) -> Heard {
    let (conversation, device) = (friends("lea", "zoe"), world.phones[from].device);
    Heard { conversation, call, from_me, device, signal }
}

#[test]
fn an_old_ring_stays_silent() {
    let mut world = World::new(&["lea", "zoe"]);
    let at = world.wall / 1_000;
    let ring = CallSignal::Ring { video: false, sdp: "sdp-0".into(), at };
    let id = world.id();
    let ring = heard(&world, id, LEA, ring, false);
    let end = heard(&world, id, LEA, CallSignal::End, false);
    for late in [vec![ring.clone(), end.clone()], vec![end, ring.clone()], vec![ring]] {
        world.on(ZOE, Event::Heard(late));
        assert_eq!(world.now(ZOE), None);
    }
    assert!(world.phones[ZOE].said.is_empty());
}

#[test]
fn signals_in_the_wrong_order_or_twice_do_nothing() {
    let mut world = talking();
    let id: MessageId = world.call(LEA).id.parse().unwrap();
    let sdp = || "x".to_owned();
    let strange = [
        CallSignal::Ring { video: false, sdp: sdp(), at: world.wall / 1_000 },
        CallSignal::Accept { sdp: sdp() },
        CallSignal::Decline,
        CallSignal::Busy,
        CallSignal::Taken { device: DeviceId::from_bytes([9; 16]) },
    ];
    for signal in strange {
        for from_me in [false, true] {
            for (to, from) in [(LEA, ZOE), (ZOE, LEA)] {
                let event = heard(&world, id, from, signal.clone(), from_me);
                world.on(to, Event::Heard(vec![event]));
            }
        }
    }
    // Un autre appareil de l'ami ne peut pas raccrocher pour lui.
    for (to, from) in [(LEA, ZOE), (ZOE, LEA)] {
        let mut end = heard(&world, id, from, CallSignal::End, false);
        end.device = DeviceId::from_bytes([9; 16]);
        world.on(to, Event::Heard(vec![end]));
    }
    let unknown = world.id();
    let accept = CallSignal::Accept { sdp: sdp() };
    for signal in [accept.clone(), CallSignal::Decline, CallSignal::Busy, CallSignal::End] {
        let event = heard(&world, unknown, ZOE, signal, false);
        world.on(LEA, Event::Heard(vec![event]));
    }
    world.settle();
    assert_eq!(world.stages([LEA, ZOE]), TALKING);
    assert_eq!(world.phones[LEA].said, ["ring", "taken"]);

    // Une réponse illisible ne laisse pas l'appel en suspens.
    let mut world = World::new(&["lea", "zoe"]);
    let id = world.start(LEA, "zoe", false);
    world.settle();
    let accept = heard(&world, id, ZOE, accept, false);
    world.on(LEA, Event::Heard(vec![accept]));
    world.settle();
    assert_eq!(world.ending(LEA), (Stage::Over, Some(Reason::Failed)));
}

#[test]
fn no_microphone_no_ring() {
    let mut world = World::new(&["lea", "zoe"]);
    for problem in [CallProblem::MicroRefused, CallProblem::MicroBusy] {
        world.phones[LEA].refuses.0 = Some(problem);
        world.start(LEA, "zoe", true);
        world.settle();
        assert_eq!(world.ending(LEA), (Stage::Over, Some(Reason::Failed)));
        assert_eq!(world.call(LEA).problem, Some(problem));
        assert!(world.phones[LEA].said.is_empty() && world.phones[LEA].lines.is_empty());
        assert_eq!(world.now(ZOE), None);
        // C'est à lire : ça ne disparaît pas tout seul.
        world.seconds(10);
        assert!(world.now(LEA).is_some());
        world.on(LEA, Event::Dismiss);
        assert_eq!(world.now(LEA), None);
    }

    // Chez l'appelé, ça sonne encore : il peut autoriser le micro, ou refuser.
    world.phones[LEA].refuses.0 = None;
    world.start(LEA, "zoe", false);
    world.settle();
    world.phones[ZOE].refuses.0 = Some(CallProblem::MicroRefused);
    world.answer(ZOE, false);
    world.settle();
    let call = world.call(ZOE);
    assert_eq!((call.stage, call.problem), (Stage::Ringing, Some(CallProblem::MicroRefused)));
    world.phones[ZOE].refuses.0 = None;
    world.answer(ZOE, false);
    world.settle();
    assert_eq!((world.call(ZOE).stage, world.call(ZOE).problem), (Stage::Talking, None));
}

#[test]
fn no_camera_the_call_goes_on() {
    let mut world = World::new(&["lea", "zoe"]);
    world.phones[LEA].refuses.1 = true;
    world.phones[ZOE].refuses.1 = true;
    world.start(LEA, "zoe", true);
    world.settle();
    let call = world.call(LEA);
    let refused = Some(CallProblem::Camera);
    assert_eq!((call.stage, call.camera, call.problem), (Stage::Calling, false, refused));
    assert!(world.call(ZOE).video);
    world.answer(ZOE, true);
    world.settle();
    let call = world.call(ZOE);
    assert_eq!((call.stage, call.camera, call.problem), (Stage::Talking, false, refused));
    world.phones[ZOE].refuses.1 = false;
    world.on(ZOE, Event::ToggleCamera);
    world.settle();
    assert_eq!((world.call(ZOE).camera, world.call(ZOE).problem), (true, None));
    let friend = |world: &World| (world.call(LEA).friend_micro, world.call(LEA).friend_camera);
    assert_eq!(friend(&world), (true, true));
    world.on(ZOE, Event::SwitchCamera);
    world.settle();
    let call = world.call(ZOE);
    assert_eq!((call.front, call.camera, world.open()), (false, true, 3));
    // L'autre refuse : la première revient.
    world.phones[ZOE].asking = true;
    world.phones[ZOE].refuses.1 = true;
    world.on(ZOE, Event::SwitchCamera);
    world.phones[ZOE].camera = false;
    world.allow(ZOE);
    world.phones[ZOE].refuses.1 = false;
    world.settle();
    let call = world.call(ZOE);
    assert_eq!((call.front, call.camera, call.problem, world.open()), (false, true, None, 3));
    world.on(ZOE, Event::ToggleCamera);
    world.on(ZOE, Event::ToggleMicro);
    world.settle();
    assert_eq!((friend(&world), world.open()), ((false, false), 2));
    world.on(ZOE, Event::ToggleMicro);
    world.settle();
    assert_eq!(friend(&world), (true, false));
}

#[test]
fn a_call_that_cannot_connect_gives_up() {
    let mut world = World::new(&["lea", "zoe"]);
    world.works = false;
    world.start(LEA, "zoe", false);
    world.settle();
    world.answer(ZOE, false);
    world.settle();
    assert_eq!(world.stages([LEA, ZOE]), [Some(Stage::Connecting); 2]);
    world.seconds(20);
    assert_eq!(world.call(LEA).reason, Some(Reason::Failed));
    assert_eq!((world.call(ZOE).stage, world.open()), (Stage::Over, 0));
    assert_eq!(world.outcomes(LEA), [Outcome::Missed]);

    // Le serveur ne répond plus.
    world.seconds(5);
    world.phones[LEA].online = false;
    world.start(LEA, "zoe", false);
    world.settle();
    assert_eq!((world.call(LEA).reason, world.open()), (Some(Reason::Failed), 0));
}

#[test]
fn every_ending_frees_the_microphone_and_the_camera() {
    // Raccroché pendant qu'Android demande encore l'autorisation.
    let mut world = World::new(&["lea", "zoe"]);
    world.phones[LEA].asking = true;
    world.start(LEA, "zoe", true);
    world.hang_up(LEA);
    world.allow(LEA);
    world.settle();
    assert_eq!((world.open(), world.now(ZOE)), (0, None));
    assert!(world.phones[LEA].said.is_empty() && world.phones[LEA].lines.is_empty());

    // La caméra s'allume au moment où l'ami raccroche.
    world.seconds(5);
    world.start(LEA, "zoe", false);
    world.settle();
    world.answer(ZOE, false);
    world.settle();
    world.phones[LEA].asking = true;
    world.on(LEA, Event::ToggleCamera);
    world.hang_up(ZOE);
    world.settle();
    world.allow(LEA);
    world.settle();
    assert_eq!((world.call(LEA).stage, world.open()), (Stage::Over, 0));

    // Même si l'app répond quand même, trop tard.
    world.phones[LEA].micro = true;
    world.on(LEA, Event::Opened { ask: 99, micro: None, camera: false });
    assert_eq!(world.open(), 0);
}

#[test]
fn a_lost_link_comes_back() {
    let mut world = talking();
    world.seconds(5);
    world.cut();
    assert_eq!(world.stages([LEA, ZOE]), [Some(Stage::Interrupted); 2]);
    world.settle();
    assert_eq!(world.stages([LEA, ZOE]), TALKING);
    // Un seul des deux relance : deux offres se croiseraient.
    assert_eq!(world.phones[LEA].said, ["ring", "taken", "restart"]);
    assert_eq!(world.phones[ZOE].said, ["accept", "restarted"]);
    world.seconds(40);
    assert_eq!(world.stages([LEA, ZOE]), TALKING);
    world.hang_up(LEA);
    world.settle();
    assert_eq!(world.outcomes(LEA), [Outcome::Answered { seconds: 45 }]);
}

#[test]
fn the_caller_keeps_trying_until_the_network_is_back() {
    let mut world = talking();
    world.phones[LEA].online = false;
    world.cut();
    world.seconds(12);
    assert_eq!(world.stages([LEA, ZOE]), [Some(Stage::Interrupted); 2]);
    world.phones[LEA].online = true;
    world.seconds(6);
    assert_eq!(world.stages([LEA, ZOE]), TALKING);

    // Android dit que le réseau est revenu : inutile d'attendre.
    world.phones[LEA].online = false;
    world.cut();
    world.seconds(6);
    world.phones[LEA].online = true;
    world.on(LEA, Event::NetworkBack);
    world.settle();
    assert_eq!(world.stages([LEA, ZOE]), TALKING);
}

#[test]
fn a_network_lost_for_good_ends_the_call_on_both_sides() {
    let mut world = talking();
    world.seconds(10);
    world.phones[LEA].online = false;
    world.phones[ZOE].online = false;
    world.cut();
    world.seconds(29);
    assert_eq!(world.stages([LEA, ZOE]), [Some(Stage::Interrupted); 2]);
    world.seconds(1);
    for phone in [LEA, ZOE] {
        assert_eq!(world.ending(phone), (Stage::Over, Some(Reason::Lost)));
    }
    assert_eq!(world.open(), 0);
    assert_eq!(world.outcomes(LEA), [Outcome::Answered { seconds: 10 }]);
}

#[test]
fn who_hears_the_end_of_an_interrupted_call_knows_it_was_cut() {
    let mut world = talking();
    world.works = false;
    world.cut();
    world.seconds(5);
    world.hang_up(LEA);
    world.settle();
    assert_eq!(world.ending(ZOE), (Stage::Over, Some(Reason::Lost)));
}

#[test]
fn a_finished_call_does_not_ring_again_when_the_app_reopens() {
    let mut world = talking();
    let id: MessageId = world.call(LEA).id.parse().unwrap();
    world.hang_up(ZOE);
    world.settle();
    // Le serveur garde une minute ce que Léa a dit. L'app de Zoé, elle, a tout oublié.
    world.phones[ZOE].calls = Calls::default();
    let at = world.wall / 1_000;
    let ring = CallSignal::Ring { video: false, sdp: "sdp-0".into(), at };
    let taken = CallSignal::Taken { device: world.phones[ZOE].device };
    let said = [ring, taken].map(|signal| heard(&world, id, LEA, signal, false));
    world.on(ZOE, Event::Heard(said.to_vec()));
    assert_eq!(world.now(ZOE), None);
}

#[test]
fn a_hacked_server_cannot_make_an_old_call_ring() {
    let mut world = World::new(&["lea", "zoe"]);
    world.start(LEA, "zoe", false);
    world.settle();
    let (from, said) = world.last.clone().unwrap();
    let reopened = world.phone("zoe");
    let again = world.hear(from, reopened, &said);
    world.wall += 25 * HOUR;
    world.on(reopened, again.clone());
    assert_eq!(world.now(reopened), None);
    // Une horloge mal réglée de quelques heures n'empêche pas d'appeler.
    world.wall -= 37 * HOUR;
    world.on(reopened, again);
    assert_eq!(world.stages([reopened, ZOE]), [Some(Stage::Ringing); 2]);
    // Une heure absurde ne fait rien de pire.
    let at = i64::MIN;
    let ring = CallSignal::Ring { video: false, sdp: String::new(), at };
    let id = world.id();
    let ring = heard(&world, id, LEA, ring, false);
    world.on(reopened, Event::Heard(vec![ring]));
}

#[test]
fn hanging_up_while_android_asks_for_the_microphone_tells_the_friend() {
    let mut world = World::new(&["lea", "zoe", "zoe"]);
    world.start(LEA, "zoe", false);
    world.settle();
    world.phones[ZOE].asking = true;
    world.answer(ZOE, false);
    world.settle();
    world.hang_up(ZOE);
    world.settle();
    assert_eq!(world.phones[ZOE].said, ["decline"]);
    assert_eq!(world.ending(LEA), (Stage::Over, Some(Reason::Declined)));
    assert_eq!(world.now(2), None);
    world.allow(ZOE);
    world.settle();
    assert_eq!(world.open(), 0);
}

#[test]
fn hanging_up_before_our_answer_leaves_tells_the_friend() {
    // La personne raccroche, ou la liaison ne se prépare pas.
    for fails in [false, true] {
        let mut world = World::new(&["lea", "zoe", "zoe"]);
        let call = world.start(LEA, "zoe", false);
        world.settle();
        world.answer(ZOE, false);
        let ask = world.queue.iter().position(|(_, phone, _)| *phone == ZOE).unwrap();
        let (_, _, opened) = world.queue.remove(ask).unwrap();
        world.on(ZOE, opened);
        world.queue.clear();
        if fails {
            world.on(ZOE, Event::Described { call, sdp: None });
        } else {
            world.hang_up(ZOE);
        }
        world.settle();
        assert_eq!(world.phones[ZOE].said, ["decline"]);
        assert_eq!(world.ending(LEA), (Stage::Over, Some(Reason::Declined)));
        assert_eq!(world.now(2), None);
        assert_eq!(world.open(), 0);
    }
}

#[test]
fn a_friends_call_rings_if_ours_fails_before_it_rings() {
    for refused in [true, false] {
        let mut world = World::new(&["lea", "zoe"]);
        world.start(LEA, "zoe", false);
        world.phones[ZOE].asking = true;
        world.start(ZOE, "lea", false);
        world.settle();
        assert!(!world.call(ZOE).incoming);
        if refused {
            world.phones[ZOE].refuses.0 = Some(CallProblem::MicroRefused);
        } else {
            world.hang_up(ZOE);
        }
        world.allow(ZOE);
        world.settle();
        assert_eq!((world.call(ZOE).stage, world.call(ZOE).incoming), (Stage::Ringing, true));
        world.phones[ZOE].refuses.0 = None;
        world.answer(ZOE, false);
        world.settle();
        assert_eq!(world.stages([LEA, ZOE]), TALKING);
    }
}

#[test]
fn leaving_the_account_leaves_nothing_ringing() {
    let mut world = World::new(&["lea", "zoe"]);
    world.start(LEA, "zoe", false);
    world.phones[ZOE].asking = true;
    world.start(ZOE, "lea", false);
    world.settle();
    world.on(ZOE, Event::Quit);
    world.settle();
    assert_eq!(world.now(ZOE), None);

    // Un ami retiré emporte son appel, et seulement le sien.
    let mut world = talking();
    world.on(ZOE, Event::Gone(friends("zoe", "max")));
    assert_eq!(world.call(ZOE).stage, Stage::Talking);
    world.on(ZOE, Event::Gone(friends("lea", "zoe")));
    world.settle();
    assert_eq!((world.now(ZOE), world.call(LEA).reason), (None, Some(Reason::Ended)));
}

#[test]
fn mute_works_while_the_camera_is_starting() {
    let mut world = talking();
    world.phones[LEA].asking = true;
    world.on(LEA, Event::ToggleCamera);
    world.on(LEA, Event::ToggleMicro);
    world.settle();
    assert_eq!((world.call(LEA).micro, world.call(ZOE).friend_micro), (false, false));
    world.allow(LEA);
    world.settle();
    assert_eq!((world.call(LEA).micro, world.call(LEA).camera), (false, true));
}

#[test]
fn a_problem_solved_is_no_longer_shown_and_the_end_closes_by_itself() {
    let mut world = talking();
    world.on(LEA, Event::MicroLost);
    world.settle();
    let call = world.call(LEA);
    assert_eq!((call.micro, call.problem), (false, Some(CallProblem::MicroBusy)));
    assert!(!world.call(ZOE).friend_micro);
    world.on(LEA, Event::ToggleMicro);
    world.settle();
    assert_eq!((world.call(LEA).micro, world.call(LEA).problem), (true, None));
    world.phones[LEA].refuses.1 = true;
    world.on(LEA, Event::ToggleCamera);
    world.settle();
    assert_eq!(world.call(LEA).problem, Some(CallProblem::Camera));
    world.hang_up(ZOE);
    world.seconds(5);
    assert_eq!(world.now(LEA), None);
}
