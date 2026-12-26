use std::{thread, time::Duration};

use messagerie_linux::words;

use crate::{SERVERS, Talk};

#[test]
fn they_talk() {
    let mut talk = Talk::new();
    talk.desk.write(words::WRITE, "Salut Paul");
    talk.desk.new_line();
    talk.desk.type_in("Ça va ?");
    talk.desk.press("Return");
    talk.desk.see("Salut Paul\nÇa va ?");
    talk.desk.holds(words::WRITE, "");
    SERVERS.block_on(talk.paul.receives("Salut Paul\nÇa va ?"));

    // Lu par Paul : l'app le dit.
    SERVERS.block_on(talk.paul.engine.mark_read(talk.id.clone())).unwrap();
    talk.desk.see(words::READ);

    let link = "Oui, et toi ? Regarde https://arthurp.fr/photos?a=1&b=2, c'est <nous>.";
    talk.says(link);
    talk.desk.see(link);
    talk.is_read(link);
    talk.says("On se voit demain ?");
    talk.desk.see("On se voit demain ?");
    talk.desk.picture("discussion");
}

#[test]
fn he_is_writing() {
    let mut talk = Talk::new();
    SERVERS.block_on(talk.paul.engine.typing(talk.id.clone())).unwrap();
    talk.desk.see(words::TYPING);
    talk.says("Voilà");
    talk.desk.gone(words::TYPING);
}

/// L'app fermée sans avoir envoyé.
#[test]
fn closing_keeps_what_was_started() {
    let mut talk = Talk::new();
    talk.desk.write(words::WRITE, "Je voulais te dire");
    talk.desk.holds(words::WRITE, "Je voulais te dire");
    talk.desk.close();
    talk.desk.open();
    talk.desk.open_line("Paul");
    talk.desk.holds(words::WRITE, "Je voulais te dire");
    // On reprend là où on en était, pas au début.
    talk.desk.write(words::WRITE, " bonjour");
    talk.desk.holds(words::WRITE, "Je voulais te dire bonjour");
}

/// Derrière une autre fenêtre, elle reçoit toujours. Reçu n'est pas lu.
#[test]
fn a_hidden_app_still_listens() {
    let mut talk = Talk::new();
    talk.desk.look_away();
    talk.says("Tu es là ?");
    talk.desk.begins("Paul, 1 message non lu, Tu es là ?, ");
    thread::sleep(Duration::from_secs(1));
    let seen = SERVERS.block_on(talk.paul.until(|_| true)).conversations[0].friend_read;
    assert!(seen < Some(1), "{seen:?}");
    talk.desk.look_back();
    talk.desk.see("Tu es là ?");
    talk.is_read("Tu es là ?");
}

/// Une discussion fermée garde ce qu'on y écrivait, et compte les messages.
#[test]
fn what_is_written_stays() {
    let mut talk = Talk::new();
    talk.desk.write(words::WRITE, "Pas encore fini");
    talk.desk.press("Escape");
    talk.desk.see(words::CONVERSATIONS_CHOOSE);
    talk.says("Coucou");
    let line = talk.desk.begins("Paul, 1 message non lu, Coucou, ");
    talk.desk.picture("liste-non-lue");
    // Entrée rouvre la discussion d'où l'on vient.
    talk.desk.focused(&line);
    talk.desk.press("Return");
    talk.desk.holds(words::WRITE, "Pas encore fini");
    talk.desk.begins("Paul, Coucou, ");
}

/// Sans réseau, le message attend, et part quand il revient.
#[test]
fn a_message_waits_for_the_network() {
    let mut talk = Talk::new();
    SERVERS.block_on(talk.server.go_away());
    talk.desk.write(words::WRITE, "Tu me reçois ?");
    talk.desk.press("Return");
    talk.desk.see(words::OFFLINE);
    talk.desk.see("Tu me reçois ?");
    talk.desk.see(words::WAITING);
    thread::sleep(Duration::from_secs(1));
    talk.desk.picture("attente");
    SERVERS.block_on(talk.server.come_back());
    talk.desk.gone(words::WAITING);
    talk.desk.gone(words::OFFLINE);
    SERVERS.block_on(talk.paul.receives("Tu me reçois ?"));
}

/// En remontant, les anciens messages arrivent. Un nouveau ne fait pas perdre sa place.
#[test]
fn a_long_discussion() {
    let mut talk = Talk::new();
    talk.desk.press("Escape");
    // Une page en fait 50.
    for one in 1..=90 {
        talk.says(&format!("Message {one}"));
    }
    talk.desk.open_line("Paul, 90 messages non lus, ");
    talk.desk.inside("Message 90");
    assert!(!talk.desk.has("Message 1"));
    // Le clavier arrive sur le plus récent, puis remonte.
    talk.desk.focused(words::WRITE);
    talk.desk.press_back_tab();
    talk.desk.reach("Paul\u{A0}: Message 90");
    for _ in 0..40 {
        if talk.desk.held() == "Paul\u{A0}: Message 1" {
            break;
        }
        talk.desk.press("Home");
        thread::sleep(Duration::from_millis(100));
    }
    talk.desk.inside("Message 1");
    talk.says("Le dernier");
    talk.desk.see(words::ARRIVED);
    talk.desk.inside("Message 1");
    talk.desk.picture("nouveau-message");
    talk.desk.click(words::ARRIVED);
    talk.desk.inside("Le dernier");
    talk.desk.gone(words::DOWN);
}

/// Agrandir, réduire ou étirer la fenêtre n'efface rien, et reste en bas.
#[test]
fn resizing_loses_nothing() {
    let mut talk = Talk::with(&"W".repeat(40), &[]);
    for text in [&"a".repeat(300), "Le deuxième", "Le dernier"] {
        talk.says(text);
    }
    talk.desk.inside("Le deuxième");
    for (width, height) in [(1200, 740), (820, 740), (1200, 600), (400, 640), (1000, 740)] {
        talk.desk.resize(width, height);
        talk.desk.picture(&format!("taille-{width}-{height}"));
        talk.desk.inside("Le deuxième");
        talk.desk.inside(words::SEND);
        talk.desk.inside(words::CARD);
    }
}

/// Un mot choisi, même si le clavier est dans le champ. Sinon, tout le message.
/// Choisir passe par le lecteur d'écran : ce bureau n'a pas de souris.
#[test]
fn a_message_can_be_copied() {
    let mut talk = Talk::new();
    talk.says("Rendez-vous demain");
    talk.says("Bonjour à toi");
    talk.desk.see("Bonjour à toi");
    talk.desk.focused(words::WRITE);
    talk.desk.choose("Bonjour à toi", 7);
    talk.desk.picture("choisi");
    talk.desk.copy();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(talk.desk.copied(), "Bonjour");
    talk.desk.reach("Paul\u{A0}: Bonjour à toi");
    talk.desk.press("Up");
    talk.desk.copy();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(talk.desk.copied(), "Rendez-vous demain");
}

/// La connexion d'avant la veille est morte, et l'app attendrait encore avant de réessayer.
#[test]
fn waking_up_reconnects_at_once() {
    let mut talk = Talk::new();
    SERVERS.block_on(talk.server.go_away());
    talk.desk.write(words::WRITE, "Bien dormi ?");
    talk.desk.press("Return");
    talk.desk.see(words::OFFLINE);
    // Le prochain essai est maintenant dans plusieurs secondes.
    thread::sleep(Duration::from_secs(9));
    SERVERS.block_on(talk.server.come_back());
    thread::sleep(Duration::from_millis(500));
    assert!(talk.desk.has(words::OFFLINE));
    talk.desk.wake();
    thread::sleep(Duration::from_secs(2));
    assert!(!talk.desk.has(words::OFFLINE));
}
