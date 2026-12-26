use messagerie_linux::words;

use crate::{alone, support::PASSWORD};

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
