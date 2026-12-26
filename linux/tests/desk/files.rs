//! Les photos et les fichiers.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use image::ImageFormat as Format;
use messagerie_app::{Content, File, FileKind, ImageFormat, Message, Post, Prepared};
use messagerie_linux::words;
use tempfile::TempDir;

use crate::{
    SERVERS, Talk,
    pictures::{BLUE, RED, bytes, halves, moving, near, turned},
};

const WHITE: [u8; 4] = [255; 4];
const ANIMATED: &[u8] = include_bytes!("../../../android/app/src/androidTest/assets/anime.gif");

/// Des fichiers sur l'ordinateur de Léa.
struct Made(TempDir);

impl Made {
    fn new() -> Self {
        Self(TempDir::new().unwrap())
    }

    fn file(&self, name: &str, what: &[u8]) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, what).unwrap();
        path
    }
}

fn photo() -> Vec<u8> {
    bytes(&halves(400, 300, RED, BLUE), Format::Jpeg)
}

fn picture(format: ImageFormat, width: u32, height: u32) -> FileKind {
    FileKind::Image { format, width, height, preview: String::new() }
}

fn noise(size: usize) -> Vec<u8> {
    let mut seed = 1_u32;
    let next = |_| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as u8
    };
    (0..size).map(next).collect()
}

impl Talk {
    /// Paul envoie ce fichier, avec ce qu'il veut en dire.
    fn sends(&self, name: &str, kind: FileKind, what: &[u8], text: &str) {
        let file = Prepared { kind, ..self.paul.prepare(name, what) };
        let post = Post { text: text.to_owned(), file: Some(file), reply_to: None, at: None };
        SERVERS.block_on(self.paul.engine.post(self.id.clone(), vec![post])).unwrap();
    }

    /// Le fichier de ce nom chez Paul, et son contenu.
    fn paul_opens(&self, name: &str) -> (Message, File, Vec<u8>) {
        let named =
            |one: &Message| matches!(&one.content, Content::File { file } if file.name == name);
        let message = self.paul_sees(name, named);
        let Content::File { file } = message.content.clone() else { panic!() };
        let asked = self.paul.engine.download(self.id.clone(), message.clone());
        SERVERS.block_on(asked).unwrap();
        let read = self.paul.read(&file).unwrap();
        (message, file, read)
    }
}

#[test]
fn a_photo_leaves_upright_and_without_its_place() {
    let (mut talk, made) = (Talk::new(), Made::new());
    let chosen = made.file("tournée.jpg", &turned());
    talk.desk.attach(words::ATTACH_PICTURES, &chosen);
    talk.desk.see(&words::remove_file("tournée.jpg"));
    // Prête : elle se voit déjà.
    talk.desk.colored("tournée.jpg", 0.5, 0.2, RED);
    talk.desk.focused(words::WRITE);
    talk.desk.type_in("Regarde");
    talk.desk.holds(words::WRITE, "Regarde");
    talk.desk.picture("photo-choisie");
    talk.desk.press("Return");

    let (message, file, sent) = talk.paul_opens("photo.jpg");
    assert_eq!(message.text, "Regarde");
    let FileKind::Image { format, width, height, .. } = file.kind else { panic!() };
    assert_eq!((format, width, height), (ImageFormat::Jpeg, 1_707, 2_560));
    let seen = image::load_from_memory(&sent).unwrap().to_rgba8();
    assert!(near(*seen.get_pixel(800, 200), RED) && near(*seen.get_pixel(800, 2_300), BLUE));
    assert!(!sent.windows(14).any(|part| part == b"TelephoneDeLea"));

    talk.desk.gone(&words::remove_file("tournée.jpg"));
    talk.desk.colored(words::FILE_OPEN, 0.5, 0.2, RED);
    talk.desk.colored(words::FILE_OPEN, 0.5, 0.8, BLUE);
    talk.desk.picture("photo-envoyee");
    talk.desk.click(words::FILE_OPEN);
    talk.desk.see(words::CLOSE);
    talk.desk.see(words::SAVE);
    talk.desk.focused(words::CLOSE);
    talk.desk.picture("photo-ouverte");
    talk.desk.press("Escape");
    talk.desk.gone(words::SAVE);
    talk.desk.see(words::CARD);
}

#[test]
fn each_file_stays_what_it_is() {
    let (mut talk, made) = (Talk::new(), Made::new());
    let clear = bytes(&halves(300, 200, [0; 4], BLUE), Format::Png);
    let turned = turned();
    talk.desk.paste_files(&[
        &made.file("dessin.png", &clear),
        &made.file("drôle.gif", ANIMATED),
        &made.file("vieille.heic", &[1; 500]),
    ]);
    talk.desk.see(&words::unreadable_photo("vieille.heic"));
    talk.desk.picture("fichiers-choisis");
    talk.desk.click(&words::remove_file("vieille.heic"));
    talk.desk.gone(&words::unreadable_photo("vieille.heic"));
    // « Fichier » : tel quel, même une photo.
    talk.desk.attach(words::ATTACH_FILES, &made.file("originale.jpg", &turned));
    talk.desk.see(&words::remove_file("originale.jpg"));
    talk.desk.attach(words::ATTACH_FILES, &made.file("vide.bin", &[]));
    talk.desk.see(&words::remove_file("vide.bin"));
    talk.desk.write(words::WRITE, "Voilà");
    talk.desk.click(words::SEND);

    talk.paul_sees("le texte", |one| one.text == "Voilà");
    let page = SERVERS.block_on(talk.paul.engine.messages(talk.id.clone(), None)).unwrap();
    let told = page.messages.iter().map(|one| match &one.content {
        Content::File { file } => file.name.clone(),
        _ => one.text.clone(),
    });
    let told: Vec<_> = told.collect();
    assert_eq!(told, ["photo.jpg", "drôle.gif", "originale.jpg", "vide.bin", "Voilà"]);
    let (_, _, drawing) = talk.paul_opens("photo.jpg");
    let seen = image::load_from_memory(&drawing).unwrap().to_rgba8();
    assert_eq!(seen.dimensions(), (300, 200));
    assert!(near(*seen.get_pixel(50, 100), WHITE) && near(*seen.get_pixel(250, 100), BLUE));
    let (_, gif, same) = talk.paul_opens("drôle.gif");
    assert!(matches!(gif.kind, FileKind::Image { format: ImageFormat::Gif, .. }));
    assert!(same == ANIMATED);
    let (_, original, same) = talk.paul_opens("originale.jpg");
    assert!(original.kind == FileKind::Other && same == turned);
    assert_eq!(talk.paul_opens("vide.bin").1.size, 0);
    talk.desk.gone(words::CANCEL);
    talk.desk.picture("fichiers-envoyes");
}

#[test]
fn received_files_are_shown_or_saved() {
    let mut talk = Talk::new();
    talk.sends("photo.jpg", picture(ImageFormat::Jpeg, 400, 300), &photo(), "La mer");
    talk.desk.colored(words::FILE_OPEN, 0.2, 0.5, RED);
    talk.desk.colored(words::FILE_OPEN, 0.8, 0.5, BLUE);
    talk.desk.picture("photo-recue");
    // Par son menu, ou ouverte.
    talk.desk.act("La mer", words::SAVE);
    assert!(talk.desk.downloaded("photo.jpg").0 == photo());
    talk.desk.click(words::FILE_OPEN);
    talk.desk.click(words::SAVE);
    assert!(talk.desk.downloaded("photo (1).jpg").0 == photo());
    talk.desk.picture("photo-enregistree");
    talk.desk.click(words::CLOSE);

    // Un nom qui ment sur sa fin.
    talk.sends("facture\u{202E}fdp.exe", FileKind::Other, b"important", "");
    let card = words::save_named("facturefdp.exe", &words::size(9));
    talk.desk.see(&card);
    talk.desk.picture("fichier-recu");
    talk.desk.click(&card);
    let (saved, mode) = talk.desk.downloaded("facturefdp.exe");
    assert!(saved == b"important" && mode & 0o111 == 0, "{mode:o}");
}

#[test]
fn a_trapped_picture_is_never_drawn() {
    let mut talk = Talk::new();
    // Un autre genre d'image que ce qu'il en dit.
    let other = bytes(&halves(100, 100, RED, BLUE), Format::Bmp);
    talk.sends("piège.jpg", picture(ImageFormat::Jpeg, 100, 100), &other, "");
    talk.desk.see(words::BROKEN_IMAGE);
    talk.desk.see(&words::save_named("piège.jpg", &words::size(other.len() as i64)));
    let screen = moving(&[30_000, 1, 1]);
    talk.sends("écran.gif", picture(ImageFormat::Gif, 100, 100), &screen, "");
    talk.desk.count(words::BROKEN_IMAGE, 2);
    talk.desk.picture("images-refusees");

    // Lourde : la personne décide.
    let mut heavy = photo();
    heavy.resize(11 * 1024 * 1024, 0);
    talk.sends("lourde.jpg", picture(ImageFormat::Jpeg, 400, 300), &heavy, "");
    talk.desk.see(&words::size(heavy.len() as i64));
    talk.desk.pause(500);
    talk.desk.picture("photo-lourde");
    // On suivait la discussion : elle est montée pour montrer toute la photo.
    let photo = talk.desk.place(words::FILE_OPEN);
    let write = talk.desk.place(words::WRITE);
    assert!(photo[3] <= write[1], "{photo:?} sous {write:?}");
    talk.desk.click(words::FILE_OPEN);
    talk.desk.see(words::CLOSE);
    let (last, ..) = talk.paul_opens("lourde.jpg");
    talk.desk.pause(500);
    talk.desk.picture("lourde-ouverte");
    // Paul la supprime pendant qu'on la regarde.
    SERVERS.block_on(talk.paul.engine.delete_for_all(talk.id.clone(), last.id)).unwrap();
    talk.desk.gone(words::CLOSE);
    talk.desk.see("Message supprimé");
}

#[test]
fn too_many_too_heavy_or_gone() {
    let (mut talk, made) = (Talk::new(), Made::new());
    let all: Vec<_> = (0..11).map(|one| made.file(&format!("{one}.txt"), &[1])).collect();
    let all: Vec<_> = all.iter().map(PathBuf::as_path).collect();
    talk.desk.paste_files(&all);
    talk.desk.see(words::TOO_MANY_FILES);
    talk.desk.see(&words::remove_file("9.txt"));
    assert!(!talk.desk.has(&words::remove_file("10.txt")));
    talk.desk.picture("trop-de-fichiers");
    for one in 0..10 {
        talk.desk.click(&words::remove_file(&format!("{one}.txt")));
        talk.desk.gone(&words::remove_file(&format!("{one}.txt")));
    }
    talk.desk.focused(words::WRITE);

    let heavy = made.file("lourd.bin", &[]);
    fs::File::options().write(true).open(&heavy).unwrap().set_len(101 * 1024 * 1024).unwrap();
    talk.desk.paste_files(&[&heavy]);
    talk.desk.wait(words::error("file_too_large", words::Asked::Other));
    talk.desk.gone(&words::remove_file("lourd.bin"));

    // Prêt, son bouton est toujours le même : le clavier y reste.
    let long = made.file("long.bin", &noise(60 * 1024 * 1024));
    talk.desk.paste_files(&[&long]);
    talk.desk.reach(&words::remove_file("long.bin"));
    talk.desk.wait(&words::size(60 * 1024 * 1024));
    talk.desk.focused(&words::remove_file("long.bin"));
    talk.desk.press("Return");
    talk.desk.gone(&words::remove_file("long.bin"));

    // Interdit, disparu, ou un tuyau qui ne finirait jamais.
    let secret = made.file("secret.txt", &[1]);
    let none = std::os::unix::fs::PermissionsExt::from_mode(0o000);
    fs::set_permissions(&secret, none).unwrap();
    for one in [&secret, Path::new("/nulle/part.txt"), Path::new("/dev/zero")] {
        talk.desk.paste_files(&[one]);
        talk.desk.see(words::FILE_UNREADABLE);
        // Le suivant l'efface d'abord.
        talk.desk.paste_files(&[&made.file("bon.txt", &[1])]);
        talk.desk.gone(words::FILE_UNREADABLE);
        talk.desk.click(&words::remove_file("bon.txt"));
        talk.desk.gone(&words::remove_file("bon.txt"));
    }
}

#[test]
fn pasting_and_dropping() {
    let (mut talk, made) = (Talk::new(), Made::new());
    let image = bytes(&halves(320, 200, RED, BLUE), Format::Png);
    talk.desk.paste("image/png", &image);
    talk.desk.see(&words::remove_file("image.png"));
    // Une adresse copiée n'est pas un fichier.
    talk.desk.paste("text/plain;charset=utf-8", "Du texte".as_bytes());
    talk.desk.holds(words::WRITE, "Du texte");
    talk.desk.select_all();
    talk.desk.press("BackSpace");
    talk.desk.paste_files(&[&made.file("copié.txt", &[7])]);
    talk.desk.see(&words::remove_file("copié.txt"));
    let folder = made.0.path().join("dossier");
    fs::create_dir(&folder).unwrap();
    talk.desk.paste_files(&[&folder]);
    talk.desk.see(words::FOLDER_REFUSED);

    talk.desk.resize(360, 640);
    talk.desk.pause(300);
    talk.desk.picture("choisis-etroit");
    talk.desk.resize(1000, 700);
    talk.desk.drag(&made.file("déposé.txt", &[8]), |desk| {
        desk.see(words::DROP);
        // Deux fenêtres côte à côte : la nôtre a tout de suite la moitié de l'écran.
        // Son bord droit se voit donc, et le voile s'arrête juste avant.
        desk.pixel(496, 300, [255, 255, 255]);
        desk.picture("deposer");
    });
    talk.desk.see(&words::remove_file("déposé.txt"));
    talk.desk.gone(words::DROP);
    talk.desk.click(words::SEND);
    let (_, _, pasted) = talk.paul_opens("photo.jpg");
    let seen = image::load_from_memory(&pasted).unwrap().to_rgba8();
    assert_eq!(seen.dimensions(), (320, 200));
    assert!(near(*seen.get_pixel(60, 100), RED) && near(*seen.get_pixel(260, 100), BLUE));
    assert_eq!(talk.paul_opens("copié.txt").2, [7]);
    assert_eq!(talk.paul_opens("déposé.txt").2, [8]);
}

#[test]
fn what_is_cancelled_comes_back() {
    let (mut talk, made) = (Talk::new(), Made::new());
    let heavy = noise(25 * 1024 * 1024);
    talk.desk.paste_files(&[&made.file("lourd.bin", &heavy)]);
    talk.desk.wait(&words::size(heavy.len() as i64));
    talk.desk.write(words::WRITE, "Avec ça");
    talk.desk.press("Return");
    talk.desk.click(words::CANCEL);
    talk.desk.holds(words::WRITE, "Avec ça");
    talk.desk.focused(words::WRITE);
    talk.desk.gone("lourd.bin");
    talk.desk.press("Return");
    talk.desk.picture("envoi-annule");
    talk.paul_sees("le texte seul", |one| one.text == "Avec ça" && one.content == Content::Text);

    // Un fichier reçu s'arrête, et reprend.
    talk.sends("archive.bin", FileKind::Other, &heavy, "");
    let card = words::save_named("archive.bin", &words::size(heavy.len() as i64));
    talk.desk.wait(&card);
    talk.desk.click(&card);
    talk.desk.click(words::CANCEL);
    talk.desk.see(&card);
    talk.desk.click(&card);
    assert!(talk.desk.downloaded("archive.bin").0 == heavy);
}

/// Sans souris : du message à sa photo, et retour au même message.
#[test]
fn a_photo_is_opened_with_the_keyboard_alone() {
    let mut talk = Talk::new();
    talk.sends("photo.jpg", picture(ImageFormat::Jpeg, 400, 300), &photo(), "La mer");
    // Un texte part plus vite qu'une photo : elle d'abord.
    talk.desk.inside("La mer");
    for one in 1..=12 {
        talk.says(&format!("Message {one}"));
    }
    talk.desk.inside("Message 12");
    talk.desk.press_back_tab();
    while !talk.desk.held().starts_with("Paul") {
        talk.desk.press_back_tab();
    }
    let end = Instant::now() + Duration::from_secs(20);
    while !talk.desk.held().starts_with("Paul\u{A0}: Photo") {
        assert!(Instant::now() < end, "le clavier est sur « {} »", talk.desk.held());
        talk.desk.press("Up");
    }
    let row = talk.desk.held();
    talk.desk.press("Return");
    talk.desk.see(words::SAVE);
    talk.desk.focused(words::CLOSE);
    talk.desk.press("Escape");
    talk.desk.focused(&row);
    talk.desk.inside("La mer");
    talk.desk.picture("retour-photo");
}

/// Cet ordinateur ne lit pas encore les sons ni les vidéos : l'app le dit, et propose de les garder.
#[test]
fn sounds_and_films_can_be_saved() {
    let mut talk = Talk::new();
    let bars = vec![40; 48];
    talk.sends("vocal.m4a", FileKind::Voice { seconds: 42, bars }, &[1; 900], "");
    let card = words::save_named(words::VOICE_RECORD, "42\u{a0}s");
    talk.desk.see(&card);
    talk.desk.see(words::BROKEN_VOICE);
    talk.desk.picture("vocal-a-garder");
    talk.desk.click(&card);
    assert_eq!(talk.desk.downloaded("vocal.m4a").0, [1; 900]);

    let film = FileKind::Video { width: 640, height: 360, preview: String::new() };
    talk.sends("film.mp4", film, &[2; 900], "");
    talk.desk.click(words::FILE_PLAY);
    talk.desk.see(words::BROKEN_VIDEO);
    talk.desk.picture("film-a-garder");
    talk.desk.click(words::SAVE);
    assert_eq!(talk.desk.downloaded("film.mp4").0, [2; 900]);
}
