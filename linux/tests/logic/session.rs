//! La session et le moteur, contre un vrai serveur.

use std::{fs, time::Duration};

use messagerie_app::{Draft, Friendship, State};
use messagerie_linux::{
    rows,
    session::{Received, Screen, Session, Stage, Trouble},
    words,
};

use crate::{
    computer::{Computer, PASSWORD, World, on_screen, pause},
    support::draft,
};

fn top(session: &Session) -> Screen {
    session.screens.get().last().unwrap().clone()
}

fn unconfirmed(session: &Session) -> Option<String> {
    session.account.get()?.unconfirmed_code
}

fn is_open(session: &Session) -> bool {
    matches!(session.invitation.get(), Some(Received::Open { .. }))
}

#[test]
fn an_account_survives_the_closing() {
    on_screen(async {
        let world = World::new();
        let mut pc = world.computer();
        pc.ready().await;
        assert_eq!(top(&pc.session), Screen::Welcome);
        let short =
            pc.session.attempt(async |engine| engine.register("Léa".into(), "court".into()).await);
        assert_eq!(short.await.unwrap_err(), "password_too_short");
        let good =
            pc.session.attempt(async |engine| engine.register("Léa".into(), PASSWORD.into()).await);
        good.await.unwrap();
        let code = pc.find("le code", unconfirmed).await;
        assert_eq!(code.len(), 29);

        // Fermée avant d'avoir noté le code : elle rouvre dessus.
        pc.restart();
        assert_eq!(pc.find("le même code", unconfirmed).await, code);
        pc.ready().await;
        pc.session.attempt(async |engine| engine.confirm_code().await).await.unwrap();
        pc.until("le code confirmé", |session| unconfirmed(session).is_none()).await;
        assert_eq!(top(&pc.session), Screen::Conversations);

        // Ce qu'elle garde ne se lit pas sans la clé, et personne d'autre n'y a accès.
        for file in fs::read_dir(pc.dir.path()).unwrap().map(|one| one.unwrap().path()) {
            if file.is_file() {
                let kept = fs::read(file).unwrap();
                assert!(!kept.windows("Léa".len()).any(|part| part == "Léa".as_bytes()));
            }
        }
    });
}

#[test]
fn leaving_and_coming_back() {
    on_screen(async {
        let pc = World::new().computer();
        let account = pc.sign_up("Tom").await;
        let session = &pc.session;
        session.leaving(session.attempt(async |engine| engine.logout().await)).await.unwrap();
        pc.until("l'accueil", |session| session.account.get().is_none()).await;
        assert_eq!((top(session), session.notice.get()), (Screen::Welcome, None));
        let wrong = "un autre mot de passe";
        let login = async |password: &str| {
            let (id, password) = (account.id.clone(), password.to_owned());
            session.attempt(async |engine| engine.login(id, password).await).await
        };
        assert_eq!(login(wrong).await.unwrap_err(), "invalid_credentials");
        login(PASSWORD).await.unwrap();
        pc.until("la liste", |session| top(session) == Screen::Conversations).await;
        assert_eq!(session.account.get().unwrap().name, "Tom");
    });
}

#[test]
fn disconnected_from_another_device() {
    on_screen(async {
        let world = World::new();
        let (pc, other) = (world.computer(), world.computer());
        let id = pc.sign_up("Tom").await.id;
        other.ready().await;
        other
            .session
            .attempt(async |engine| engine.login(id, PASSWORD.into()).await)
            .await
            .unwrap();
        let devices = other.session.attempt(async |engine| engine.devices().await).await.unwrap();
        let first = devices.into_iter().find(|one| !one.current).unwrap();
        assert_eq!(first.name.as_deref(), Some("PC d'essai"));
        other.session.attempt(async |engine| engine.disconnect(first.id).await).await.unwrap();
        pc.until("déconnecté", |session| top(session) == Screen::Login).await;
        assert_eq!(pc.session.notice.get().as_deref(), Some(words::ERROR_SESSION_REVOKED));
    });
}

#[test]
fn friends_by_link() {
    on_screen(async {
        let world = World::new();
        let (lea, mut tom) = (world.computer(), world.computer());
        lea.sign_up("Léa").await;
        let secret = lea.invite().await;

        // Tom n'a pas encore de compte : le lien attend qu'il en crée un.
        tom.ready().await;
        tom.session.open_link(&secret);
        tom.until("l'invitation", is_open).await;
        tom.restart();
        tom.until("l'invitation gardée", |session| top(session) == Screen::Invited).await;
        assert!(is_open(&tom.session));
        tom.sign_up("Tom").await;
        tom.until("la discussion", |session| matches!(top(session), Screen::Conversation(_))).await;
        lea.until("l'ami", |session| {
            session
                .conversations
                .get()
                .iter()
                .any(|one| one.name == "Tom" && rows::are_friends(one))
        })
        .await;

        // Il ne sert qu'une fois, et le sien ne sert à rien.
        lea.session.open_link(&secret);
        lea.until("refusé", |session| {
            let received = session.invitation.get();
            matches!(received, Some(Received::Failed { error, .. }) if messagerie_linux::session::is_gone(&error))
        })
        .await;
        lea.session.refuse();
        assert_eq!(top(&lea.session), Screen::Conversations);
        let again = tom.invite().await;
        lea.session.open_link(&again);
        lea.until("déjà amis", |session| matches!(top(session), Screen::Conversation(_))).await;
        assert_eq!(lea.session.notice.get().as_deref(), Some(words::ERROR_ALREADY_FRIENDS));
    });
}

async fn talk(lea: &Computer, tom: &Computer) -> String {
    let id = lea.befriend(tom).await;
    tom.until("la liste", |session| !session.conversations.get().is_empty()).await;
    id
}

#[test]
fn they_write_to_each_other() {
    on_screen(async {
        let world = World::new();
        let (lea, tom) = (world.computer(), world.computer());
        let id = talk(&lea, &tom).await;
        lea.session.wrote(&id);
        tom.until("elle écrit", |session| session.typing.get().contains(&id)).await;

        let discussion = lea.session.discuss(&id);
        discussion.load();
        let send =
            lea.session.ask(async |engine| engine.send(id.clone(), draft("Coucou 🙂")).await);
        discussion.send("Coucou 🙂", None, send).await.unwrap();
        tom.until("le message", |session| {
            let all = session.conversations.get();
            all[0].unread == 1 && all[0].last.as_ref().is_some_and(|last| last.text == "Coucou 🙂")
        })
        .await;
        assert!(!tom.session.typing.get().contains(&id));
        lea.reads("arrivé", &discussion, |all| {
            matches!(all, [one] if one.message.state == State::Sent && one.key == "written-0")
        })
        .await;
        tom.session.attempt(async |engine| engine.mark_read(id.clone()).await).await.unwrap();
        lea.until("lu", |session| session.conversations.get()[0].friend_read.is_some()).await;

        // Retiré, l'autre garde la discussion.
        tom.session.open_conversation(&id);
        tom.session.attempt(async |engine| engine.remove_friend(id.clone()).await).await.unwrap();
        tom.until("sa liste vide", |session| session.conversations.get().is_empty()).await;
        assert_eq!(top(&tom.session), Screen::Conversations);
        lea.until("plus amis", |session| {
            session.conversations.get()[0].friendship == Friendship::Removed
        })
        .await;
    });
}

#[test]
fn what_cannot_be_read_is_erased_only_when_asked() {
    on_screen(async {
        let world = World::new();
        let mut pc = world.computer();
        pc.sign_up("Léa").await;
        pc.session.close();
        let key = pc.dir.path().join("key");
        let mut damaged = fs::read(&key).unwrap();
        damaged[31] ^= 1;
        fs::write(&key, damaged).unwrap();
        pc.restart();
        let failed =
            |trouble| move |session: &Session| session.stage.get() == Stage::Failed(trouble);
        pc.until("en panne", failed(Trouble::Unreadable)).await;
        pc.session.open();
        pc.until("bloquée", failed(Trouble::Stuck)).await;
        pc.session.start_over().await.unwrap();
        pc.ready().await;
        assert_eq!((top(&pc.session), pc.session.account.get()), (Screen::Welcome, None));
    });
}

/// Plus de place, un disque débranché : tout effacer n'y changerait rien.
#[test]
fn a_passing_failure_erases_nothing() {
    on_screen(async {
        let world = World::new();
        let mut pc = world.computer();
        pc.sign_up("Léa").await;
        pc.session.close();
        pause(Duration::from_millis(500)).await;
        let (file, aside) = (pc.dir.path().join("messagerie.db"), pc.dir.path().join("ailleurs"));
        for beside in ["messagerie.db-wal", "messagerie.db-shm"] {
            let _ = fs::remove_file(pc.dir.path().join(beside));
        }
        fs::rename(&file, &aside).unwrap();
        fs::create_dir(&file).unwrap();
        pc.restart();
        for _ in 0..3 {
            pc.until("en panne", |session| session.stage.get() == Stage::Failed(Trouble::Passing))
                .await;
            pc.session.open();
        }
        pc.until("encore en panne", |session| {
            session.stage.get() == Stage::Failed(Trouble::Passing)
        })
        .await;

        fs::remove_dir(&file).unwrap();
        fs::rename(&aside, &file).unwrap();
        pc.session.open();
        pc.until("le compte de retour", |session| session.account.get().is_some()).await;
    });
}

#[test]
fn a_started_message_survives_the_closing() {
    on_screen(async {
        let world = World::new();
        let (mut lea, tom) = (world.computer(), world.computer());
        let id = lea.befriend(&tom).await;
        lea.session.draft(&id).text.set("Je pens".into());
        lea.session.draft(&id).text.set("Je pensais à toi".into());
        lea.session.finish().await;
        lea.restart();
        lea.ready().await;
        assert_eq!(lea.session.draft(&id).text.get(), "Je pensais à toi");

        // Sans fermer proprement, comme quand l'ordinateur s'éteint.
        lea.session.draft(&id).text.set("Autre chose".into());
        pause(Duration::from_millis(1_500)).await;
        lea.restart();
        lea.ready().await;
        assert_eq!(lea.session.draft(&id).text.get(), "Autre chose");

        lea.session.draft(&id).text.set(String::new());
        lea.session.finish().await;
        lea.restart();
        lea.ready().await;
        assert_eq!(lea.session.draft(&id).text.get(), "");
    });
}

#[test]
fn a_message_that_does_not_leave_gives_its_text_back() {
    on_screen(async {
        let pc = World::new().computer();
        let writing = pc.session.draft("d");
        writing.give_back("Salut");
        assert_eq!(writing.text.get(), "Salut");
        writing.text.set("Autre chose".into());
        writing.give_back("Salut");
        assert_eq!(writing.text.get(), "Salut\nAutre chose");
    });
}

/// « Envoyer », puis la croix, tout de suite.
#[test]
fn closing_waits_for_what_is_being_saved() {
    on_screen(async {
        let world = World::new();
        let (mut lea, tom) = (world.computer(), world.computer());
        let id = lea.befriend(&tom).await;
        let last = Draft { text: "Juste avant de partir".into(), ..draft("") };
        lea.session.run(async move |session| {
            session.attempt(async |engine| engine.send(id, last).await).await.unwrap();
        });
        lea.session.finish().await;
        lea.restart();
        lea.until("gardé", |session| {
            let all = session.conversations.get();
            let last = all.first().and_then(|one| one.last.as_ref());
            last.is_some_and(|last| last.text == "Juste avant de partir")
        })
        .await;

        // Et pendant la création d'un compte : le code de secours sera montré à la réouverture.
        let mut zoe = world.computer();
        zoe.ready().await;
        let form = messagerie_linux::form::Form::new(&zoe.session, words::Asked::Other);
        zoe.session.run(async move |_| {
            assert!(
                form.submit(async |engine| engine.register("Zoé".into(), PASSWORD.into()).await)
                    .await
            );
        });
        zoe.session.finish().await;
        zoe.restart();
        zoe.find("le code", unconfirmed).await;
    });
}

#[test]
fn one_discussion_at_a_time() {
    on_screen(async {
        let world = World::new();
        let (lea, tom) = (world.computer(), world.computer());
        let id = lea.befriend(&tom).await;
        let session = &lea.session;
        session.go(Screen::Account);
        session.open_conversation(&id);
        assert_eq!(
            session.screens.get(),
            [Screen::Conversations, Screen::Conversation(id.clone())]
        );
        session.go(Screen::Friend(id.clone()));
        session.open_conversation(&id);
        assert_eq!(session.screens.get(), [Screen::Conversations, Screen::Conversation(id)]);
        session.back();
        session.back();
        assert_eq!(session.screens.get(), [Screen::Conversations]);
    });
}

/// Revenue pendant l'attente, la personne ne doit pas reculer une deuxième fois.
#[test]
fn a_late_answer_closes_only_its_own_screen() {
    on_screen(async {
        let pc = World::new().computer();
        pc.sign_up("Tom").await;
        pc.session.go(Screen::Account);
        pc.session.go(Screen::RenewCode);
        pc.session.leave(&Screen::RenewCode);
        assert_eq!(top(&pc.session), Screen::Account);
        pc.session.leave(&Screen::RenewCode);
        assert_eq!(top(&pc.session), Screen::Account);
    });
}

#[test]
fn a_draft_the_disk_refused_is_tried_again() {
    on_screen(async {
        let world = World::new();
        let (mut lea, tom) = (world.computer(), world.computer());
        let id = lea.befriend(&tom).await;
        lea.session.close();
        lea.session.draft(&id).text.set("Je finis demain".into());
        pause(Duration::from_millis(1_300)).await;
        // De la place à nouveau.
        lea.session.open();
        lea.ready().await;
        lea.session.finish().await;
        lea.restart();
        lea.ready().await;
        assert_eq!(lea.session.draft(&id).text.get(), "Je finis demain");
    });
}
