//! Les fichiers : ce qu'ils sont, leur place à l'écran, et leur copie hors de l'app.

use std::{
    cell::RefCell,
    fs,
    io::Cursor,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    rc::Rc,
    sync::Arc,
};

use messagerie_app::{Content, Contents, File, FileKind, Message};
use messagerie_linux::{
    files::{self, is_film, is_picture},
    shelved::LARGEST_UNASKED,
    words,
    writing::Chosen,
};

use crate::{
    composer::{Friends, choose, file, last},
    computer::{Computer, World, on_screen},
};

#[test]
fn pictures_and_films_are_known_by_their_ending() {
    let kinds = |name| (is_picture(name), is_film(name));
    for name in ["IMG_1.JPG", "photo.jpeg", "vieille.heic", "anime.gif"] {
        assert_eq!(kinds(name), (true, false), "{name}");
    }
    for name in ["vacances.mp4", "film.WebM"] {
        assert_eq!(kinds(name), (false, true), "{name}");
    }
    // Un dessin fait de traits n'a pas de lieu, et peut contenir du code.
    for name in ["logo.svg", "jpg", ".jpg", "facture.jpg.exe"] {
        assert_eq!(kinds(name), (false, false), "{name}");
    }
}

#[test]
fn a_picture_has_its_place_before_it_arrives() {
    let place = |wide, high, room| {
        let (width, height) = files::place(wide, high, room);
        (width.round() as i32, height.round() as i32)
    };
    // Aussi large que la place, puis aussi haute.
    assert_eq!(place(4_000, 3_000, 500.), (300, 225));
    assert_eq!(place(3_000, 4_000, 500.), (255, 340));
    assert_eq!(place(4_000, 3_000, 200.), (200, 150));
    // Jamais agrandie, mais assez grande pour être touchée.
    assert_eq!(place(200, 200, 500.), (200, 200));
    assert_eq!(place(10, 10, 500.), (112, 112));
    // Un trait reste assez haut, ou assez large.
    assert_eq!(place(2_000, 20, 500.), (300, 120));
    assert_eq!(place(20, 2_000, 500.), (112, 224));
    // L'ami peut dire n'importe quoi.
    assert_eq!(place(0, 0, 500.), (112, 112));
    assert_eq!(place(u32::MAX, 1, 500.), (300, 120));
}

/// De quoi lire un fichier que le moteur vient de garder, chiffré.
async fn kept(pc: &Computer, bytes: Vec<u8>) -> Arc<Contents> {
    let engine = pc.session.attempt(async |engine| Ok(engine)).await.unwrap();
    let made = Chosen::keep(engine, "x", FileKind::Other, Cursor::new(bytes)).await.unwrap();
    let file = File {
        id: made.stored.id,
        key: String::new(),
        size: made.stored.size,
        name: "x".into(),
        kind: FileKind::Other,
    };
    pc.session.contents(&file).unwrap()
}

fn names(folder: &Path) -> Vec<String> {
    let all = fs::read_dir(folder).unwrap();
    let mut all: Vec<_> = all.map(|one| one.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

#[test]
fn a_file_is_saved_beside_the_others() {
    on_screen(async {
        let pc = World::new().computer();
        pc.ready().await;
        let folder = tempfile::tempdir().unwrap();
        let bytes = "é".repeat(1_500_000).into_bytes();
        let contents = kept(&pc, bytes.clone()).await;
        let save = |name| {
            let made = files::save(&contents, folder.path(), name).unwrap();
            made.file_name().unwrap().to_str().unwrap().to_owned()
        };
        assert_eq!(save("a.txt"), "a.txt");
        // Rien n'est remplacé.
        assert_eq!(save("a.txt"), "a (1).txt");
        assert_eq!(save("a.txt"), "a (2).txt");
        assert_eq!(save("../../x.sh"), "x.sh");
        assert_eq!(save(".bashrc"), "bashrc");
        // Un raccourci qui mène ailleurs n'est pas suivi.
        symlink(folder.path().join("ailleurs"), folder.path().join("b.txt")).unwrap();
        assert_eq!(save("b.txt"), "b (1).txt");
        assert!(!folder.path().join("ailleurs").exists());
        for one in ["a.txt", "a (2).txt", "x.sh"] {
            let path = folder.path().join(one);
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o111, 0);
        }
        // Un très long nom garde la place de son numéro.
        let long = format!("{}.txt", "é".repeat(400));
        assert_ne!(save(&long), save(&long));

        // Illisible à mi-chemin : il n'en reste pas un morceau.
        let before = names(folder.path());
        let mut shelf = vec![pc.dir.path().to_owned()];
        while let Some(one) = shelf.pop() {
            for one in fs::read_dir(one).unwrap().map(|one| one.unwrap().path()) {
                if one.is_dir() {
                    shelf.push(one);
                } else if one.metadata().unwrap().len() > 2_500_000 {
                    let whole = fs::OpenOptions::new().write(true).open(one).unwrap();
                    whole.set_len(2_500_000).unwrap();
                }
            }
        }
        assert!(files::save(&contents, folder.path(), "c.txt").is_err());
        assert_eq!(names(folder.path()), before);
    });
}

fn named<'a>(name: &'a str) -> impl Fn(&Message) -> bool + 'a {
    move |one| one.seq.is_some() && file(one).is_some_and(|file| file.name == name)
}

#[test]
fn a_received_file_is_fetched_then_saved() {
    on_screen(async {
        let all = Friends::new().await;
        let (lea, tom) = (&all.lea, &all.tom);
        let ((_, composer), (his, _)) = (all.talk(lea), all.talk(tom));
        let send = async |name: &str, contents: &[u8]| {
            let writing = lea.session.draft(&all.id);
            writing.add(|| choose(&lea.session, name, contents.to_vec()));
            composer.send().await.unwrap();
            tom.find(name, |_| last(&his, named(name))).await
        };
        let message = send("a.txt", b"bonjour").await;
        let shelved = tom.session.shelf(&all.id, &message).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let told = Rc::new(RefCell::new(Vec::new()));
        shelved.told.watch(&told, |told, now| told.borrow_mut().push(now));
        // Deux clics de suite : une seule copie.
        let save = || shelved.save(folder.path(), "Téléchargements");
        tokio::join!(save(), save());
        assert_eq!(*told.borrow(), [Some(words::saved_in("Téléchargements"))]);
        assert_eq!(names(folder.path()), ["a.txt"]);
        shelved.save(&folder.path().join("absent"), "Absent").await;
        assert_eq!(told.borrow()[1..], [None, Some(words::SAVE_FAILED.to_owned())]);

        // Supprimé avant qu'on le demande.
        let gone = send("b.txt", &[1]).await;
        lea.until("le sien", |session| session.sending.get().is_empty()).await;
        composer.delete_for_all(&gone).await.unwrap();
        let is_gone = |one: &Message| one.id == gone.id && one.content == Content::Deleted;
        tom.until("supprimé", |_| last(&his, is_gone).is_some()).await;
        let lost = tom.session.shelf(&all.id, &gone).unwrap();
        lost.save(folder.path(), "Téléchargements").await;
        assert_ne!(lost.told.get().unwrap(), words::saved_in("Téléchargements"));
        assert_eq!(names(folder.path()), ["a.txt"]);
    });
}

/// Dans la discussion et en grand, c'est le même : ce que fait l'un se voit dans l'autre.
#[test]
fn all_screens_share_one_file() {
    on_screen(async {
        let all = Friends::new().await;
        let (lea, tom) = (&all.lea, &all.tom);
        let ((_, composer), (his, _)) = (all.talk(lea), all.talk(tom));
        let writing = lea.session.draft(&all.id);
        writing.add(|| choose(&lea.session, "lourd.bin", vec![0; 2 * 1024 * 1024]));
        composer.send().await.unwrap();
        let message = tom.find("le fichier", |_| last(&his, named("lourd.bin"))).await;
        let shelf = tom.session.shelf(&all.id, &message).unwrap();
        let edited = Message { edited: true, ..message.clone() };
        assert!(Rc::ptr_eq(&shelf, &tom.session.shelf(&all.id, &edited).unwrap()));
        assert!(!shelf.is_here() && shelf.is_light());
        assert_eq!(LARGEST_UNASKED, 10 * 1024 * 1024);
        let steps = Rc::new(RefCell::new(Vec::new()));
        shelf.done.watch(&steps, |steps, done| steps.borrow_mut().push(done));
        assert!(shelf.load().await);
        // Fini, il le reste.
        tom.until("la fin", |_| steps.borrow().last() == Some(&1.)).await;
        assert!(steps.borrow().iter().any(|&one| one > 0. && one < 1.));
        assert!(shelf.is_here());
        tom.session.unshelve(&all.id);
        assert!(!Rc::ptr_eq(&shelf, &tom.session.shelf(&all.id, &message).unwrap()));
    });
}
