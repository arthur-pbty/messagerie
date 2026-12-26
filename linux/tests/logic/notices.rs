//! Ce qui s'annonce, et ce qui s'en va.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use messagerie_app::{Content, Conversation, Friendship, Message, News, Outcome, State, Told};
use messagerie_linux::notices::{Board, Manner, Notice, Notices};

/// Ce que montre le bureau, et le bruit qu'il a fait.
#[derive(Default)]
struct Desk {
    shown: RefCell<BTreeMap<String, String>>,
    heard: RefCell<Vec<String>>,
}

impl Board for Desk {
    fn show(&self, notice: &Notice) {
        let said = format!("{} : {}", notice.name, notice.text);
        self.shown.borrow_mut().insert(notice.id.clone(), said.clone());
        if notice.how != Manner::Silent {
            self.heard.borrow_mut().push(format!("{:?} {said}", notice.how));
        }
    }

    fn remove(&self, id: &str) {
        self.shown.borrow_mut().remove(id);
    }
}

fn said(seq: i64) -> Message {
    Message {
        id: format!("m{seq}"),
        seq: Some(seq),
        from_me: false,
        at: Some(1_000 + seq),
        text: "Un secret".into(),
        content: Content::Text,
        lasts: None,
        edited: false,
        reply_to: None,
        reactions: Vec::new(),
        state: State::Sent,
    }
}

fn mine(seq: i64) -> Message {
    Message { from_me: true, ..said(seq) }
}

fn missed_call(seq: i64) -> Message {
    Message { content: Content::Call { video: false, outcome: Outcome::Missed }, ..said(seq) }
}

fn erased(seq: i64) -> Message {
    Message { content: Content::Deleted, ..said(seq) }
}

fn with(name: &str, unread: u32, last: Option<Message>) -> Conversation {
    Conversation {
        id: name.into(),
        friend: format!("id-{name}"),
        friendship: Friendship::Friends,
        name: name.into(),
        nickname: None,
        unread,
        scheduled: 0,
        lasts: None,
        friend_read: None,
        last,
        verification_code: String::new(),
    }
}

fn papa(unread: u32, last: Message) -> Conversation {
    Conversation { nickname: Some("Papa".into()), ..with("Paul", unread, Some(last)) }
}

fn of(conversations: impl Into<Vec<Conversation>>) -> News {
    News {
        account: None,
        known: true,
        conversations: conversations.into(),
        messages: Vec::new(),
        changes: Vec::new(),
        reload: Vec::new(),
        missed: Vec::new(),
        typing: Vec::new(),
        online: true,
    }
}

fn told(messages: impl IntoIterator<Item = Message>) -> Vec<Told> {
    let told = |message| Told { conversation: "Paul".into(), message };
    messages.into_iter().map(told).collect()
}

struct Case {
    desk: Rc<Desk>,
    notices: Notices,
}

impl Case {
    fn new() -> Self {
        let desk = Rc::new(Desk::default());
        Self { notices: Notices::new(desk.clone()), desk }
    }

    /// L'app s'est ouverte sans rien de nouveau, et la personne est ailleurs.
    fn calm() -> Self {
        let case = Self::new();
        case.hears(of([with("Paul", 0, Some(said(4)))]));
        case
    }

    fn hears(&self, news: News) {
        self.notices.heard(&news, true);
    }

    fn arrives(&self, unread: u32, messages: impl IntoIterator<Item = Message>) {
        let messages: Vec<_> = messages.into_iter().collect();
        let all = [with("Paul", unread, messages.last().cloned())];
        self.hears(News { messages: told(messages), ..of(all) });
    }

    fn shown(&self) -> Vec<String> {
        self.desk.shown.borrow().values().cloned().collect()
    }

    fn heard(&self) -> Vec<String> {
        self.desk.heard.borrow().clone()
    }
}

#[test]
fn a_message_is_announced_without_its_text() {
    let case = Case::calm();
    case.arrives(1, [said(5)]);
    assert_eq!(case.shown(), ["Paul : Nouveau message"]);
    assert_eq!(case.heard(), ["Loud Paul : Nouveau message"]);
    // La même chose redite ne s'annonce pas deux fois.
    case.hears(of([with("Paul", 1, Some(said(5)))]));
    assert_eq!(case.heard().len(), 1);
}

#[test]
fn several_are_counted() {
    let case = Case::calm();
    case.arrives(1, [said(5)]);
    case.arrives(3, [said(6), said(7)]);
    assert_eq!(case.shown(), ["Paul : 3 messages non lus"]);
    assert_eq!(case.heard().len(), 2);
}

#[test]
fn each_friend_has_theirs() {
    let case = Case::new();
    case.hears(of([with("Paul", 0, None), with("Zoé", 0, None)]));
    case.hears(of([papa(1, said(1)), with("Zoé", 2, Some(said(2)))]));
    assert_eq!(case.shown(), ["Papa : Nouveau message", "Zoé : 2 messages non lus"]);
    // Lue sur le téléphone, l'une s'en va et l'autre reste.
    case.hears(of([papa(0, said(1)), with("Zoé", 2, Some(said(2)))]));
    assert_eq!(case.shown(), ["Zoé : 2 messages non lus"]);
    assert_eq!(case.heard().len(), 2);
}

#[test]
fn an_erased_message_is_uncounted_without_noise() {
    let case = Case::calm();
    case.arrives(2, [said(5), said(6)]);
    case.hears(of([with("Paul", 1, Some(erased(6)))]));
    assert_eq!(case.shown(), ["Paul : Nouveau message"]);
    assert_eq!(case.heard().len(), 1);
    case.hears(of([with("Paul", 0, Some(erased(6)))]));
    assert!(case.shown().is_empty());
}

#[test]
fn what_we_write_is_not_news() {
    let case = Case::calm();
    case.arrives(0, [mine(5)]);
    case.hears(of([with("Paul", 0, Some(Message { seq: None, ..mine(0) }))]));
    assert!(case.heard().is_empty());
    // Même quand le dernier message est de nous, le sien compte.
    case.arrives(1, [said(6), mine(7)]);
    assert_eq!(case.heard(), ["Loud Paul : Nouveau message"]);
}

#[test]
fn what_came_while_looking_is_not_announced_later() {
    let case = Case::calm();
    let news = News { messages: told([said(5)]), ..of([with("Paul", 1, Some(said(5)))]) };
    case.notices.heard(&news, false);
    case.hears(of([with("Paul", 1, Some(said(5)))]));
    assert!(case.shown().is_empty());
    // Le suivant, oui, avec ceux qui attendent encore.
    case.arrives(2, [said(6)]);
    assert_eq!(case.shown(), ["Paul : 2 messages non lus"]);
}

#[test]
fn coming_back_clears_them_all() {
    let case = Case::calm();
    case.arrives(1, [said(5)]);
    case.notices.seen();
    assert!(case.shown().is_empty());
    // Repartie sans l'avoir ouvert : ce n'est plus nouveau.
    case.hears(of([with("Paul", 1, Some(said(5)))]));
    assert!(case.shown().is_empty());
}

/// L'app s'ouvre avec la session : ce qui attendait depuis hier se dit, sans bruit.
#[test]
fn what_waited_is_said_quietly_at_the_start() {
    let case = Case::new();
    case.hears(of([with("Paul", 2, Some(said(5))), with("Zoé", 0, Some(said(9)))]));
    assert_eq!(case.heard(), ["Quiet Paul : 2 messages non lus"]);
    case.arrives(3, [said(6)]);
    assert_eq!(case.heard().last().unwrap(), "Loud Paul : 3 messages non lus");
}

/// Un message peut arriver avant d'être compté.
#[test]
fn a_message_not_counted_yet_waits() {
    let case = Case::calm();
    case.arrives(0, [said(5)]);
    assert!(case.heard().is_empty());
    case.hears(of([with("Paul", 1, Some(said(5)))]));
    assert_eq!(case.heard(), ["Loud Paul : Nouveau message"]);
    // Compté lu : il l'a été ailleurs.
    case.arrives(0, [said(6)]);
    case.hears(of([with("Paul", 0, Some(said(6)))]));
    assert!(case.shown().is_empty());
    assert_eq!(case.heard().len(), 1);
}

/// Une discussion relue en entier ne dit ses messages qu'à part.
#[test]
fn a_reloaded_conversation_is_announced() {
    let case = Case::calm();
    let missed = told([said(6), said(7)]);
    case.hears(News { missed, ..of([with("Paul", 2, Some(mine(8)))]) });
    assert_eq!(case.heard(), ["Loud Paul : 2 messages non lus"]);
}

#[test]
fn a_missed_call_says_so() {
    let case = Case::calm();
    case.arrives(1, [missed_call(5)]);
    assert_eq!(case.shown(), ["Paul : Appel manqué"]);
    // Suivi d'un message, il est compté avec lui.
    case.arrives(2, [said(6)]);
    assert_eq!(case.shown(), ["Paul : 2 messages non lus"]);
}

#[test]
fn a_friend_who_is_gone_takes_theirs() {
    let case = Case::calm();
    case.arrives(1, [said(5)]);
    case.hears(of([]));
    assert!(case.shown().is_empty());
}

#[test]
fn another_account_starts_afresh() {
    let case = Case::calm();
    case.arrives(1, [said(5)]);
    case.notices.forget();
    assert!(case.shown().is_empty());
    case.hears(of([with("Paul", 1, Some(said(2)))]));
    assert_eq!(case.heard().last().unwrap(), "Quiet Paul : Nouveau message");
}

#[test]
fn a_new_name_is_corrected_in_place() {
    let case = Case::calm();
    case.arrives(1, [said(5)]);
    case.hears(of([papa(1, said(5))]));
    assert_eq!(case.shown(), ["Papa : Nouveau message"]);
    assert_eq!(case.heard().len(), 1);
}
