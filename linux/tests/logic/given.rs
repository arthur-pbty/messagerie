//! Les fichiers que la personne donne.

use std::{
    cell::Cell,
    fs,
    path::Path,
    process::Command,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

use gtk::{gio, glib};
use image::ImageFormat as Format;
use messagerie_app::FileKind;
use messagerie_linux::{
    given::{self, Given},
    writing::Ready,
};

use crate::{
    computer::{Computer, World, on_screen, pause},
    pictures,
};

async fn given(path: &Path) -> Given {
    given::sort(vec![gio::File::for_path(path)]).await.files.remove(0)
}

async fn prepared(pc: &Computer, one: Given, as_is: bool) -> Ready {
    let engine = pc.session.attempt(async |engine| Ok(engine)).await.unwrap();
    one.prepare(engine, as_is).await.unwrap()
}

/// Son lieu part avec une photo qu'on ne reconnaît pas.
#[test]
fn a_photo_is_known_without_its_ending() {
    on_screen(async {
        let pc = World::new().computer();
        pc.ready().await;
        let folder = tempfile::tempdir().unwrap();
        let photo =
            pictures::bytes(&pictures::halves(64, 64, pictures::RED, pictures::BLUE), Format::Jpeg);
        for name in ["IMG_1234", "photo.jfif"] {
            let path = folder.path().join(name);
            fs::write(&path, &photo).unwrap();
            let ready = prepared(&pc, given(&path).await, false).await;
            assert!(matches!(ready.file.kind, FileKind::Image { .. }), "{name}");
            // Demandée telle quelle, elle le reste.
            let ready = prepared(&pc, given(&path).await, true).await;
            assert!(matches!(ready.file.kind, FileKind::Other), "{name}");
        }
        // Un format d'appareil photo : personne ne sait l'alléger, et cela se dit.
        let raw = folder.path().join("IMG_1.dng");
        fs::write(
            &raw,
            pictures::bytes(&pictures::halves(64, 64, pictures::RED, pictures::BLUE), Format::Tiff),
        )
        .unwrap();
        let ready = prepared(&pc, given(&raw).await, false).await;
        assert!(ready.unreadable && matches!(ready.file.kind, FileKind::Other));
        // Un dessin n'est pas une photo, ni un texte.
        for (name, inside) in
            [("a.svg", "<svg xmlns='http://www.w3.org/2000/svg'/>"), ("b", "bonjour")]
        {
            let path = folder.path().join(name);
            fs::write(&path, inside).unwrap();
            assert!(!prepared(&pc, given(&path).await, false).await.unreadable, "{name}");
        }
    });
}

/// Un disque du réseau peut mettre longtemps à répondre.
#[test]
fn a_slow_disk_does_not_freeze_the_window() {
    on_screen(async {
        let pc = World::new().computer();
        pc.ready().await;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.txt");
        fs::write(&path, "vite").unwrap();
        let one = given(&path).await;
        // Un tuyau : l'ouvrir attend que quelqu'un y écrive.
        fs::remove_file(&path).unwrap();
        assert!(Command::new("mkfifo").arg(&path).status().unwrap().success());
        let late = path.clone();
        let writer = thread::spawn(move || {
            thread::sleep(Duration::from_secs(1));
            fs::write(late, "lentement").unwrap();
        });
        let longest = Rc::new(Cell::new(Duration::ZERO));
        let seen = longest.clone();
        let beats = glib::spawn_future_local(async move {
            loop {
                let before = Instant::now();
                pause(Duration::from_millis(10)).await;
                seen.set(seen.get().max(before.elapsed()));
            }
        });
        pause(Duration::from_millis(50)).await;
        prepared(&pc, one, false).await;
        pause(Duration::from_millis(50)).await;
        beats.abort();
        writer.join().unwrap();
        assert!(longest.get() < Duration::from_millis(500), "figée {:?}", longest.get());
    });
}
