//! Ce qu'on fait d'un message.

use messagerie_app::{Content, Draft, Message, Reaction};
use messagerie_linux::{dates, words};

use crate::{SERVERS, Talk};

fn reaction(from_me: bool, emoji: &str) -> Reaction {
    Reaction { from_me, emoji: emoji.to_owned() }
}

/// La citation mène au message cité, même s'il faut lire des pages d'avant.
#[test]
fn answering_and_following() {
    let mut talk = Talk::new();
    talk.desk.press("Escape");
    // Encore ouverte, elle lirait les premiers.
    talk.desk.gone(words::WRITE);
    let all: Vec<_> = (1..=80).map(|one| talk.says(&format!("Message {one}"))).collect();
    let answer = Draft {
        text: "Je parlais de ça".into(),
        file: None,
        reply_to: Some(all[0].id.clone()),
        at: None,
    };
    let asked = SERVERS.block_on(talk.paul.engine.send(talk.id.clone(), answer)).unwrap();
    talk.desk.open_line("Paul, 81 messages non lus, ");
    talk.desk.inside("Je parlais de ça");
    talk.desk.see(&words::in_reply_to("Paul", "Message 1"));
    talk.desk.picture("citation");
    talk.desk.click(&words::in_reply_to("Paul", "Message 1"));
    talk.desk.focused("Paul\u{A0}: Message 1");
    // Son voisin : la citation dit aussi « Message 1 ».
    talk.desk.inside("Message 2");
    talk.desk.picture("citation-suivie");
    talk.desk.click(words::DOWN);
    talk.desk.inside("Je parlais de ça");

    talk.desk.act("Je parlais de ça", words::REPLY);
    talk.desk.see(&words::replying(Some("Paul")));
    talk.desk.focused(words::WRITE);
    talk.desk.type_in("Ah oui");
    talk.desk.holds(words::WRITE, "Ah oui");
    talk.desk.picture("repondre");
    talk.desk.press("Return");
    talk.desk.gone(&words::replying(Some("Paul")));
    talk.paul_sees("la réponse", |one| {
        one.text == "Ah oui" && one.reply_to.as_ref() == Some(&asked.id)
    });
    // Commencée, puis abandonnée. Échap ne ferme pas la discussion.
    talk.desk.act("Je parlais de ça", words::REPLY);
    talk.desk.see(words::STOP_REPLYING);
    talk.desk.press("Escape");
    talk.desk.gone(words::STOP_REPLYING);
    assert!(talk.desk.has(words::CARD));
}

#[test]
fn reacting() {
    let mut talk = Talk::new();
    let asked = talk.says("On mange ?").id;
    talk.desk.see("On mange ?");
    let until = |talk: &Talk, all: &[Reaction]| {
        talk.paul_sees(&format!("{all:?}"), |one| {
            one.text == "On mange ?"
                && one.reactions.len() == all.len()
                && all.iter().all(|wanted| one.reactions.contains(wanted))
        });
    };
    let told = |emoji, friend, me| words::reacted(emoji, friend, me);

    talk.desk.menu("On mange ?");
    talk.desk.see(words::REPLY);
    talk.desk.picture("menu");
    talk.desk.click("👍");
    talk.desk.see(&told("👍", None, true));
    until(&talk, &[reaction(false, "👍")]);
    let react = talk.paul.engine.react(talk.id.clone(), asked, Some("👍".into()));
    SERVERS.block_on(react).unwrap();
    talk.desk.see(&told("👍", Some("Paul"), true));
    talk.desk.act("On mange ?", "❤️");
    talk.desk.see(&told("❤️", None, true));
    talk.desk.picture("reactions");
    until(&talk, &[reaction(false, "❤️"), reaction(true, "👍")]);
    // Toucher la sienne la retire, toucher celle de l'ami la reprend.
    talk.desk.click(&told("❤️", None, true));
    until(&talk, &[reaction(true, "👍")]);
    talk.desk.click(&told("👍", Some("Paul"), false));
    until(&talk, &[reaction(true, "👍"), reaction(false, "👍")]);

    // Les autres sont dans la liste du système, qui se cherche par leur nom une fois chargée.
    talk.desk.act("On mange ?", words::OTHER_EMOJI);
    talk.desk.pause(1_500);
    talk.desk.picture("autre-emoji");
    talk.desk.type_in("popper");
    talk.desk.pause(1_000);
    talk.desk.press("Down");
    talk.desk.press("Return");
    until(&talk, &[reaction(true, "👍"), reaction(false, "🎉")]);
    talk.desk.see(&told("🎉", None, true));
}

#[test]
fn editing() {
    let mut talk = Talk::new();
    talk.says("Demain ?");
    talk.desk.write(words::WRITE, "Rendez-vous à 8 h");
    talk.desk.press("Return");
    talk.desk.see("Rendez-vous à 8 h");
    talk.paul_sees("le message", |one| one.text == "Rendez-vous à 8 h");
    talk.desk.write(words::WRITE, "Et aussi");
    talk.desk.holds(words::WRITE, "Et aussi");

    talk.desk.act("Rendez-vous à 8 h", words::EDIT);
    talk.desk.see(words::EDITING);
    talk.desk.holds(words::WRITE, "Rendez-vous à 8 h");
    talk.desk.focused(words::WRITE);
    talk.desk.select_all();
    talk.desk.type_in("Rendez-vous à 9 h");
    talk.desk.holds(words::WRITE, "Rendez-vous à 9 h");
    talk.desk.picture("modifier");
    talk.desk.press("Return");
    talk.paul_sees("modifié", |one| one.text == "Rendez-vous à 9 h" && one.edited);
    talk.desk.gone(words::EDITING);
    // Ce qui était commencé revient.
    talk.desk.holds(words::WRITE, "Et aussi");

    talk.desk.act("Rendez-vous à 9 h", words::EDIT);
    talk.desk.see(words::STOP_EDITING);
    talk.desk.press("Escape");
    talk.desk.gone(words::STOP_EDITING);
    talk.desk.holds(words::WRITE, "Et aussi");
    // On ne modifie que ce qu'on a écrit.
    talk.desk.menu("Demain ?");
    talk.desk.see(words::REPLY);
    assert!(!talk.desk.has(words::EDIT));
    talk.desk.press("Escape");
    talk.desk.gone(words::REPLY);
    assert!(talk.desk.has(words::CARD));
}

#[test]
fn deleting() {
    let mut talk = Talk::new();
    let secret = talk.says("Un secret").id;
    talk.desk.write(words::WRITE, "Une bêtise");
    talk.desk.press("Return");
    talk.paul_sees("le message", |one| one.text == "Une bêtise");

    talk.desk.act("Un secret", words::DELETE);
    talk.desk.see(&words::for_me_use("Paul"));
    assert!(!talk.desk.has(words::FOR_ALL));
    talk.desk.click(words::FOR_ME);
    talk.desk.gone("Un secret");
    // Le message qui avait le clavier n'est plus là.
    talk.desk.focused(words::WRITE);

    talk.desk.act("Une bêtise", words::DELETE);
    talk.desk.see(&format!("{}\n\n{}", words::for_me_use("Paul"), words::for_all_use("Paul")));
    talk.desk.picture("supprimer");
    talk.desk.click(words::FOR_ALL);
    talk.desk.see("Message supprimé");
    talk.paul_sees("supprimé", |one| one.content == Content::Deleted);
    // Il a gardé le sien.
    talk.paul_sees("son secret", |one| one.id == secret && one.text == "Un secret");
}

#[test]
fn scheduling() {
    let mut talk = Talk::new();
    talk.says("Coucou");
    let plan = |talk: &mut Talk| {
        talk.desk.click(words::ATTACH);
        talk.desk.click(words::SCHEDULE);
    };
    plan(&mut talk);
    talk.desk.see(words::SCHEDULE_NO_MESSAGE);

    talk.desk.write(words::WRITE, "Bon anniversaire");
    talk.desk.holds(words::WRITE, "Bon anniversaire");
    plan(&mut talk);
    talk.desk.see(words::SCHEDULE_TIME);
    // Dans la nuit de samedi à dimanche, il n'y a que « ce matin » qui parte à 8 h.
    let offers = [words::NEXT_MONDAY, words::MONDAY, words::TOMORROW, words::THIS_MORNING];
    let offer = offers.into_iter().find(|one| talk.desk.has(one)).unwrap();
    talk.desk.click(offer);
    talk.desk.picture("programmer");
    let submit = talk.desk.begins(&words::schedule_for(""));
    assert!(submit.ends_with("à\u{A0}8:00"), "{submit}");
    talk.desk.click(&submit);
    talk.desk.gone(words::SCHEDULE_TIME);
    talk.desk.holds(words::WRITE, "");
    talk.desk.click(&words::scheduled_count(1));
    talk.desk.see(&words::scheduled_to("Paul"));
    talk.desk.see("Bon anniversaire");
    talk.desk.picture("programmes");

    talk.desk.click(words::EDIT);
    talk.desk.see(words::SCHEDULE_TIME);
    talk.desk.write(words::SCHEDULE_MESSAGE, "Joyeux ! ");
    // Une heure à la minute près, au clavier.
    talk.desk.write(words::SCHEDULE_TIME, "");
    talk.desk.select_all();
    talk.desk.type_in("21");
    talk.desk.press("Return");
    talk.desk.picture("programmer-changer");
    let submit = talk.desk.begins(&words::schedule_for(""));
    assert!(submit.ends_with("à\u{A0}21:00"), "{submit}");
    talk.desk.click(&submit);
    talk.desk.gone(words::SCHEDULE_TIME);
    talk.desk.see("Bon anniversaireJoyeux !");
    talk.desk.click(words::SEND_NOW);
    talk.desk.see(words::SENT);
    talk.desk.see(words::SCHEDULED_EMPTY);
    talk.paul_sees("reçu", |one| one.text.contains("Joyeux"));
    talk.desk.click(words::BACK);

    talk.desk.write(words::WRITE, "Finalement non");
    talk.desk.holds(words::WRITE, "Finalement non");
    plan(&mut talk);
    let submit = talk.desk.begins(&words::schedule_for(""));
    talk.desk.click(&submit);
    talk.desk.gone(words::SCHEDULE_TIME);
    talk.desk.click(&words::scheduled_count(1));
    talk.desk.click(words::DELETE);
    talk.desk.see(words::UNSCHEDULE_TITLE);
    talk.desk.answer(words::DELETE);
    talk.desk.see(words::MESSAGE_REMOVED);
    talk.desk.see(words::SCHEDULED_EMPTY);
    talk.desk.click(words::BACK);
    talk.desk.see(words::CARD);
    talk.desk.gone(&words::scheduled_count(1));
}

#[test]
fn vanishing() {
    let mut talk = Talk::new();
    talk.says("Coucou");
    talk.desk.click(words::CARD);
    talk.desk.see(&words::timer_hint("Paul"));
    let hour = dates::duration(3_600);
    assert!(!talk.desk.has(words::APPLY));
    talk.desk.reach(words::NO_TIMER);
    // Du choix « Désactivés » au suivant.
    talk.desk.press("Down");
    talk.desk.focused(&hour);
    talk.desk.see(words::APPLY);
    talk.desk.reach(words::APPLY);
    talk.desk.press("Return");
    talk.desk.gone(words::APPLY);
    talk.desk.focused(&hour);
    talk.desk.picture("ephemeres");
    talk.desk.click(words::BACK);
    talk.desk.see(&words::vanishing(&hour));
    let set = |news: &messagerie_app::News| news.conversations[0].lasts == Some(3_600);
    SERVERS.block_on(talk.paul.until(set));
    talk.desk.write(words::WRITE, "Ne reste pas");
    talk.desk.press("Return");
    talk.paul_sees("éphémère", |one: &Message| {
        one.text == "Ne reste pas" && one.lasts == Some(3_600)
    });
    talk.desk.picture("ephemere");
}

/// Sans souris : des messages au menu, du menu à la réponse.
#[test]
fn with_the_keyboard_alone() {
    let mut talk = Talk::new();
    talk.says("Le premier");
    let second = talk.says("Le deuxième").id;
    talk.says("Le dernier");
    talk.desk.see("Le dernier");
    talk.desk.focused(words::WRITE);
    talk.desk.reach("Paul\u{A0}: Le dernier");
    talk.desk.press("Up");
    talk.desk.focused("Paul\u{A0}: Le deuxième");
    talk.desk.press("Menu");
    talk.desk.focused("👍");
    talk.desk.press("Escape");
    talk.desk.focused("Paul\u{A0}: Le deuxième");
    talk.desk.press_shift_f10();
    talk.desk.focused("👍");
    talk.desk.press("Down");
    talk.desk.focused(words::REPLY);
    talk.desk.press("Return");
    talk.desk.focused(words::WRITE);
    talk.desk.type_in("Celui-là");
    talk.desk.press("Return");
    talk.paul_sees("la réponse", |one| {
        one.text == "Celui-là" && one.reply_to.as_ref() == Some(&second)
    });
}

/// À la souris : le bouton se montre au survol, et le clic droit ouvre le menu.
#[test]
fn with_the_mouse() {
    let mut talk = Talk::new();
    talk.says("Bonjour");
    talk.desk.over("Bonjour");
    talk.desk.picture("survol");
    talk.desk.right_click("Bonjour");
    talk.desk.see(words::REPLY);
    talk.desk.picture("clic-droit");
    talk.desk.press("Escape");
    talk.desk.gone(words::REPLY);
}
