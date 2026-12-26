use messagerie_linux::words;

use tempfile::TempDir;

use crate::{SERVERS, alone, eventually, support::PASSWORD};

#[test]
fn sign_up_then_come_back() {
    let (_server, mut desk) = alone();
    desk.sign_up("Léa");
    desk.see(words::CONVERSATIONS_EMPTY);
    desk.picture("discussions-vide");
    desk.close();
    desk.open();
    desk.see(words::CONVERSATIONS_EMPTY);
}

/// Tuée avant d'avoir noté le code : elle rouvre dessus.
#[test]
fn the_code_waits_to_be_noted() {
    let (_server, mut desk) = alone();
    desk.click(words::WELCOME_SIGN_UP);
    desk.picture("creer");
    desk.write(words::SIGN_UP_NAME, "Léa");
    desk.write(words::PASSWORD, "court");
    desk.press("Return");
    desk.see(words::error("password_too_short", words::Asked::Other));
    desk.focused(words::PASSWORD);
    desk.picture("creer-erreur");
    desk.select_all();
    desk.type_in(PASSWORD);
    desk.press("Return");
    desk.see(words::SAVE_CODE_TITLE);
    desk.picture("noter");
    assert!(!desk.is_able(words::NEXT));
    desk.click(words::SAVE_CODE_COPY);
    desk.see(words::COPIED);
    let id = desk.texts().into_iter().find(|one| one.len() == 9 && one.contains('-')).unwrap();
    assert!(desk.copied().contains(&id));
    desk.kill();
    desk.open();
    desk.see(words::SAVE_CODE_TITLE);
}

#[test]
fn log_out_then_back_in() {
    let (_server, mut desk) = alone();
    let id = desk.sign_up("Léa");
    desk.click(words::ACCOUNT);
    desk.see(words::ACCOUNT_CURRENT);
    desk.picture("compte");
    desk.reach(words::ACCOUNT_DELETE);
    desk.press_alt_left();
    desk.see(words::CONVERSATIONS_EMPTY);
    desk.click(words::ACCOUNT);
    desk.click(words::ACCOUNT_LOGOUT);
    desk.see(words::ACCOUNT_LOGOUT_TITLE);
    // Entrée garde le compte.
    desk.focused(words::ACCOUNT_STAY);
    desk.press("Return");
    desk.gone(words::ACCOUNT_LOGOUT_TITLE);
    // Échap aussi.
    desk.click(words::ACCOUNT_LOGOUT);
    desk.focused(words::ACCOUNT_STAY);
    desk.press("Escape");
    desk.gone(words::ACCOUNT_LOGOUT_TITLE);
    desk.see(words::ACCOUNT_DEVICES);
    // Revenir ne change pas l'écran derrière la question.
    desk.click(words::ACCOUNT_LOGOUT);
    desk.focused(words::ACCOUNT_STAY);
    desk.press_alt_left();
    assert!(desk.has(words::ACCOUNT_LOGOUT_TITLE) && desk.has(words::ACCOUNT_DEVICES));
    desk.focused(words::ACCOUNT_STAY);
    desk.press("Tab");
    desk.press("Return");

    desk.click(words::WELCOME_LOGIN);
    // Sans tiret, en minuscules : elle s'y retrouve.
    desk.write(words::YOUR_ID, &id.replace('-', "").to_lowercase());
    desk.write(words::PASSWORD, "pas le bon mot de passe");
    desk.press("Return");
    desk.see(words::ERROR_CREDENTIALS_LOGIN);
    desk.write(words::PASSWORD, "");
    desk.select_all();
    desk.type_in(PASSWORD);
    desk.press("Return");
    desk.see(words::CONVERSATIONS_EMPTY);
}

#[test]
fn the_code_gives_a_new_password() {
    let (_server, mut desk) = alone();
    desk.sign_up("Léa");
    desk.click(words::ACCOUNT);
    desk.click(words::ACCOUNT_RENEW_CODE);
    desk.write(words::PASSWORD, "pas le bon mot de passe");
    desk.press("Return");
    desk.see(words::ERROR_CREDENTIALS_PASSWORD);
    desk.focused(words::PASSWORD);
    desk.select_all();
    desk.type_in(PASSWORD);
    desk.press("Return");
    desk.see(words::SAVE_CODE_TITLE);
    desk.click(words::SAVE_CODE_COPY);
    desk.see(words::COPIED);
    let copied = desk.copied();
    let code = copied.split_whitespace().find(|one| one.len() == 29).unwrap().to_owned();
    desk.tick(words::SAVE_CODE_CONFIRM);
    desk.click(words::NEXT);

    desk.click(words::RECOVER_TITLE_CHANGE);
    desk.write(words::YOUR_CODE, &code);
    desk.write(words::RECOVER_PASSWORD, "quatre grandes tartes aux prunes");
    desk.picture("changer");
    desk.press("Return");
    desk.see(words::RECOVER_DONE);
    desk.see(words::ACCOUNT_DEVICES);
}

#[test]
fn delete() {
    let (_server, mut desk) = alone();
    desk.sign_up("Léa");
    desk.click(words::ACCOUNT);
    desk.click(words::ACCOUNT_DELETE);
    desk.write(words::PASSWORD, PASSWORD);
    desk.press("Return");
    desk.see(words::DELETE_DONE);
    desk.see(words::WELCOME_TITLE);
}

/// De la bienvenue au compte créé, sans la souris.
#[test]
fn keyboard_only() {
    let (_server, mut desk) = alone();
    desk.see(words::WELCOME_TITLE);
    desk.focused(words::WELCOME_SIGN_UP);
    desk.press("Return");
    desk.focused(words::SIGN_UP_NAME);
    desk.type_in("Léa");
    desk.press("Tab");
    desk.focused(words::PASSWORD);
    desk.type_in(PASSWORD);
    desk.press("Return");
    desk.see(words::SAVE_CODE_TITLE);
    desk.focused(words::SAVE_CODE_COPY);
    desk.press("Tab");
    desk.focused(words::SAVE_CODE_CONFIRM);
    desk.press("space");
    desk.press("Tab");
    desk.focused(words::NEXT);
    desk.press("Return");
    desk.see(words::CONVERSATIONS_EMPTY);
}

#[test]
fn settings_are_the_same_on_every_device() {
    const WEEK: u32 = 7 * 86_400;
    let (server, mut desk) = alone();
    let (id, dir) = (desk.sign_up("Léa"), TempDir::new().unwrap());
    let other = SERVERS.block_on(server.open(dir.path())).engine;
    SERVERS.block_on(other.login(id, PASSWORD.to_owned())).unwrap();
    let elsewhere = |presence, keep| {
        eventually("les réglages sur l'autre appareil", || {
            let now = SERVERS.block_on(other.settings()).unwrap();
            (now.presence, now.keep) == (presence, keep)
        });
    };
    let week = "7\u{a0}jours";

    desk.click(words::ACCOUNT);
    desk.begins("Tes photos et fichiers prennent 0");
    desk.ticked(words::PRESENCE);
    desk.ticked(words::KEEP_FOREVER);
    desk.tick(words::PRESENCE);
    elsewhere(false, None);

    // Plus court : elle demande d'abord.
    desk.press("Tab");
    desk.focused(words::KEEP_FOREVER);
    desk.press("Down");
    desk.press("Down");
    desk.focused(week);
    desk.ticked(week);
    desk.press("Tab");
    desk.focused(words::APPLY);
    desk.inside(words::APPLY);
    desk.press("Return");
    let asked = words::shorten_title(week);
    desk.see(&asked);
    desk.focused(words::CANCEL);
    desk.picture("garder-moins");
    desk.press("Return");
    desk.gone(&asked);
    elsewhere(false, None);
    desk.click(words::APPLY);
    desk.click(words::SHORTEN_ACTION);
    desk.see(words::DONE);
    desk.gone(words::APPLY);
    desk.focused(week);
    desk.inside(words::DONE);
    elsewhere(false, Some(WEEK));
    desk.picture("reglages");

    // Plus long : rien à craindre.
    desk.press("Up");
    desk.press("Up");
    desk.ticked(words::KEEP_FOREVER);
    desk.gone(words::DONE);
    desk.click(words::APPLY);
    desk.see(words::DONE);
    elsewhere(false, None);

    // Changé ailleurs, relu en revenant.
    SERVERS.block_on(other.keep_messages(Some(WEEK))).unwrap();
    SERVERS.block_on(other.show_presence(true)).unwrap();
    desk.press_alt_left();
    desk.click(words::ACCOUNT);
    desk.ticked(words::PRESENCE);
    desk.ticked(week);

    // Plus long que ce que montre cet écran, mais l'autre appareil garde tout depuis : elle demande.
    SERVERS.block_on(other.keep_messages(None)).unwrap();
    desk.reach(week);
    desk.press("Up");
    desk.ticked("30\u{a0}jours");
    desk.click(words::APPLY);
    desk.see(&words::shorten_title("30\u{a0}jours"));
    desk.press("Escape");
    elsewhere(true, None);
}
