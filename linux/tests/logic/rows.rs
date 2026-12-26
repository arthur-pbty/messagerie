use messagerie_app::{
    Content, Conversation, Device, File, FileKind, Friendship, ImageFormat, Message, Outcome,
    Outgoing, Reaction, State,
};
use messagerie_linux::rows::{self, Around, Balloon, Deeds, DeviceLine, Mark, Quote, Shown};
use messagerie_linux::{dates, words};

use crate::at;

fn now() -> i64 {
    at("2026-12-25T12:00")
}

fn message(seq: i64, minutes: i64) -> Message {
    Message {
        id: format!("id{seq}"),
        seq: Some(seq),
        from_me: false,
        at: Some(now() - 60 * minutes),
        text: "Salut".into(),
        content: Content::Text,
        lasts: None,
        edited: false,
        reply_to: None,
        reactions: Vec::new(),
        state: State::Sent,
    }
}

fn mine(seq: i64, minutes: i64) -> Message {
    Message { from_me: true, ..message(seq, minutes) }
}

fn unsent(state: State) -> Message {
    let at = (state != State::Pending).then(now);
    Message { seq: None, at, state, ..mine(0, 0) }
}

fn with(name: &str) -> Conversation {
    Conversation {
        id: "c1".into(),
        friend: "ID-c1".into(),
        friendship: Friendship::Friends,
        name: name.into(),
        nickname: None,
        unread: 0,
        scheduled: 0,
        lasts: None,
        friend_read: None,
        last: None,
        verification_code: String::new(),
    }
}

fn balloons(messages: impl IntoIterator<Item = Message>, friend_read: Option<i64>) -> Vec<Balloon> {
    let shown: Vec<_> = messages.into_iter().map(Shown::from).collect();
    rows::balloons(&shown, &Conversation { friend_read, ..with("Léa") }, now(), &Around::default())
}

fn balloon(message: Message) -> Balloon {
    balloons([message], None).remove(0)
}

#[test]
fn one_title_a_day() {
    let all = balloons([message(1, 60 * 24), message(2, 60 * 24 - 1), message(3, 10)], None);
    let days: Vec<_> = all.iter().map(|one| one.day.as_deref()).collect();
    assert_eq!(days, [Some("Hier"), None, Some("Aujourd'hui")]);
}

#[test]
fn close_messages_share_their_time() {
    let all = balloons([message(1, 20), message(2, 18), mine(3, 17), mine(4, 3)], None);
    assert_eq!(all.iter().map(|one| one.last).collect::<Vec<_>>(), [false, true, true, true]);
}

#[test]
fn only_the_last_read_says_so() {
    let all = || [mine(1, 9), mine(2, 8), message(3, 7), mine(4, 6)];
    let read = |until| balloons(all(), until).iter().map(|one| one.read).collect::<Vec<_>>();
    assert_eq!(read(Some(3)), [false, true, false, false]);
    assert_eq!(read(None), [false; 4]);
    // Pas encore envoyé, il n'est pas lu.
    assert!(!balloons([unsent(State::Pending)], Some(9))[0].read);
}

#[test]
fn what_is_written_below() {
    assert_eq!(balloon(message(1, 5)).under().as_deref(), Some("11:55"));
    let edited = Message { edited: true, lasts: Some(60), ..message(1, 5) };
    assert_eq!(balloon(edited).under().as_deref(), Some("11:55, modifié, éphémère"));
    let waiting = balloon(unsent(State::Pending));
    assert_eq!((waiting.under().as_deref(), waiting.trouble()), (Some(words::WAITING), None));
    let refused = balloon(unsent(State::Refused));
    assert_eq!((refused.under(), refused.trouble()), (None, Some(words::REFUSED)));
    assert_eq!(balloon(unsent(State::Lost)).trouble(), Some(words::LOST_FILE));

    let unsaved = Shown { unsaved: true, ..Shown::from(unsent(State::Pending)) };
    let told = rows::balloons(&[unsaved], &with("Léa"), now(), &Around::default())[0].under();
    assert_eq!(told.as_deref(), Some(words::SAVING));
}

#[test]
fn a_message_is_read_with_its_author() {
    let answer = Message { text: "Ça va ?".into(), ..mine(2, 60) };
    let all = balloons([message(1, 60), answer], Some(2));
    assert_eq!(all[0].aloud(), "Léa\u{A0}: Salut, 11:00");
    assert_eq!(all[1].aloud(), "Toi\u{A0}: Ça va ?, 11:00, Lu");
    let refused = balloon(unsent(State::Refused)).aloud();
    assert_eq!(refused, format!("Toi\u{A0}: Salut, {}", words::REFUSED));
}

#[test]
fn a_conversation_in_one_line() {
    let line = |last: Message, typing: &[String]| {
        rows::lines(&[Conversation { last: Some(last), ..with("Léa") }], typing, now()).remove(0)
    };
    let last = Message { text: "Un\nDeux".into(), ..mine(1, 5) };
    let shown = line(last.clone(), &[]);
    assert_eq!((shown.name.as_str(), shown.same.as_deref()), ("Léa", None));
    assert_eq!(shown.preview.as_deref(), Some("Toi\u{A0}: Un Deux"));
    assert_eq!(shown.when.as_deref(), Some("11:55"));
    assert_eq!(line(last, &["c1".into()]).preview.as_deref(), Some(words::TYPING));
    let refused = line(unsent(State::Refused), &[]);
    assert_eq!(refused.preview.as_deref(), Some(words::CONVERSATIONS_REFUSED));
    let named = Conversation { nickname: Some("Papa".into()), ..with("Jean") };
    assert_eq!(rows::lines(&[named], &[], now())[0].name, "Papa");
}

#[test]
fn two_friends_of_the_same_name() {
    let other = |id: &str, name: &str| Conversation {
        id: id.into(),
        friend: format!("ID-{id}"),
        ..with(name)
    };
    let all = rows::lines(&[with("Léa"), other("c2", "Léa"), other("c3", "Tom")], &[], now());
    let same: Vec<_> = all.iter().map(|one| one.same.as_deref()).collect();
    assert_eq!(same, [Some("ID-c1"), Some("ID-c2"), None]);
}

#[test]
fn a_line_is_read_whole() {
    let line = rows::Line {
        id: "d".into(),
        friend: "K7Q4-9MTX".into(),
        name: "Léa".into(),
        same: None,
        preview: Some("Salut".into()),
        unread: 2,
        when: Some("14:05".into()),
    };
    assert_eq!(line.aloud(), "Léa, 2 messages non lus, Salut, 14:05");
    let twin = rows::Line {
        same: Some(line.friend.clone()),
        preview: None,
        unread: 0,
        when: None,
        ..line
    };
    assert_eq!(twin.aloud(), "Léa, K7Q4-9MTX");
}

#[test]
fn devices_say_when_they_were_used() {
    let here = Device {
        id: "a".into(),
        name: Some("PC d'Arthur".into()),
        last_seen_at: now(),
        current: true,
        verified: true,
    };
    let lost = Device {
        id: "b".into(),
        name: None,
        last_seen_at: now() - 7_200,
        current: false,
        verified: false,
    };
    let line = |id: &str, name: &str, seen: &str, own| DeviceLine {
        id: id.into(),
        name: name.into(),
        seen: seen.into(),
        current: own,
        verified: own,
    };
    assert_eq!(
        rows::devices(&[here, lost], now()),
        [
            line("a", "PC d'Arthur", "Cet appareil", true),
            line("b", "Appareil inconnu", "Utilisé il y a 2 heures", false),
        ]
    );
}

#[test]
fn a_call_is_told_without_its_refusal() {
    let told = |outcome, from_me, video| {
        let content = Content::Call { video, outcome };
        words::summary(&Message { from_me, content, text: String::new(), ..message(1, 0) })
    };
    assert_eq!(told(Outcome::Answered { seconds: 725 }, false, false), "Appel, 12\u{A0}min");
    assert_eq!(told(Outcome::Missed, false, true), "Visio manquée");
    assert_eq!(told(Outcome::Declined, false, false), "Appel refusé");
    assert_eq!(told(Outcome::Declined, true, false), "Pas de réponse");
}

#[test]
fn what_is_not_text_is_told_in_one_line() {
    let told = |content, text: &str| {
        words::summary(&Message { content, text: text.into(), ..message(1, 0) })
    };
    let file = |kind, name: &str| Content::File {
        file: File { id: "f".into(), key: String::new(), size: 1, name: name.into(), kind },
    };
    let photo =
        FileKind::Image { format: ImageFormat::Jpeg, width: 4, height: 3, preview: String::new() };
    assert_eq!(told(file(photo.clone(), "a.jpg"), ""), "Photo");
    assert_eq!(told(file(photo, "a.jpg"), "Ici"), "Photo\u{A0}: Ici");
    assert_eq!(told(file(FileKind::Other, "\u{202E}a.pdf"), ""), "a.pdf");
    let timer = |lasts| told(Content::Timer { lasts }, "");
    assert_eq!(timer(Some(86_400)), "Messages éphémères\u{A0}: 1\u{A0}jour");
    assert_eq!(timer(None), "Messages éphémères désactivés");
    assert_eq!(told(Content::Deleted, ""), "Message supprimé");
}

#[test]
fn midnight_passes_on_an_open_discussion() {
    let night = at("2026-12-25T23:59");
    let one = Shown::from(Message { at: Some(night), ..message(1, 0) });
    let day = |now| {
        rows::balloons(std::slice::from_ref(&one), &with("Léa"), now, &Around::default())[0]
            .day
            .clone()
    };
    assert_eq!(day(night).as_deref(), Some("Aujourd'hui"));
    assert_eq!(day(night + 120).as_deref(), Some("Hier"));
    assert_eq!(dates::time(night), "23:59");
}

fn photo() -> File {
    let kind =
        FileKind::Image { format: ImageFormat::Jpeg, width: 4, height: 3, preview: String::new() };
    File { id: "f1".into(), key: String::new(), size: 2_048, name: "photo.jpg".into(), kind }
}

fn leaving(at: Option<i64>, failure: Option<&str>, offline: bool) -> Balloon {
    let one = Outgoing {
        id: "o1".into(),
        conversation: "c1".into(),
        text: String::new(),
        file: Some(photo()),
        reply_to: None,
        at,
        failure: failure.map(str::to_owned),
    };
    let around = Around { offline, ..Around::default() };
    rows::balloons(&[Shown::leaving(&one)], &with("Léa"), now(), &around).remove(0)
}

#[test]
fn a_file_on_its_way_says_only_what_is_wrong() {
    let one = leaving(None, None, false);
    assert_eq!((one.under(), one.trouble(), one.text()), (None, None, String::new()));
    assert!(!one.waits());
    let cut = leaving(None, None, true);
    assert_eq!(cut.under().as_deref(), Some(words::WAITING));
    assert!(cut.waits());
    let later = leaving(Some(now() + 20 * 3_600), None, false);
    assert_eq!(later.under().as_deref(), Some("Partira demain à\u{A0}8:00"));
    let failed = leaving(None, Some("server"), false);
    assert_eq!(failed.trouble(), Some(words::error("server", words::Asked::Other)));
    assert!(failed.can_retry());
    // Le même fichier serait refusé de nouveau.
    assert!(!leaving(None, Some("file_too_large"), false).can_retry());
    assert!(!balloon(unsent(State::Refused)).can_retry());
}

#[test]
fn reactions_are_grouped() {
    let marks = |all: &[(bool, &str)]| {
        let reactions =
            all.iter().map(|&(from_me, emoji)| Reaction { from_me, emoji: emoji.into() });
        balloon(Message { reactions: reactions.collect(), ..message(1, 0) }).marks()
    };
    let mark = |emoji: &str, count, mine, told: &str| Mark {
        emoji: emoji.into(),
        count,
        mine,
        told: told.into(),
    };
    assert_eq!(
        marks(&[(false, "👍"), (true, "👍")]),
        [mark("👍", 2, true, "👍\u{A0}: Léa et toi")]
    );
    assert_eq!(
        marks(&[(false, "👍"), (true, "😂")]),
        [mark("👍", 1, false, "👍\u{A0}: Léa"), mark("😂", 1, true, "😂\u{A0}: toi")]
    );
}

#[test]
fn an_answer_shows_what_it_answers() {
    let reactions = vec![Reaction { from_me: true, emoji: "👍".into() }];
    let one = Message { reply_to: Some("id1".into()), reactions, ..message(2, 5) };
    let answer = |quote: &dyn Fn(&str, &str) -> Quote| {
        let around = Around { quote: Some(quote), ..Around::default() };
        rows::balloons(&[Shown::from(one.clone())], &with("Léa"), now(), &around).remove(0)
    };
    let quote = |author: Option<&str>, said: &str| Quote {
        id: "id1".into(),
        author: author.map(str::to_owned),
        said: said.into(),
    };
    let found = answer(&|_, friend| quote(Some(friend), "On mange ?"));
    assert_eq!(found.quote, Some(quote(Some("Léa"), "On mange ?")));
    assert_eq!(
        found.aloud(),
        "Léa\u{A0}: Salut, En réponse à Léa\u{A0}: On mange ?, 11:55, 👍\u{A0}: toi"
    );
    // Introuvable : la voix n'en dit rien.
    let lost = answer(&|_, _| quote(None, words::LOST_QUOTE));
    assert!(!lost.aloud().contains(words::LOST_QUOTE));
}

#[test]
fn what_can_be_done_with_a_message() {
    let can = |one: Message, friendship| {
        let with = Conversation { friendship, ..with("Léa") };
        rows::balloons(&[Shown::from(one)], &with, now(), &Around::default())[0].deeds()
    };
    let friends = |one| can(one, Friendship::Friends);
    let of = |content| Message { content, text: String::new(), ..mine(1, 0) };
    let said = Deeds { answer: true, copy: true, delete: true, ..Deeds::default() };
    assert_eq!(friends(message(1, 0)), said);
    assert_eq!(friends(mine(1, 0)), Deeds { edit: true, delete_for_all: true, ..said });
    assert_eq!(can(mine(1, 0), Friendship::Removed), Deeds { answer: false, ..said });
    let sent = Deeds { save: true, delete_for_all: true, copy: false, ..said };
    assert_eq!(friends(of(Content::File { file: photo() })), sent);
    let gone = Deeds { delete: true, ..Deeds::default() };
    assert_eq!(friends(of(Content::Deleted)), gone);
    let timer = of(Content::Timer { lasts: Some(60) });
    assert_eq!(friends(timer), Deeds { delete_for_all: true, ..gone });
    assert_eq!(friends(unsent(State::Pending)), Deeds::default());
}

#[test]
fn a_scheduled_message() {
    let planned = |state, friends| {
        let one = Message { at: Some(now() + 20 * 3_600), ..unsent(state) };
        rows::planned(&[one], now(), friends).remove(0)
    };
    let one = planned(State::Scheduled, true);
    assert_eq!((one.moment.as_str(), one.text.as_str()), ("Demain à\u{A0}8:00", "Salut"));
    assert_eq!((one.trouble, one.waits, one.can_change), (None, None, true));
    let pending = planned(State::Pending, true);
    assert_eq!((pending.waits, pending.can_change), (Some(words::SCHEDULE_PENDING), true));
    assert_eq!(planned(State::Missed, true).trouble, Some(words::SCHEDULE_MISSED));
    assert_eq!(planned(State::Refused, true).trouble, Some(words::SCHEDULE_REFUSED));
    // Rien ne peut plus le faire partir.
    let lost = planned(State::Lost, true);
    assert_eq!((lost.trouble, lost.can_change), (Some(words::LOST_FILE), false));
    assert!(!planned(State::Scheduled, false).can_change);
}
