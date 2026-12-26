use std::{fs, net::TcpListener, thread, time::Duration};

use messagerie_linux::words;
use tempfile::TempDir;

use crate::{desk::Desk, support::PASSWORD};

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

/// Relancée pendant qu'elle finit de se fermer, elle reste.
#[test]
fn opened_again_while_it_closes() {
    // Un serveur qui ne répond jamais.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", silent.local_addr().unwrap());
    let mut desk = Desk::with(TempDir::new().unwrap(), &url);
    desk.click(words::WELCOME_SIGN_UP);
    desk.write(words::SIGN_UP_NAME, "Léa");
    desk.write(words::PASSWORD, PASSWORD);
    desk.press("Return");
    desk.see(words::SIGN_UP_BUSY);
    desk.leave();
    thread::sleep(Duration::from_millis(500));
    desk.launch_again();
    drop(silent);
    desk.see(words::error("network", words::Asked::Other));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(desk.windows(), 1);
    desk.close();
}
