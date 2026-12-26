//! Les photos, les fichiers et les actions du moteur, contre un vrai serveur.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

mod support;

use std::{fs, path::Path, sync::atomic::Ordering, time::Duration};

use messagerie_app::{Draft, FileKind, ImageFormat, Post, Prepared, Settings, State, What};
use support::{PASSWORD, Server, bytes, code, draft, post};
use tokio::time::{sleep, timeout};

const MIB: usize = 1024 * 1024;

fn left_in(dir: &Path) -> Vec<String> {
    let files = fs::read_dir(dir.join("files")).unwrap();
    files.map(|file| file.unwrap().file_name().into_string().unwrap()).collect()
}

/// Un premier bloc est arrivé.
fn begun(screen: &support::Screen) -> bool {
    screen.progress.lock().unwrap().iter().any(|(_, done)| *done > 0.0)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_photo_arrives_whole() {
    let server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    let picture = bytes(2 * MIB + 10, 1);
    let kind = FileKind::Image {
        format: ImageFormat::Jpeg,
        width: 40,
        height: 30,
        preview: "AAEC".into(),
    };
    let file = Prepared { kind: kind.clone(), ..lea.prepare("photo.jpg", &picture) };
    let stored = file.stored.id.clone();
    let post = Post { file: Some(file), ..post("La mer") };
    lea.engine.post(id.clone(), vec![post]).await.unwrap();
    lea.eventually("envoyée", |screen| screen.posted.lock().unwrap().len() == 1).await;
    let posted = lea.screen.posted.lock().unwrap()[0].clone();
    assert_eq!(posted.message.text, "La mer");
    assert!(lea.screen.leaving.lock().unwrap().is_empty());
    let progress = lea.screen.progress.lock().unwrap().clone();
    assert_eq!(progress.first(), Some(&(stored.clone(), 0.0)));
    assert_eq!(progress.last(), Some(&(stored, 1.0)));

    tom.receives("La mer").await;
    let [(message, file)] = &tom.files(&id).await[..] else { panic!("une seule photo") };
    assert_eq!(
        (&file.kind, file.name.as_str(), file.size),
        (&kind, "photo.jpg", 2 * MIB as i64 + 10)
    );
    assert!(tom.read(file).is_none(), "rien n'arrive sans être demandé");
    tom.engine.download(id.clone(), message.clone()).await.unwrap();
    assert!(tom.read(file).unwrap() == picture);
    lea.eventually("partie", |screen| {
        let told = screen.posted.lock().unwrap();
        told[0].outgoing == posted.outgoing
    })
    .await;
    let [(mine, file)] = &lea.files(&id).await[..] else { panic!("une seule photo") };
    assert!(lea.read(file).unwrap() == picture, "la sienne n'est pas à télécharger");

    // Supprimée pour tous, elle quitte les deux appareils.
    lea.engine.delete_for_all(id.clone(), mine.id.clone()).await.unwrap();
    assert!(left_in(dirs[0].path()).is_empty());
    let what =
        |news: &messagerie_app::News| news.changes.iter().any(|one| one.what == What::Deleted);
    tom.until(what).await;
    assert!(left_in(dirs[1].path()).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn several_files_arrive_in_order() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    // Le premier est le plus long à monter.
    let sizes = [3 * MIB, 10, 0, MIB];
    let mut posts: Vec<_> = sizes
        .iter()
        .enumerate()
        .map(|(at, size)| {
            let file = lea.prepare(&format!("{at}.bin"), &bytes(*size, at as u8));
            Post { file: Some(file), ..post("") }
        })
        .collect();
    posts.push(post("et voilà"));
    lea.engine.post(id.clone(), posts).await.unwrap();
    assert_eq!(lea.screen.leaving.lock().unwrap().len(), 5);
    tom.receives("et voilà").await;
    let files = tom.files(&id).await;
    let names: Vec<_> = files.iter().map(|(_, file)| file.name.as_str()).collect();
    assert_eq!(names, ["0.bin", "1.bin", "2.bin", "3.bin"]);
    for (at, (message, file)) in files.iter().enumerate() {
        tom.engine.download(id.clone(), message.clone()).await.unwrap();
        assert!(tom.read(file).unwrap() == bytes(sizes[at], at as u8), "{at}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_app_finishes_sending() {
    let mut server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    server.go_away().await;
    let content = bytes(MIB + 5, 3);
    lea.post(&id, vec![lea.prepare("film.mp4", &content)]).await;
    let abandoned = lea.prepare("jamais.txt", b"rien");
    drop(lea);
    sleep(Duration::from_millis(200)).await;

    let lea = server.open(dirs[0].path()).await;
    lea.engine.set_active(true);
    lea.eventually("retrouvé", |screen| screen.leaving.lock().unwrap().len() == 1).await;
    let shown = lea.screen.leaving.lock().unwrap()[0].clone();
    assert_eq!(shown.conversation, id);
    assert!(lea.read(&shown.file.unwrap()).unwrap() == content, "visible en attendant");
    assert!(!left_in(dirs[0].path()).iter().any(|name| name.contains(&abandoned.stored.id)));
    server.come_back().await;
    lea.engine.network_changed();
    lea.eventually("parti", |screen| screen.posted.lock().unwrap().len() == 1).await;
    drop(lea);
    // Rouverte, elle n'a plus rien à envoyer.
    let lea = server.open(dirs[0].path()).await;
    lea.engine.set_active(true);
    sleep(Duration::from_millis(300)).await;
    assert!(lea.screen.leaving.lock().unwrap().is_empty());
    tom.engine.network_changed();
    lea.write(&id, "fini").await;
    tom.receives("fini").await;
    assert_eq!(tom.files(&id).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cut_download_goes_on() {
    let mut server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    let content = bytes(6 * MIB, 4);
    lea.post(&id, vec![lea.prepare("gros.bin", &content)]).await;
    lea.eventually("parti", |screen| screen.posted.lock().unwrap().len() == 1).await;
    lea.write(&id, "reçu ?").await;
    tom.receives("reçu ?").await;
    let (message, file) = tom.files(&id).await.remove(0);

    // La personne annule.
    server.slowness.store(80, Ordering::SeqCst);
    let asked = tom.engine.download(id.clone(), message.clone());
    tokio::select! {
        _ = asked => panic!("déjà fini"),
        () = tom.eventually("un premier bloc", begun) => {}
    }
    sleep(Duration::from_millis(200)).await;
    let before = tom.screen.progress.lock().unwrap().len();
    sleep(Duration::from_millis(200)).await;
    assert_eq!(tom.screen.progress.lock().unwrap().len(), before, "vraiment arrêté");
    assert!(left_in(dirs[1].path())[0].ends_with(".part"));

    // Une app qui ne sait pas abandonner son appel, comme celle de Windows.
    let asked = tokio::spawn({
        let (engine, id, message) = (tom.engine.clone(), id.clone(), message.clone());
        async move { engine.download(id, message).await }
    });
    sleep(Duration::from_millis(100)).await;
    tom.engine.stop_download(&file.id);
    let stopped = timeout(Duration::from_millis(500), asked).await.expect("arrêté tout de suite");
    assert_eq!(stopped.unwrap().unwrap_err().to_string(), "stopped");
    let before = tom.screen.progress.lock().unwrap().len();
    sleep(Duration::from_millis(200)).await;
    assert_eq!(tom.screen.progress.lock().unwrap().len(), before, "vraiment arrêté");
    // Rien n'arrive : rien à arrêter.
    tom.engine.stop_download(&file.id);

    // Redemandé deux fois à la fois, puis le réseau tombe et revient.
    let (engine, again) = (tom.engine.clone(), message.clone());
    let first = tokio::spawn({
        let (engine, id, message) = (engine.clone(), id.clone(), message);
        async move { engine.download(id, message).await }
    });
    let second = tokio::spawn({
        let id = id.clone();
        async move { engine.download(id, again).await }
    });
    sleep(Duration::from_millis(100)).await;
    server.go_away().await;
    sleep(Duration::from_millis(100)).await;
    server.slowness.store(0, Ordering::SeqCst);
    server.come_back().await;
    tom.engine.network_changed();
    first.await.unwrap().unwrap();
    second.await.unwrap().unwrap();
    assert!(tom.read(&file).unwrap() == content);
    let progress = tom.screen.progress.lock().unwrap();
    let restarted = progress.iter().filter(|(_, done)| (*done - 1.0 / 6.0).abs() < 0.01).count();
    assert_eq!(restarted, 1, "le premier bloc n'est venu qu'une fois");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_file_waits_for_the_person() {
    let server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    server.slowness.store(100, Ordering::SeqCst);
    let files = vec![lea.prepare("a.bin", &bytes(3 * MIB, 1)), lea.prepare("b.bin", b"b")];
    lea.post(&id, files).await;
    let first = lea.screen.leaving.lock().unwrap()[0].id.clone();
    assert!(lea.engine.cancel(first.clone()));
    assert!(!lea.engine.cancel(first));
    lea.eventually("le second part", |screen| screen.posted.lock().unwrap().len() == 1).await;
    server.slowness.store(0, Ordering::SeqCst);
    assert_eq!(lea.files(&id).await.len(), 1);

    tom.engine.remove_friend(id.clone()).await.unwrap();
    let removed = |news: &messagerie_app::News| {
        news.conversations[0].friendship != messagerie_app::Friendship::Friends
    };
    lea.until(removed).await;
    lea.post(&id, vec![lea.prepare("c.bin", b"c")]).await;
    let failed = |screen: &support::Screen| {
        screen.leaving.lock().unwrap().iter().any(|one| one.failure.is_some())
    };
    lea.eventually("refusé", failed).await;
    let refused = lea.screen.leaving.lock().unwrap()[0].clone();
    assert_eq!(refused.failure.as_deref(), Some("not_friends"));
    lea.engine.retry(refused.id.clone());
    assert!(lea.screen.leaving.lock().unwrap()[0].failure.is_none());
    lea.eventually("encore refusé", failed).await;
    lea.engine.cancel(refused.id);
    assert!(lea.screen.leaving.lock().unwrap().is_empty());

    // Retiré de la liste, l'ami emporte ses fichiers ; et le compte, tout le reste.
    assert_eq!(left_in(dirs[0].path()).len(), 1);
    lea.engine.remove_friend(id).await.unwrap();
    assert!(left_in(dirs[0].path()).is_empty());
    drop(lea.prepare("d.bin", b"d"));
    assert_eq!(left_in(dirs[0].path()).len(), 1);
    lea.engine.logout().await.unwrap();
    assert!(left_in(dirs[0].path()).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn two_posts_never_share_a_number() {
    let server = Server::start().await;
    let (lea, _tom, id, _dirs) = server.friends().await;
    for count in 1..=2 {
        lea.post(&id, vec![lea.prepare("a.bin", b"a")]).await;
        lea.eventually("parti", |screen| screen.posted.lock().unwrap().len() == count).await;
    }
    let posted = lea.screen.posted.lock().unwrap();
    assert_ne!(posted[0].outgoing, posted[1].outgoing, "l'écran les prendrait pour le même");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_leaves_with_its_message() {
    let server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    let big = bytes(6 * MIB, 4);
    lea.post(&id, vec![lea.prepare("a.bin", b"a"), lea.prepare("gros.bin", &big)]).await;
    lea.eventually("partis", |screen| screen.posted.lock().unwrap().len() == 2).await;
    lea.write(&id, "reçus ?").await;
    tom.receives("reçus ?").await;
    let files = tom.files(&id).await;
    tom.engine.download(id.clone(), files[0].0.clone()).await.unwrap();

    // Même arrivé à moitié.
    server.slowness.store(80, Ordering::SeqCst);
    tom.screen.progress.lock().unwrap().clear();
    let asked = tom.engine.download(id.clone(), files[1].0.clone());
    tokio::select! {
        _ = asked => panic!("déjà fini"),
        () = tom.eventually("un premier bloc", begun) => {}
    }
    server.slowness.store(0, Ordering::SeqCst);
    sleep(Duration::from_millis(200)).await;
    assert_eq!(left_in(dirs[1].path()).len(), 2);
    lea.engine.delete_for_all(id.clone(), files[1].0.id.clone()).await.unwrap();
    let gone =
        |news: &messagerie_app::News| news.changes.iter().any(|one| one.what == What::Deleted);
    tom.until(gone).await;
    assert_eq!(left_in(dirs[1].path()).len(), 1);

    // Effacé pour nous seuls, depuis un autre appareil.
    let account = tom.engine.account().await.unwrap().id;
    let elsewhere = tempfile::tempdir().unwrap();
    let other = server.open(elsewhere.path()).await;
    other.engine.set_active(true);
    other.engine.login(account, PASSWORD.into()).await.unwrap();
    other.engine.delete_for_me(id.clone(), files[0].0.id.clone()).await.unwrap();
    for _ in 0..100 {
        if left_in(dirs[1].path()).is_empty() {
            return;
        }
        sleep(Duration::from_millis(50)).await;
    }
    panic!("le fichier est resté");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_friend_takes_what_was_leaving() {
    let server = Server::start().await;
    let (lea, _tom, id, dirs) = server.friends().await;
    server.slowness.store(200, Ordering::SeqCst);
    lea.post(&id, vec![lea.prepare("gros.bin", &bytes(6 * MIB, 4))]).await;
    lea.engine.remove_friend(id).await.unwrap();
    lea.eventually("oublié", |screen| screen.leaving.lock().unwrap().is_empty()).await;
    assert!(left_in(dirs[0].path()).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_tells_whether_it_was_in_time() {
    let server = Server::start().await;
    let (lea, _tom, id, _dirs) = server.friends().await;
    lea.post(&id, vec![lea.prepare("a.bin", b"a")]).await;
    lea.eventually("parti", |screen| screen.posted.lock().unwrap().len() == 1).await;
    let posted = lea.screen.posted.lock().unwrap()[0].outgoing.clone();
    assert!(!lea.engine.cancel(posted));
    server.slowness.store(200, Ordering::SeqCst);
    lea.post(&id, vec![lea.prepare("gros.bin", &bytes(3 * MIB, 4))]).await;
    let leaving = lea.screen.leaving.lock().unwrap()[0].id.clone();
    assert!(lea.engine.cancel(leaving));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_vanishing_photo_does_not_stay() {
    let server = Server::start().await;
    let (lea, tom, id, dirs) = server.friends().await;
    lea.engine.set_timer(id.clone(), Some(3_600)).await.unwrap();
    lea.post(&id, vec![lea.prepare("a.jpg", b"courte")]).await;
    lea.eventually("partie", |screen| screen.posted.lock().unwrap().len() == 1).await;
    lea.write(&id, "vue ?").await;
    tom.receives("vue ?").await;
    let (message, file) = tom.files(&id).await.remove(0);
    assert_eq!(message.lasts, Some(3_600));
    tom.engine.download(id, message).await.unwrap();
    assert_eq!(tom.read(&file).unwrap(), b"courte");
    tom.engine.set_active(false);
    assert!(left_in(dirs[1].path()).is_empty());
    lea.engine.set_active(false);
    assert_eq!(left_in(dirs[0].path()), [""; 0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn messages_change_on_both_sides() {
    let server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    let sent = lea.write(&id, "Bonjuor").await;
    tom.receives("Bonjuor").await;
    let changed = |what: What| {
        move |news: &messagerie_app::News| news.changes.iter().any(|one| one.what == what)
    };
    lea.engine.edit(id.clone(), sent.id.clone(), "Bonjour".into(), None).await.unwrap();
    tom.until(changed(What::Edited { text: "Bonjour".into() })).await;
    tom.engine.react(id.clone(), sent.id.clone(), Some("👍".into())).await.unwrap();
    lea.until(changed(What::Reaction { emoji: Some("👍".into()) })).await;
    tom.engine.react(id.clone(), sent.id.clone(), None).await.unwrap();
    lea.until(changed(What::Reaction { emoji: None })).await;
    let found = tom.engine.find(id.clone(), vec![sent.id.clone()]).await.unwrap();
    assert_eq!((found[0].text.as_str(), found[0].edited), ("Bonjour", true));
    assert_eq!(
        code(tom.engine.react(id.clone(), sent.id.clone(), Some("oui".into())).await),
        "invalid_message"
    );
    tom.engine.delete_for_me(id.clone(), sent.id.clone()).await.unwrap();
    assert!(tom.engine.messages(id.clone(), None).await.unwrap().messages.is_empty());
    assert_eq!(lea.engine.messages(id, None).await.unwrap().messages.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_waits_for_its_time() {
    let mut server = Server::start().await;
    let (lea, tom, id, _dirs) = server.friends().await;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let at = i64::try_from(now.as_secs()).unwrap() + 3_600;
    let planned = Draft { at: Some(at), ..draft("Bon anniversaire") };
    server.go_away().await;
    let sent = lea.engine.send(id.clone(), planned).await.unwrap();
    assert_eq!((sent.state, sent.at), (State::Pending, Some(at)));
    assert_eq!(lea.engine.scheduled_here(id.clone()).await.unwrap().len(), 1);
    server.come_back().await;
    lea.engine.network_changed();
    lea.until(|news| news.conversations[0].scheduled == 1).await;
    let file = lea.prepare("carte.jpg", b"carte");
    let with_file = Post { file: Some(file), at: Some(at + 60), ..post("La carte") };
    lea.engine.post(id.clone(), vec![with_file]).await.unwrap();
    lea.until(|news| news.conversations[0].scheduled == 2).await;
    sleep(Duration::from_millis(300)).await;
    let listed = lea.engine.scheduled(id.clone()).await.unwrap();
    assert_eq!(listed.iter().map(|one| one.at).collect::<Vec<_>>(), [Some(at), Some(at + 60)]);
    assert!(listed.iter().all(|one| one.state == State::Scheduled));

    lea.engine.unschedule(id.clone(), listed[1].id.clone()).await.unwrap();
    let changed = Draft { at: Some(at + 5), ..draft("Joyeux anniversaire") };
    lea.engine.reschedule(id.clone(), listed[0].id.clone(), changed).await.unwrap();
    let listed = lea.engine.scheduled(id.clone()).await.unwrap();
    assert_eq!((listed.len(), listed[0].text.as_str()), (1, "Joyeux anniversaire"));
    lea.engine.reschedule(id.clone(), listed[0].id.clone(), draft("Maintenant")).await.unwrap();
    tom.receives("Maintenant").await;
    assert_eq!(code(lea.engine.unschedule(id, listed[0].id.clone()).await), "message_gone");
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_stay() {
    let server = Server::start().await;
    let (lea, _dir) = server.person("Léa").await;
    let first = lea.engine.settings().await.unwrap();
    assert_eq!(first, Settings { presence: true, keep: None });
    lea.engine.show_presence(false).await.unwrap();
    lea.engine.keep_messages(Some(86_400)).await.unwrap();
    let after = Settings { presence: false, keep: Some(86_400) };
    assert_eq!(lea.engine.settings().await.unwrap(), after);
    lea.engine.keep_messages(None).await.unwrap();
    assert_eq!(lea.engine.settings().await.unwrap().keep, None);
    let storage = lea.engine.storage_use().await.unwrap();
    assert!(storage.used == 0 && storage.limit > 0);
    assert_eq!(
        code(lea.engine.delete_account("pas le bon mot".into()).await),
        "invalid_credentials"
    );
    lea.engine.delete_account(PASSWORD.into()).await.unwrap();
}
