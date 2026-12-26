use messagerie_linux::words::{self, Asked};
use messagerie_linux::{dates, lining, links, names};

use crate::at;

#[test]
fn days_count_midnights() {
    let now = at("2026-12-25T00:30");
    let day = |then| dates::day(at(then), now);
    assert_eq!(day("2026-12-25T00:10"), "Aujourd'hui");
    assert_eq!(day("2026-12-24T23:50"), "Hier");
    assert_eq!(day("2026-12-22T12:00"), "Mardi");
    assert_eq!(day("2026-12-01T12:00"), "Mardi 1 décembre");
    assert_eq!(day("2025-12-31T12:00"), "31 décembre 2025");
    // L'horloge de l'autre appareil avance un peu.
    assert_eq!(day("2026-12-26T00:01"), "Aujourd'hui");
    // L'heure d'été ne compte pas deux fois.
    assert_eq!(dates::day(at("2026-03-28T23:59"), at("2026-03-29T23:59")), "Hier");
}

#[test]
fn the_list_is_shorter() {
    let short = |then| dates::short(at(then), at("2026-12-25T12:00"));
    assert_eq!(short("2026-12-25T09:05"), "09:05");
    assert_eq!(short("2026-12-24T09:05"), "hier");
    assert_eq!(short("2026-12-22T09:05"), "mardi");
    assert_eq!(short("2026-11-01T09:05"), "1 nov.");
    assert_eq!(short("2025-12-31T09:05"), "31/12/2025");
}

#[test]
fn a_date_out_of_this_world_is_still_told() {
    let now = at("2026-12-25T12:00");
    assert!(!dates::day(i64::MAX, now).is_empty());
    assert!(!dates::short(i64::MIN, now).is_empty());
    assert!(!dates::last_seen(i64::MIN, now).is_empty());
}

#[test]
fn lengths() {
    assert_eq!(dates::length(45), "45\u{A0}s");
    assert_eq!(dates::length(12 * 60 + 30), "12\u{A0}min");
    assert_eq!(dates::length(3_600 + 5 * 60), "1\u{A0}h\u{A0}05");
    assert_eq!(dates::duration(3_600), "1\u{A0}heure");
    assert_eq!(dates::duration(7 * 86_400), "7\u{A0}jours");
    assert_eq!(dates::duration(90), "90\u{A0}secondes");
}

#[test]
fn last_seen() {
    let now = at("2026-12-25T12:00");
    let seen = |ago| dates::last_seen(now - ago, now);
    assert_eq!(seen(60), "Utilisé à l'instant");
    assert_eq!(seen(3_700), "Utilisé il y a 1 heure");
    assert_eq!(seen(30 * 3_600), "Utilisé hier");
    assert_eq!(seen(100 * 86_400), "Utilisé il y a 3 mois");
    // Cette horloge retarde.
    assert_eq!(seen(-60), "Utilisé à l'instant");
}

#[test]
fn what_remains() {
    assert_eq!(dates::remaining(599), "Encore 9 min 59 s");
    assert_eq!(dates::remaining(600), "Encore 10 min");
    assert_eq!(dates::remaining(5), "Encore 5 s");
}

#[test]
fn every_error_says_something() {
    let wrong = |asked| words::error("invalid_credentials", asked);
    assert_eq!(wrong(Asked::Recovery), words::ERROR_CREDENTIALS_RECOVER);
    assert_eq!(wrong(Asked::Password), words::ERROR_CREDENTIALS_PASSWORD);
    assert_eq!(wrong(Asked::Login), words::ERROR_CREDENTIALS_LOGIN);
    assert_eq!(words::error("jamais vu", Asked::Other), words::ERROR_OTHER);
}

#[test]
fn links_without_their_punctuation() {
    let found = |text: &'static str| -> Vec<&str> {
        links::found(text).into_iter().map(|one| &text[one]).collect()
    };
    assert_eq!(found("Regarde (https://a.fr/b)."), ["https://a.fr/b"]);
    assert_eq!(found("https://a.fr/b_(c) !"), ["https://a.fr/b_(c)"]);
    assert_eq!(found("http://a.fr, https://b.fr?x=1…"), ["http://a.fr", "https://b.fr?x=1"]);
    assert_eq!(found("HTTPS://A.fr et été https://é.fr/ç"), ["HTTPS://A.fr", "https://é.fr/ç"]);
    assert!(found("xhttps://a.fr éhttps://a.fr https:// javascript:alert(1)").is_empty());
    assert_eq!(found("https://a.fr/\u{202E}gnp.exe"), ["https://a.fr/"]);
}

#[test]
fn invitations() {
    let server = "https://messagerie.arthurp.fr";
    let secret = |text: &str| links::invitation(text, server);
    assert_eq!(secret(&format!("{server}/#ami/abc")).as_deref(), Some("abc"));
    // Tout le message de l'ami, collé.
    let whole = format!("Ajoute-moi sur Messagerie. {server}/#ami/abc \n");
    assert_eq!(secret(&whole).as_deref(), Some("abc"));
    assert_eq!(secret("HTTPS://Messagerie.arthurp.fr/#ami/aBc").as_deref(), Some("aBc"));
    assert_eq!(secret(&format!("{server}/")), None);
    assert_eq!(secret(&format!("{server}/#ami/")), None);
    assert_eq!(secret("https://ailleurs.fr/#ami/abc"), None);
    assert_eq!(secret(&format!("{server}.ailleurs.fr/#ami/abc")), None);
}

#[test]
fn nothing_hides_in_a_name() {
    assert_eq!(names::shown("facture\u{202E}fdp.exe"), "facturefdp.exe");
    assert_eq!(names::shown("a\u{200B}b\u{2066}c\u{FEFF}.pdf"), "abc.pdf");
    assert_eq!(names::shown("ligne\nautre"), "ligne_autre");
    // Les morceaux d'un émoji restent collés.
    assert_eq!(names::shown("👩\u{200D}🚀.jpg"), "👩\u{200D}🚀.jpg");
}

#[test]
fn a_file_keeps_a_harmless_name() {
    let kept = [
        ("photo.jpg", "photo.jpg"),
        ("Facture n°3 (été) : « a? ».pdf", "Facture n°3 (été) : « a? ».pdf"),
        // Il ne sort pas du dossier choisi.
        ("../../etc/passwd", "passwd"),
        ("..\\..\\Démarrage\\x.exe", "x.exe"),
        ("ligne\r\nautre\0.txt", "ligne__autre_.txt"),
        // Il ne se cache pas non plus.
        (".bashrc", "bashrc"),
        ("...", "fichier"),
        (" .x", "x"),
        ("\u{200B}.x", "x"),
        // Sa vraie fin reste visible.
        ("facture.pdf.desktop", "facture.pdf.desktop"),
        ("facture\u{202E}fdp.exe", "facturefdp.exe"),
        ("  x.txt ", "x.txt"),
        ("", "fichier"),
        ("..", "fichier"),
        ("///", "fichier"),
    ];
    for (told, name) in kept {
        assert_eq!(names::safe(told), name, "{told:?}");
    }
}

#[test]
fn a_long_name_keeps_its_ending() {
    let kept = names::safe(&format!("{}.jpeg", "é".repeat(400)));
    assert!(kept.len() <= 200 && kept.ends_with("é.jpeg"));
    // Une fin démesurée n'en est pas une.
    assert_eq!(names::safe(&format!("a.{}", "b".repeat(400))).len(), 200);
    // Un émoji ne se coupe pas en deux.
    let thumbs = names::safe(&format!("a{}.txt", "👍".repeat(200)));
    assert_eq!(thumbs, format!("a{}.txt", "👍".repeat(48)));
    // Coupé, il ne finit pas par une espace.
    let spaced = format!("{} {}", "a".repeat(199), "b".repeat(100));
    assert_eq!(names::safe(&spaced), "a".repeat(199));
}

#[test]
fn moments() {
    let moment = |then| dates::moment(at(then), at("2026-12-25T12:00"));
    assert_eq!(moment("2026-12-25T20:00"), "aujourd'hui à\u{A0}20:00");
    assert_eq!(moment("2026-12-26T08:00"), "demain à\u{A0}8:00");
    assert_eq!(moment("2026-12-24T08:00"), "hier à\u{A0}8:00");
    assert_eq!(moment("2026-12-28T08:05"), "le lundi 28 décembre à\u{A0}8:05");
    assert_eq!(moment("2027-01-01T00:00"), "le vendredi 1 janvier 2027 à\u{A0}0:00");
}

#[test]
fn sizes() {
    assert_eq!(words::size(0), "0\u{A0}octet");
    assert_eq!(words::size(12), "12\u{A0}octets");
    assert_eq!(words::size(1_258_291), "1,2\u{A0}Mo");
    assert_eq!(words::size(1_048_500), "1\u{A0}Mo");
    assert_eq!(words::size(35 * 1_024), "35\u{A0}Ko");
}

#[test]
fn each_id_has_its_own_lining() {
    let tiles = lining::tiles("23ZZ-2222");
    assert_eq!(tiles.len(), lining::ROWS * lining::COLUMNS);
    assert_eq!(tiles[..5], [false; 5]);
    assert_eq!(tiles[5..10], [true, false, false, false, false]);
    // Z vaut 29, soit 11101.
    assert_eq!(tiles[10..15], [true, false, true, true, true]);
    assert_ne!(tiles, lining::tiles("32ZZ-2222"));
}
