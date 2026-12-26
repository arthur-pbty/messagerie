use messagerie_linux::{links, words};

use crate::{SERVERS, Talk, alone, support::code};

/// L'ami vient par le lien de l'app, et la discussion s'ouvre toute seule.
#[test]
fn the_link_brings_a_friend() {
    let (server, mut desk) = alone();
    desk.sign_up("Léa");
    desk.click(words::ADD);
    let link = desk.read(words::ADD_LINK);
    assert!(link.starts_with(&format!("{}/#ami/", server.url())), "{link}");
    desk.see(words::ADD_QR);
    desk.click(words::ADD_COPY);
    desk.see(words::COPIED);
    assert_eq!(desk.copied(), link);
    desk.picture("ajouter");

    let (paul, _dir) = SERVERS.block_on(server.person("Paul"));
    let secret = links::invitation(&link, &server.url()).unwrap();
    SERVERS.block_on(paul.engine.open_invitation(secret)).unwrap();
    SERVERS.block_on(paul.engine.accept_invitation()).unwrap();
    desk.see(words::CONVERSATION_EMPTY);
    desk.see("Paul");
    // On peut écrire tout de suite.
    desk.focused(words::WRITE);
    desk.picture("discussion-vide");
}

#[test]
fn a_pasted_link_asks_first() {
    let (server, mut desk) = alone();
    desk.sign_up("Léa");
    let (paul, _dir) = SERVERS.block_on(server.person("Paul"));
    let link = SERVERS.block_on(paul.engine.invite()).unwrap().secret;
    desk.click(words::ADD);
    desk.write(words::RECEIVED, "bonjour");
    desk.click(words::RECEIVED_OPEN);
    desk.see(words::RECEIVED_WRONG);
    desk.select_all();
    desk.type_in(&format!("{}/#ami/{link}", server.url()));
    desk.click(words::RECEIVED_OPEN);
    desk.see(&words::invited_title("Paul"));
    desk.picture("invitation");
    desk.click(words::INVITED_ACCEPT);
    desk.see(words::CONVERSATION_EMPTY);

    // Le lien n'a servi qu'une fois.
    let (tom, _dir) = SERVERS.block_on(server.person("Tom"));
    assert!(!code(SERVERS.block_on(tom.engine.open_invitation(link))).is_empty());
}

#[test]
fn the_card_names_and_removes() {
    let mut talk = Talk::new();
    let desk = &mut talk.desk;
    desk.click(words::CARD);
    desk.see(words::FRIEND_CODE);
    desk.picture("fiche");
    desk.write(words::FRIEND_NICKNAME, "Popol");
    desk.press("Return");
    desk.see(&words::friend_remove("Popol"));
    desk.click(&words::friend_remove("Popol"));
    desk.see(&words::friend_remove_title("Popol"));
    desk.focused(words::CANCEL);
    desk.click(words::FRIEND_REMOVE_ACTION);
    desk.see(words::CONVERSATIONS_EMPTY);
    let gone = |news: &messagerie_app::News| {
        news.conversations[0].friendship != messagerie_app::Friendship::Friends
    };
    SERVERS.block_on(talk.paul.until(gone));
}

/// Retirée par Paul : elle lit encore, et n'écrit plus.
#[test]
fn a_friend_who_leaves() {
    let mut talk = Talk::new();
    talk.says("Salut");
    talk.desk.see("Salut");
    SERVERS.block_on(talk.paul.engine.remove_friend(talk.id.clone())).unwrap();
    talk.desk.see(words::REMOVED);
    talk.desk.gone(words::WRITE);
    talk.desk.see("Salut");
    talk.desk.click(words::CARD);
    talk.desk.click(words::FRIEND_ERASE);
    talk.desk.click(words::FRIEND_ERASE_ACTION);
    talk.desk.see(words::CONVERSATIONS_EMPTY);
}
