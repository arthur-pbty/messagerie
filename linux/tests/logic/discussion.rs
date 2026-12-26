use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use messagerie_app::{
    Content, Failure, Message, News, Page, Posted, Reaction, State, Told, ToldChange, What,
};
use messagerie_linux::{
    discussion::{Answer, Discussion, Pages},
    words,
};
use tokio::sync::Notify;

use crate::computer::{on_screen, pause};

fn message(seq: i64) -> Message {
    Message {
        id: format!("id{seq}"),
        seq: Some(seq),
        from_me: false,
        at: Some(seq),
        text: format!("m{seq}"),
        content: Content::Text,
        lasts: None,
        edited: false,
        reply_to: None,
        reactions: Vec::new(),
        state: State::Sent,
    }
}

fn mine(seq: i64) -> Message {
    Message { from_me: true, ..message(seq) }
}

/// Le même message, avant que le serveur ne l'ait.
fn pending(id: &str) -> Message {
    Message {
        id: id.into(),
        seq: None,
        at: None,
        state: State::Pending,
        text: "Salut".into(),
        ..mine(0)
    }
}

fn news() -> News {
    News {
        account: None,
        known: true,
        conversations: Vec::new(),
        messages: Vec::new(),
        changes: Vec::new(),
        reload: Vec::new(),
        missed: Vec::new(),
        typing: Vec::new(),
        online: true,
    }
}

fn told(messages: impl IntoIterator<Item = Message>) -> News {
    let told = |message| Told { conversation: "d".into(), message };
    News { messages: messages.into_iter().map(told).collect(), ..news() }
}

fn changed(message: &str, from_me: bool, what: What) -> News {
    let change = ToldChange { conversation: "d".into(), message: message.into(), from_me, what };
    News { changes: vec![change], ..news() }
}

/// Une discussion de `count` messages, par pages de 50, comme le moteur.
#[derive(Default)]
struct Book {
    count: Cell<i64>,
    asked: Cell<usize>,
    broken: Cell<bool>,
    /// Ce que l'appareil a gardé.
    kept: RefCell<Vec<Message>>,
    /// À la place des pages.
    only: RefCell<Option<Vec<Message>>>,
    /// Les pages attendent ce signal.
    held: RefCell<Option<Rc<Notify>>>,
    /// Les messages cités que l'écran a demandés.
    wanted: RefCell<Vec<Vec<String>>>,
    /// Ceux qui existent encore.
    found: RefCell<Vec<Message>>,
}

struct Reader(Rc<Book>);

impl Pages for Reader {
    fn ask(&self, before: Option<i64>) -> Answer<Page> {
        let book = self.0.clone();
        Box::pin(async move {
            let held = book.held.borrow().clone();
            if let Some(held) = held {
                held.notified().await;
            }
            book.asked.set(book.asked.get() + 1);
            if book.broken.get() {
                return Err(Failure::Refused { code: "network".into() });
            }
            if let Some(messages) = book.only.borrow().clone() {
                return Ok(Page { messages, more: false });
            }
            let last = before.unwrap_or(book.count.get() + 1) - 1;
            let first = (last - 49).max(1);
            Ok(Page { messages: (first..=last).map(message).collect(), more: first > 1 })
        })
    }

    fn kept(&self) -> Answer<Page> {
        let messages = self.0.kept.borrow().clone();
        Box::pin(async move { Ok(Page { messages, more: false }) })
    }

    fn find(&self, messages: Vec<String>) -> Answer<Vec<Message>> {
        self.0.wanted.borrow_mut().push(messages);
        let found = self.0.found.borrow().clone();
        Box::pin(async move { Ok(found) })
    }
}

async fn settled() {
    pause(std::time::Duration::from_millis(5)).await;
}

/// La discussion ouverte, et le livre qu'elle lit.
fn open(book: Book) -> (Rc<Discussion>, Rc<Book>) {
    let book = Rc::new(book);
    (Discussion::new("d", Reader(book.clone())), book)
}

fn of(count: i64) -> Book {
    Book { count: Cell::new(count), ..Book::default() }
}

fn only(messages: impl IntoIterator<Item = Message>) -> Book {
    Book { only: RefCell::new(Some(messages.into_iter().collect())), ..Book::default() }
}

fn texts(one: &Discussion) -> Vec<String> {
    one.messages.get().iter().map(|shown| shown.message.text.clone()).collect()
}

fn ends(one: &Discussion) -> (String, String) {
    let texts = texts(one);
    (texts[0].clone(), texts[texts.len() - 1].clone())
}

fn pair(first: &str, last: &str) -> (String, String) {
    (first.into(), last.into())
}

#[test]
fn reads_page_by_page() {
    on_screen(async {
        let (one, _) = open(of(120));
        assert!(one.loading.get());
        one.load();
        settled().await;
        assert_eq!(ends(&one), pair("m71", "m120"));
        assert!(one.more.get() && !one.loading.get());
        one.older();
        settled().await;
        one.older();
        settled().await;
        assert_eq!(one.messages.get().len(), 120);
        assert!(!one.more.get());
    });
}

#[test]
fn rereading_keeps_what_was_shown() {
    on_screen(async {
        let (one, book) = open(of(120));
        one.load();
        settled().await;
        one.older();
        settled().await;
        book.count.set(125);
        one.heard(&News { reload: vec!["d".into()], ..news() });
        settled().await;
        // La page qui contient le plus ancien, m21, revient en entier.
        assert_eq!(ends(&one), pair("m1", "m125"));
    });
}

#[test]
fn a_failure_waits_for_the_person() {
    on_screen(async {
        let (one, book) = open(of(120));
        one.load();
        settled().await;
        book.broken.set(true);
        one.older();
        settled().await;
        assert_eq!(one.failure.get().as_deref(), Some("network"));
        assert_eq!((texts(&one)[0].as_str(), book.asked.get()), ("m71", 2));
        book.broken.set(false);
        one.retry();
        settled().await;
        assert_eq!(one.failure.get(), None);
        // Ce sont les anciens qui manquaient.
        assert_eq!(texts(&one)[0], "m21");
    });
}

#[test]
fn shows_what_the_device_kept_at_once() {
    on_screen(async {
        let gate = Rc::new(Notify::new());
        let (one, _) = open(Book {
            kept: RefCell::new(vec![message(1), message(2)]),
            held: RefCell::new(Some(gate.clone())),
            // Le premier a été effacé depuis.
            ..only([message(2), message(3)])
        });
        one.load();
        settled().await;
        one.heard(&told([message(4)]));
        assert_eq!(texts(&one), ["m1", "m2", "m4"]);
        gate.notify_one();
        settled().await;
        // Ce qui arrive pendant la lecture est gardé.
        assert_eq!(texts(&one), ["m2", "m3", "m4"]);
    });
}

#[test]
fn a_sent_message_keeps_its_place() {
    on_screen(async {
        let (one, _) = open(only([message(1)]));
        one.load();
        settled().await;
        let saved = Notify::new();
        let sending = one.send(" Salut ", None, async {
            saved.notified().await;
            Ok(pending("x"))
        });
        let engine = async {
            settled().await;
            assert_eq!(texts(&one), ["m1", "Salut"]);
            let shown = one.messages.get()[1].clone();
            assert!(shown.unsaved);
            // Le moteur annonce l'envoi avant de répondre.
            one.heard(&told([Message { id: "x".into(), text: "Salut".into(), ..mine(2) }]));
            saved.notify_one();
            shown.key
        };
        let (sent, key) = tokio::join!(sending, engine);
        sent.unwrap();
        assert_eq!(texts(&one), ["m1", "Salut"]);
        let shown = one.messages.get()[1].clone();
        assert_eq!((shown.key, shown.message.state, shown.unsaved), (key, State::Sent, false));
    });
}

#[test]
fn a_message_that_does_not_leave_goes_away() {
    on_screen(async {
        let (one, _) = open(only([message(1)]));
        one.load();
        settled().await;
        let refused = async { Err(Failure::Refused { code: "storage".into() }) };
        assert!(one.send("Salut", None, refused).await.is_err());
        assert_eq!(texts(&one), ["m1"]);
    });
}

#[test]
fn only_the_author_edits_or_deletes() {
    on_screen(async {
        let (one, _) = open(only([message(1), mine(2)]));
        one.load();
        settled().await;
        let edited = || What::Edited { text: "x".into() };
        one.heard(&changed("id1", true, edited()));
        one.heard(&changed("id2", true, edited()));
        assert_eq!(texts(&one), ["m1", "x"]);
        assert!(one.messages.get()[1].message.edited);
        one.heard(&changed("id1", false, What::Deleted));
        assert_eq!(one.messages.get()[0].message.content, Content::Deleted);
        let love = |from_me| Reaction { from_me, emoji: "❤️".into() };
        one.heard(&changed("id2", true, What::Reaction { emoji: Some("❤️".into()) }));
        one.heard(&changed("id2", false, What::Reaction { emoji: Some("❤️".into()) }));
        // L'ami d'abord.
        assert_eq!(one.messages.get()[1].message.reactions, [love(false), love(true)]);
        one.heard(&changed("id2", false, What::Reaction { emoji: None }));
        assert_eq!(one.messages.get()[1].message.reactions, [love(true)]);
    });
}

#[test]
fn a_refused_message_is_forgotten() {
    on_screen(async {
        let refused = Message { state: State::Refused, ..pending("x") };
        let (one, _) = open(only([message(1), refused]));
        one.load();
        settled().await;
        one.forget("x");
        assert_eq!(texts(&one), ["m1"]);
    });
}

#[test]
fn a_change_shows_at_once_and_comes_back_if_refused() {
    on_screen(async {
        let (one, _) = open(only([mine(1)]));
        one.load();
        settled().await;
        let gate = Notify::new();
        let edited = What::Edited { text: "mieux".into() };
        let save = async {
            gate.notified().await;
            Ok(())
        };
        let look = async {
            settled().await;
            assert_eq!(texts(&one), ["mieux"]);
            gate.notify_one();
        };
        let (done, ()) = tokio::join!(one.change("id1", edited, save), look);
        done.unwrap();
        assert_eq!(texts(&one), ["mieux"]);

        let save = async {
            gate.notified().await;
            Err(Failure::Refused { code: "network".into() })
        };
        let look = async {
            settled().await;
            assert_eq!(one.messages.get()[0].message.content, Content::Deleted);
            gate.notify_one();
        };
        let (done, ()) = tokio::join!(one.change("id1", What::Deleted, save), look);
        assert!(done.is_err());
        assert_eq!(texts(&one), ["mieux"]);
    });
}

#[test]
fn a_quote_is_found_or_lost() {
    on_screen(async {
        let answer = |seq, to: &str| Message { reply_to: Some(to.into()), ..message(seq) };
        let (one, book) = open(Book {
            found: RefCell::new(vec![Message { text: "vieux".into(), ..mine(1) }]),
            ..only([answer(60, "id1"), answer(61, "perdu"), answer(62, "id60")])
        });
        let shown = Rc::new(Cell::new(0));
        one.messages.watch(&shown, |shown, _| shown.set(shown.get() + 1));
        one.load();
        settled().await;
        assert_eq!(*book.wanted.borrow(), [["id1", "perdu"]]);
        // Trouvé après les messages : l'écran doit l'apprendre.
        assert_eq!(shown.get(), 2);
        assert_eq!(one.quote("id1", "Léa").author.as_deref(), Some("Toi"));
        assert_eq!(one.quote("id1", "Léa").said, "vieux");
        assert_eq!(one.quote("perdu", "Léa").said, words::LOST_QUOTE);
        assert_eq!(one.quote("inconnu", "Léa").said, "");
        assert_eq!(one.quote("id60", "Léa").author.as_deref(), Some("Léa"));
        assert_eq!(one.quote("id60", "Léa").said, "m60");
        one.heard(&changed("id1", true, What::Deleted));
        assert_eq!(one.quoted("id1").unwrap().content, Content::Deleted);
        // Celui auquel la personne est en train de répondre se cherche aussi.
        one.answers(Some("id2"));
        settled().await;
        assert_eq!(book.wanted.borrow().last().unwrap(), &["id2"]);
    });
}

#[test]
fn follows_a_quote_through_older_pages() {
    on_screen(async {
        let (one, _) = open(of(170));
        one.load();
        assert!(one.reach("id30").await);
        assert_eq!(texts(&one)[0], "m21");
        assert!(!one.reach("ailleurs").await);
        assert_eq!(texts(&one)[0], "m1");
    });
}

#[test]
fn a_sent_file_keeps_its_place() {
    on_screen(async {
        let (one, _) = open(only([message(1)]));
        one.load();
        settled().await;
        let sent = Message { text: "photo".into(), ..pending("x") };
        let posted = |outgoing: &str, conversation: &str, message| Posted {
            outgoing: outgoing.into(),
            conversation: conversation.into(),
            message,
        };
        one.posted(&posted("outgoing/1", "ailleurs", sent.clone()));
        let later = Message { id: "programmé".into(), at: Some(9_999), ..sent.clone() };
        one.posted(&posted("outgoing/2", "d", later));
        assert_eq!(texts(&one), ["m1"]);
        one.posted(&posted("outgoing/1", "d", sent));
        assert_eq!(one.messages.get()[1].key, "outgoing/1");
        one.heard(&told([Message { id: "x".into(), text: "photo".into(), ..mine(2) }]));
        assert_eq!(one.messages.get().len(), 2);
        assert_eq!(one.messages.get()[1].key, "outgoing/1");
    });
}
