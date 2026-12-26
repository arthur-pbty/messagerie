//! Les réglages du bureau que l'app doit suivre.

use messagerie_linux::words;

use crate::Talk;

/// Une discussion, une question et le compte. Des images à regarder, et rien ne déborde.
fn visit(name: &str, settings: &[&str], (width, height): (i32, i32)) {
    let mut talk = Talk::with("Paul", settings);
    talk.desk.resize(width, height);
    talk.says("Coucou, regarde https://arthurp.fr/photos");
    talk.desk.write(words::WRITE, "Très joli");
    talk.desk.click(words::SEND);
    talk.desk.inside("Très joli");
    talk.desk.inside(words::SEND);
    talk.desk.picture(&format!("{name}-discussion"));
    talk.desk.click(words::CARD);
    talk.desk.click(&words::friend_remove("Paul"));
    talk.desk.see(&words::friend_remove_title("Paul"));
    talk.desk.picture(&format!("{name}-question"));
    talk.desk.click(words::CANCEL);
    talk.desk.gone(&words::friend_remove_title("Paul"));
    talk.desk.press("Escape");
    talk.desk.press("Escape");
    talk.desk.begins("Paul, Toi");
    talk.desk.picture(&format!("{name}-liste"));
    talk.desk.click(words::ACCOUNT);
    talk.desk.see(words::ACCOUNT_CURRENT);
    talk.desk.picture(&format!("{name}-compte"));
}

#[test]
fn dark() {
    visit("sombre", &["ADW_DEBUG_COLOR_SCHEME=prefer-dark"], (1000, 700));
}

#[test]
fn high_contrast() {
    visit("contraste", &["ADW_DEBUG_HIGH_CONTRAST=1"], (1000, 700));
}

/// Le texte agrandi au double, dans une petite fenêtre : tout reste à portée.
#[test]
fn huge_text() {
    visit("grand", &["LETTERS=2"], (400, 640));
}

/// En grandes lettres, une fenêtre moyenne est trop étroite pour la liste et la discussion.
#[test]
fn huge_text_needs_more_room() {
    let mut talk = Talk::with("Paul", &["LETTERS=2"]);
    talk.desk.see(words::BACK);
    assert!(!talk.desk.has(words::ADD));
}

#[test]
fn the_code_in_huge_text() {
    let server = crate::SERVERS.block_on(crate::Server::start());
    let dir = tempfile::TempDir::new().unwrap();
    let mut desk = crate::desk::Desk::set(dir, &server.url(), &["LETTERS=2"]);
    desk.resize(400, 640);
    desk.click(words::WELCOME_SIGN_UP);
    desk.write(words::SIGN_UP_NAME, "Léa");
    desk.write(words::PASSWORD, crate::support::PASSWORD);
    desk.press("Return");
    desk.see(words::SAVE_CODE_TITLE);
    // La page s'ouvre en haut. Le clavier la fait suivre.
    desk.press("Tab");
    std::thread::sleep(std::time::Duration::from_millis(600));
    desk.press_back_tab();
    desk.focused(words::SAVE_CODE_COPY);
    desk.resize(400, 1500);
    desk.picture("grand-noter");
    let (code, wide) = desk.widest_of_five();
    assert!(wide <= 400, "{code} va jusqu'à {wide}");
}
