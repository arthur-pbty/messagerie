use std::fs;

use messagerie_linux::words;
use tempfile::TempDir;

use crate::desk::Desk;

#[test]
fn opens_on_the_welcome() {
    let mut desk = Desk::new();
    desk.see(words::WELCOME_TITLE);
    desk.focused(words::WELCOME_SIGN_UP);
    assert!(desk.has(words::WELCOME_LOGIN));
    desk.picture("bienvenue");
}

#[test]
fn only_one_at_a_time() {
    let mut desk = Desk::new();
    desk.see(words::WELCOME_TITLE);
    desk.launch_again();
    assert_eq!(desk.windows(), 1);
}

/// Un trousseau remis à zéro, par exemple : la clé n'est plus là.
#[test]
fn what_cannot_be_read_can_be_erased() {
    let dir = TempDir::new().unwrap();
    let data = Desk::data(dir.path());
    fs::create_dir(&data).unwrap();
    fs::write(data.join("messagerie.db"), "chiffré").unwrap();

    let mut desk = Desk::with(dir, "http://127.0.0.1:9");
    desk.see(words::UNAVAILABLE_TITLE);
    // C'est peut-être passager : d'abord réessayer.
    assert!(!desk.has(words::START_OVER));
    desk.click(words::RETRY);
    desk.click(words::START_OVER);
    desk.see(words::START_OVER_TITLE);
    desk.focused(words::CANCEL);
    desk.picture("repartir");
    desk.click(words::START_OVER_ACTION);
    desk.see(words::WELCOME_TITLE);
}
