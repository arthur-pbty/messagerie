//! Se connecter en montrant un QR code à son téléphone.

use std::{thread, time::Duration};

use messagerie_linux::words;

use crate::{SERVERS, alone, support::PASSWORD};

#[test]
fn a_phone_lets_this_computer_in() {
    let (server, mut desk) = alone();
    let (phone, _dir) = SERVERS.block_on(server.person("Léa"));
    desk.click(words::WELCOME_LOGIN);
    desk.click(words::ARRIVAL_OPEN);
    desk.see(words::ARRIVAL_THIRD);
    desk.see(words::ARRIVAL_QR);
    desk.picture("qr-connexion");
    // Le téléphone vise l'écran.
    let code = desk.scan();
    assert!(messagerie_app::new_device_name(code.clone()).is_some());
    SERVERS.block_on(phone.engine.welcome(code, PASSWORD.into())).unwrap();
    desk.see(words::CONVERSATIONS_EMPTY);
    desk.click(words::ACCOUNT);
    desk.see("Léa");
}

#[test]
fn without_network_it_says_so() {
    let (mut server, mut desk) = alone();
    desk.click(words::WELCOME_LOGIN);
    SERVERS.block_on(server.go_away());
    desk.click(words::ARRIVAL_OPEN);
    desk.see(words::error("network", words::Asked::Other));
    desk.picture("qr-coupe");
    SERVERS.block_on(server.come_back());
    desk.click(words::RETRY);
    desk.see(words::ARRIVAL_THIRD);
    // Le code déjà affiché reste bon.
    SERVERS.block_on(server.go_away());
    thread::sleep(Duration::from_secs(5));
    assert!(desk.has(words::ARRIVAL_THIRD));
    desk.click(words::BACK);
    desk.see(words::LOGIN_SUBMIT);
}
