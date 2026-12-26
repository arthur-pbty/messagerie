//! « Me prévenir », avec un bureau qui montre des notifications et des icônes.

use std::{fs, path::PathBuf};

use messagerie_linux::words;

use crate::Talk;

const BESIDE: &[&str] = &["NOTIFIES=1"];

/// Ce qui ouvre l'app avec la session.
fn at_login(talk: &mut Talk) -> Option<String> {
    let home = PathBuf::from(talk.desk.home());
    fs::read_to_string(home.join(".config/autostart/fr.arthurp.messagerie.essai.desktop")).ok()
}

#[test]
fn a_friend_is_announced_window_closed() {
    let mut talk = Talk::with("Paul", BESIDE);
    talk.desk.press("Escape");
    talk.desk.see(words::NOTIFY_OFFER);
    talk.desk.picture("prevenir-propose");
    talk.desk.click(words::NOTIFY_TURN_ON);
    talk.desk.see(words::NOTIFY_STARTED);
    talk.desk.gone(words::NOTIFY_OFFER);
    let line = at_login(&mut talk).unwrap();
    assert!(line.contains("messagerie\" --discret\n"), "{line}");
    talk.desk.shut();

    talk.says("le code du coffre");
    // Le bureau garde les notifications en clair : jamais ce qui est écrit.
    talk.desk.notified(&[["Paul", words::NEW_MESSAGE]]);
    talk.says("et la clé");
    talk.desk.notified(&[["Paul", &words::unread(2)]]);
    assert_eq!(talk.desk.beside("sounds", ""), 2);
    talk.desk.beside("touch", "Paul");
    talk.desk.count("et la clé", 1);
    talk.is_read("et la clé");
    talk.desk.notified(&[]);

    // Devant la fenêtre, rien.
    talk.says("encore");
    talk.is_read("encore");
    talk.desk.notified(&[]);

    // L'icône rouvre l'app, ou la quitte.
    talk.desk.shut();
    assert_eq!(talk.desk.beside("icon", ""), words::APP_NAME);
    talk.desk.beside("open", "");
    talk.desk.see("encore");
    talk.desk.shut();
    let menu = talk.desk.beside("menu", "");
    assert_eq!(menu, serde_json::json!([words::OPEN, words::QUIT]));
    // Partie, elle ne laisse rien que personne ne pourrait plus ouvrir.
    talk.says("bonne nuit");
    talk.desk.notified(&[["Paul", words::NEW_MESSAGE]]);
    talk.desk.beside("choose", words::QUIT);
    talk.desk.over_with();
    talk.desk.notified(&[]);

    // La session s'ouvre : l'app aussi, sans se montrer.
    talk.says("au réveil");
    talk.desk.open_hidden();
    talk.desk.notified(&[["Paul", &words::unread(2)]]);
    talk.desk.launch_again_hidden();
    talk.desk.pause(500);
    assert_eq!(talk.desk.windows(), 0);
    talk.desk.launch_again();
    talk.desk.see(words::CONVERSATIONS);
    talk.desk.notified(&[]);

    // Plus rien à prévenir : fermer la fenêtre ferme l'app.
    talk.desk.click(words::ACCOUNT);
    talk.desk.see(words::NOTIFY_ON);
    talk.desk.picture("prevenir-compte");
    talk.desk.click(words::NOTIFY_TURN_OFF);
    talk.desk.see(words::NOTIFY_HINT);
    assert_eq!(at_login(&mut talk), None);
    talk.desk.close();
}

/// Sans barre où la mettre, l'app se quitte depuis « Mon compte ».
#[test]
fn it_can_be_quit_without_an_icon() {
    let mut talk = Talk::with("Paul", &["NOTIFIES=StatusNotifierWatcher"]);
    talk.desk.press("Escape");
    talk.desk.click(words::NOTIFY_LATER);
    talk.desk.gone(words::NOTIFY_OFFER);
    talk.desk.click(words::ACCOUNT);
    talk.desk.see(words::NOTIFY_HINT);
    talk.desk.click(words::NOTIFY_TURN_ON);
    talk.desk.see(words::NOTIFY_ON);
    talk.desk.shut();
    talk.desk.launch_again();
    talk.desk.click(words::QUIT_APP);
    talk.desk.over_with();
}

/// Partie de l'écran toute seule, une notification revient avec le message suivant.
#[test]
fn a_notice_can_come_back() {
    let mut talk = Talk::with("Paul", BESIDE);
    talk.desk.press("Escape");
    talk.desk.click(words::NOTIFY_TURN_ON);
    talk.desk.see(words::NOTIFY_STARTED);
    talk.desk.shut();
    talk.says("un");
    talk.desk.notified(&[["Paul", words::NEW_MESSAGE]]);
    talk.desk.beside("expire", "Paul");
    talk.desk.notified(&[]);
    talk.says("deux");
    talk.desk.notified(&[["Paul", &words::unread(2)]]);
    // Celle d'avant n'est plus dans la liste.
    assert_eq!(talk.desk.beside("listed", ""), 0);
    talk.desk.beside("late", "Paul");
    talk.is_read("deux");
    talk.desk.terminate();
}

/// Le bureau qui redémarre ne ferme pas l'app cachée, et la retrouve.
#[test]
fn the_desktop_can_restart() {
    let mut talk = Talk::with("Paul", BESIDE);
    talk.desk.press("Escape");
    talk.desk.click(words::NOTIFY_TURN_ON);
    talk.desk.see(words::NOTIFY_STARTED);
    talk.desk.shut();
    talk.desk.stop_beside();
    // Rien ne peut l'annoncer : elle attend le bureau.
    talk.says("toujours là ?");
    talk.desk.pause(1_000);
    talk.desk.start_beside();
    talk.desk.notified(&[["Paul", words::NEW_MESSAGE]]);
    assert_eq!(talk.desk.beside("icon", ""), words::APP_NAME);
    // La session se ferme.
    talk.desk.terminate();
}
