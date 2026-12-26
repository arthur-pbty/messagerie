//! Ce qui part d'une discussion, entre deux vrais amis.

use std::{cell::Cell, io::Cursor, rc::Rc, time::Duration};

use messagerie_app::{Content, File, FileKind, Message, State};
use messagerie_linux::{
    composer::Composer,
    dates,
    discussion::Discussion,
    rows::Shown,
    scheduled::Scheduled,
    session::Session,
    voice, words,
    writing::{Chosen, MOST, Ready},
};
use tokio::sync::Notify;

use crate::computer::{Computer, World, on_screen, pause};

/// Deux amis, et leur discussion.
pub struct Friends {
    pub lea: Computer,
    pub tom: Computer,
    pub id: String,
}

impl Friends {
    pub async fn new() -> Self {
        let world = World::new();
        let (lea, tom) = (world.computer(), world.computer());
        let id = lea.befriend(&tom).await;
        tom.until("la discussion", |session| session.conversations.get().len() == 1).await;
        Self { lea, tom, id }
    }

    pub fn talk(&self, of: &Computer) -> (Rc<Discussion>, Composer) {
        talk(&of.session, &self.id)
    }
}

pub fn talk(session: &Rc<Session>, id: &str) -> (Rc<Discussion>, Composer) {
    let discussion = session.discuss(id);
    discussion.load();
    let composer = Composer::new(session, &discussion, id);
    (discussion, composer)
}

pub fn bytes(length: usize, seed: u8) -> Vec<u8> {
    (0..length).map(|at| (at as u8).wrapping_mul(7).wrapping_add(seed)).collect()
}

pub fn choose(session: &Rc<Session>, name: &str, contents: Vec<u8>) -> Rc<Chosen> {
    of_kind(session, name, FileKind::Other, contents)
}

fn of_kind(session: &Rc<Session>, name: &str, kind: FileKind, contents: Vec<u8>) -> Rc<Chosen> {
    let kept = name.to_owned();
    Chosen::new(name, session, async move |engine| {
        let file = Chosen::keep(engine, &kept, kind, Cursor::new(contents)).await?;
        Ok(Ready { file, thumbnail: None, unreadable: false })
    })
}

pub fn file(message: &Message) -> Option<&File> {
    match &message.content {
        Content::File { file } => Some(file),
        _ => None,
    }
}

/// Tout ce qu'on voit de la discussion, dans l'ordre : le nom du fichier, et le texte.
fn seen(session: &Session, discussion: &Discussion) -> Vec<String> {
    let leaving = session.sending.get();
    let leaving = leaving.iter().map(Shown::leaving);
    let all = discussion.messages.get();
    all.iter()
        .cloned()
        .chain(leaving)
        .map(|one| match file(&one.message) {
            Some(file) => format!("[{}]{}", file.name, one.message.text),
            None => one.message.text,
        })
        .collect()
}

pub fn last(discussion: &Discussion, which: impl Fn(&Message) -> bool) -> Option<Message> {
    let all = discussion.messages.get();
    all.iter().rev().map(|one| &one.message).find(|one| which(one)).cloned()
}

fn sent(message: &Message, text: &str) -> bool {
    message.seq.is_some() && message.text == text
}

#[test]
fn a_voice_leaves_alone_or_waits() {
    on_screen(async {
        let all = Friends::new().await;
        let (lea, tom, id) = (&all.lea, &all.tom, &all.id);
        let ((mine, composer), (his, asks)) = (all.talk(lea), all.talk(tom));
        tom.session.draft(id).text.set("Tu viens ?".into());
        asks.send().await.unwrap();
        let question =
            lea.find("la question", |_| last(&mine, |one| sent(one, "Tu viens ?"))).await;
        let say = |seed| {
            let kind = FileKind::Voice { seconds: 3, bars: vec![0; voice::BARS] };
            of_kind(&lea.session, words::VOICE_RECORD, kind, bytes(5_000, seed))
        };

        // Ce qui est revenu pendant qu'on parlait reste là.
        let writing = lea.session.draft(id);
        writing.reply_to.set(Some(question.id.clone()));
        writing.text.set("Pas fini".into());
        composer.speak(say(3)).await.unwrap();
        assert_eq!((writing.text.get().as_str(), writing.reply_to.get()), ("Pas fini", None));
        assert!(writing.chosen.get().is_empty());
        let is_voice = |one: &Message| {
            let kind = file(one).map(|file| &file.kind);
            one.seq.is_some() && matches!(kind, Some(FileKind::Voice { .. }))
        };
        let heard = tom.find("le vocal", |_| last(&his, is_voice)).await;
        assert_eq!((heard.text.as_str(), heard.reply_to), ("", Some(question.id.clone())));

        // Refusé : il attend avec le reste, et la réponse aussi.
        let nowhere = lea.session.draft("nulle part");
        nowhere.reply_to.set(Some(question.id.clone()));
        let lost = Composer::new(&lea.session, &mine, "nulle part");
        assert!(lost.speak(say(4)).await.is_err());
        let names: Vec<_> = nowhere.chosen.get().iter().map(|one| one.name.clone()).collect();
        assert_eq!(names, [words::VOICE_RECORD]);
        assert_eq!(nowhere.reply_to.get(), Some(question.id));

        // Rien d'utilisable dedans : seule l'erreur reste.
        let broken = Chosen::new("x", &lea.session, async |_| Err("file_unreadable".into()));
        assert_eq!(composer.speak(broken).await, Err("file_unreadable".into()));
        assert!(writing.chosen.get().is_empty());
    });
}

#[test]
fn a_file_sent_just_before_closing_arrives_once() {
    on_screen(async {
        let mut all = Friends::new().await;
        let id = all.id.clone();
        let (his, _) = all.talk(&all.tom);
        let contents = bytes(3 * 1024 * 1024 + 5, 1);
        {
            let (_, composer) = all.talk(&all.lea);
            let session = &all.lea.session;
            let writing = session.draft(&id);
            assert!(writing.add(|| choose(session, "une fois.bin", contents.clone())));
            writing.text.set("Regarde".into());
            // Envoyer, puis la croix, tout de suite.
            let (sent, ()) = tokio::join!(composer.send(), session.finish());
            sent.unwrap();
        }
        all.lea.restart();
        all.lea.ready().await;
        assert!(all.lea.session.draft(&id).is_empty());
        let (again, _) = all.talk(&all.lea);
        let is_there = |one: &Message| sent(one, "Regarde");
        let message = all.tom.find("reçu", |_| last(&his, is_there)).await;
        all.lea
            .until("parti", |session| {
                session.sending.get().is_empty() && last(&again, is_there).is_some()
            })
            .await;
        pause(Duration::from_millis(300)).await;
        for (pc, discussion) in [(&all.lea, &again), (&all.tom, &his)] {
            let seen = seen(&pc.session, discussion);
            assert_eq!(seen.iter().filter(|one| *one == "[une fois.bin]Regarde").count(), 1);
        }

        let shelved = all.tom.session.shelf(&id, &message).unwrap();
        assert!(!shelved.is_here());
        assert!(shelved.load().await, "{:?}", shelved.failure.get());
        assert_eq!((shelved.arriving.get(), shelved.failure.get()), (false, None));
        let whole = shelved.open().unwrap();
        assert_eq!(whole.read(0, whole.size() as i32).unwrap(), contents);
    });
}

#[test]
fn what_is_on_its_way_is_never_seen_twice() {
    on_screen(async {
        let all = Friends::new().await;
        let session = &all.lea.session;
        let (discussion, composer) = all.talk(&all.lea);
        let (most, least) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(9)));
        let began = Rc::new(Cell::new(false));
        let look = {
            let (session, discussion) = (Rc::downgrade(session), Rc::downgrade(&discussion));
            let (most, least, began) = (most.clone(), least.clone(), began.clone());
            move || {
                let (Some(session), Some(discussion)) = (session.upgrade(), discussion.upgrade())
                else {
                    return;
                };
                let count = seen(&session, &discussion)
                    .iter()
                    .filter(|one| *one == "[transit.bin]")
                    .count();
                most.set(most.get().max(count));
                began.set(began.get() || count > 0);
                if began.get() {
                    least.set(least.get().min(count));
                }
            }
        };
        let owner = Rc::new(());
        let other = look.clone();
        discussion.messages.watch(&owner, move |_, _| look());
        session.sending.watch(&owner, move |_, _| other());
        session.draft(&all.id).add(|| choose(session, "transit.bin", bytes(1_000, 2)));
        composer.send().await.unwrap();
        let is_there = |one: &Message| {
            one.seq.is_some() && file(one).is_some_and(|file| file.name == "transit.bin")
        };
        all.lea.until("parti", |_| last(&discussion, is_there).is_some()).await;
        // Ni deux fois, ni disparu un instant.
        assert_eq!((most.get(), least.get()), (1, 1));
    });
}

#[test]
fn several_files_then_the_text() {
    on_screen(async {
        let all = Friends::new().await;
        let session = &all.lea.session;
        let ((discussion, composer), (his, _)) = (all.talk(&all.lea), all.talk(&all.tom));
        let writing = session.draft(&all.id);
        writing.text.set("D'abord".into());
        composer.send().await.unwrap();
        assert!(writing.is_empty());
        let first =
            all.lea.find("le premier", |_| last(&discussion, |one| sent(one, "D'abord"))).await.id;
        for name in ["a.bin", "b.bin"] {
            writing.add(|| choose(session, name, bytes(10, 3)));
        }
        writing.text.set("Et voilà".into());
        writing.reply_to.set(Some(first.clone()));
        composer.send().await.unwrap();
        all.tom.until("tout", |_| last(&his, |one| sent(one, "Et voilà")).is_some()).await;
        let told: Vec<_> = his.messages.get()[1..]
            .iter()
            .map(|one| {
                let name = file(&one.message).map(|file| file.name.clone());
                (name, one.message.reply_to.clone(), one.message.text.clone())
            })
            .collect();
        let expected = [
            (Some("a.bin".into()), Some(first), String::new()),
            (Some("b.bin".into()), None, String::new()),
            (None, None, "Et voilà".into()),
        ];
        assert_eq!(told, expected);
    });
}

#[test]
fn files_that_change_while_they_are_prepared_leave_the_choice() {
    on_screen(async {
        let pc = World::new().computer();
        pc.ready().await;
        let session = &pc.session;
        let (_, composer) = talk(session, "inconnue");
        let writing = session.draft("inconnue");
        let gate = Rc::new(Notify::new());
        let slow = |name: &str, unreadable| {
            let (gate, name) = (gate.clone(), name.to_owned());
            Chosen::new(&name.clone(), session, async move |engine| {
                gate.notified().await;
                let file = Chosen::keep(engine, &name, FileKind::Other, Cursor::new([1])).await?;
                Ok(Ready { file, thumbnail: None, unreadable })
            })
        };
        // Deux à la fois se préparent : le signal est pour chacun.
        let open = async || {
            for _ in 0..4 {
                pause(Duration::from_millis(5)).await;
                gate.notify_waiters();
            }
        };
        assert!(writing.add(|| slow("a", false)) && writing.add(|| slow("b", false)));
        let meanwhile = async {
            pause(Duration::from_millis(5)).await;
            assert_eq!(composer.send().await, Err("files_preparing".into()));
            writing.remove(&writing.chosen.get()[0]);
            open().await;
        };
        let (sent, ()) = tokio::join!(composer.send(), meanwhile);
        assert_eq!(sent, Err("files_changed".into()));
        assert_eq!((writing.chosen.get().len(), writing.leaving.get()), (1, false));

        // Une photo illisible : la personne doit d'abord lire que son lieu partirait avec.
        writing.remove(&writing.chosen.get()[0]);
        writing.add(|| slow("c", true));
        let (sent, ()) = tokio::join!(composer.send(), open());
        assert_eq!(sent, Err("files_changed".into()));
        // Prévenue, elle insiste. Sans compte, le moteur refuse, et tout revient.
        writing.text.set("Tiens".into());
        writing.reply_to.set(Some("x".into()));
        assert!(composer.send().await.is_err());
        assert_eq!(
            (writing.text.get(), writing.reply_to.get()),
            ("Tiens".into(), Some("x".into()))
        );
        assert_eq!(writing.chosen.get().len(), 1);

        // Introuvable, un fichier dit pourquoi, et rien ne part sans lui.
        writing.add(|| Chosen::new("d", session, async |_| Err("file_unreadable".into())));
        assert_eq!(composer.send().await, Err("file_unreadable".into()));
        while writing.chosen.get().len() < MOST {
            assert!(writing.add(|| slow("e", false)));
        }
        assert!(!writing.add(|| unreachable!()));
    });
}

#[test]
fn scheduled_changed_sent_and_removed() {
    on_screen(async {
        let all = Friends::new().await;
        let (lea, session) = (&all.lea, &all.lea.session);
        let ((_, composer), (his, _)) = (all.talk(lea), all.talk(&all.tom));
        let scheduled = Scheduled::new(session, &all.id);
        scheduled.read();
        let at = dates::now() + 3_600;
        let one = |text: &str| {
            let all = scheduled.messages.get()?;
            all.iter().find(|one| one.text == text && one.state == State::Scheduled).cloned()
        };
        let schedule = async |text: &str| {
            session.draft(&all.id).text.set(text.into());
            composer.schedule(at).await.unwrap();
            assert_eq!(session.draft(&all.id).text.get(), "");
            lea.find(text, |_| one(text)).await
        };

        let first = schedule("Bon anniversaire").await;
        assert_eq!(first.at, Some(at));
        scheduled.change(&first, "Joyeux anniversaire", Some(at + 60)).await.unwrap();
        let changed = lea.find("changé", |_| one("Joyeux anniversaire")).await;
        assert_eq!(changed.at, Some(at + 60));
        assert!(scheduled.notice.get().unwrap().starts_with("Partira "));
        scheduled.change(&changed, &changed.text, None).await.unwrap();
        assert_eq!(scheduled.notice.get().as_deref(), Some(words::SENT));
        all.tom
            .until("reçu", |_| last(&his, |one| sent(one, "Joyeux anniversaire")).is_some())
            .await;

        let second = schedule("Finalement non").await;
        scheduled.remove(&second).await.unwrap();
        assert_eq!(scheduled.notice.get().as_deref(), Some(words::MESSAGE_REMOVED));
        assert_eq!(scheduled.messages.get().map(|all| all.len()), Some(0));
        // Changé après avoir été supprimé, comme depuis un autre appareil.
        scheduled.change(&second, "Si", Some(at)).await.unwrap();
        assert_eq!(scheduled.notice.get().as_deref(), Some(words::REMOVED_ELSEWHERE));
    });
}

#[test]
fn reacting_editing_and_deleting() {
    on_screen(async {
        let all = Friends::new().await;
        let (lea, tom) = (&all.lea, &all.tom);
        let ((mine, composer), (his, answers)) = (all.talk(lea), all.talk(tom));
        lea.session.draft(&all.id).text.set("À modifier".into());
        composer.send().await.unwrap();
        let first = lea.find("parti", |_| last(&mine, |one| sent(one, "À modifier"))).await;
        let received = tom.find("reçu", |_| last(&his, |one| one.id == first.id)).await;
        answers.react(&received, Some("👍")).await.unwrap();
        lea.find("👍", |_| last(&mine, |one| one.id == first.id && one.reactions.len() == 1)).await;
        composer.edit(&first, "Modifié").await.unwrap();
        tom.find("modifié", |_| last(&his, |one| one.edited && one.text == "Modifié")).await;
        composer.delete_for_all(&first).await.unwrap();
        tom.find("supprimé", |_| {
            last(&his, |one| one.id == first.id && one.content == Content::Deleted)
        })
        .await;
        answers.delete_for_me(&received).await.unwrap();
        assert_eq!(last(&his, |one| one.id == first.id), None);
    });
}
