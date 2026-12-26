use messagerie_linux::{emojis, moments, voice, words};

use crate::at;

#[test]
fn suggests_near_and_useful_times() {
    let near = |now: i64| moments::near(now);
    let names = |now: &str| near(at(now)).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    // Vendredi.
    assert_eq!(
        near(at("2026-12-25T19:30") + 59),
        [
            (words::TONIGHT, at("2026-12-25T20:00")),
            (words::TOMORROW, at("2026-12-26T08:00")),
            (words::MONDAY, at("2026-12-28T08:00")),
        ]
    );
    assert_eq!(names("2026-12-25T19:31"), [words::TOMORROW, words::MONDAY]);
    assert_eq!(
        near(at("2026-12-25T04:59")),
        [
            (words::THIS_MORNING, at("2026-12-25T08:00")),
            (words::TONIGHT, at("2026-12-25T20:00")),
            (words::MONDAY, at("2026-12-28T08:00")),
        ]
    );
    // Dimanche, lundi est déjà « demain ».
    assert_eq!(names("2026-12-27T10:00"), [words::TONIGHT, words::TOMORROW]);
    let monday = near(at("2026-12-28T10:00"));
    assert_eq!(monday.last(), Some(&(words::NEXT_MONDAY, at("2027-01-04T08:00"))));
    // Le changement d'heure ne décale rien.
    let summer = near(at("2026-03-28T12:00"));
    assert_eq!(summer[1], (words::TOMORROW, at("2026-03-29T08:00")));
}

#[test]
fn a_time_already_gone_or_too_far() {
    let now = at("2026-12-25T12:00");
    assert_eq!(moments::refusal(now, now), Some(words::PAST));
    assert_eq!(moments::refusal(now + 60, now), None);
    assert_eq!(moments::refusal(now + 366 * 86_400, now), None);
    assert_eq!(moments::refusal(now + 366 * 86_400 + 1, now), Some(words::TOO_FAR));
    assert_eq!(moments::refusal(i64::MAX, now), Some(words::TOO_FAR));
}

#[test]
fn one_emoji_and_only_one() {
    for one in ["👍", "❤️", "👨‍👩‍👧", "1️⃣", "🇫🇷", "👩🏼"] {
        assert!(emojis::is_one(one), "{one}");
    }
    for other in ["", "a", "ok", "👍👍", "👍 ", "1", "é"] {
        assert!(!emojis::is_one(other), "{other}");
    }
    assert!(emojis::USUAL.iter().all(|one| emojis::is_one(one)));
}

#[test]
fn a_voice_fits_in_few_bars() {
    assert_eq!(voice::summarized(&[]), [0; voice::BARS]);
    assert_eq!(voice::summarized(&[7]), [7; voice::BARS]);
    let levels: Vec<u8> = (0..voice::BARS * 10)
        .map(|one| if one % 10 == 3 { u8::try_from(one / 10).unwrap() } else { 0 })
        .collect();
    let expected: Vec<u8> = (0..u8::try_from(voice::BARS).unwrap()).collect();
    assert_eq!(voice::summarized(&levels), expected);
    assert_eq!(voice::summarized(&[1; 100]).len(), voice::BARS);
}

/// Les mêmes barres que sur Android et sur le site.
#[test]
fn a_level_stays_within_bounds() {
    // Un micro saturé, ou cassé.
    let levels = [(0., 0), (0.25, 110), (1., 219), (1.5, 255), (9., 255), (f32::NAN, 0)];
    for (peak, level) in levels {
        assert_eq!(voice::level(peak), level, "{peak}");
    }
}

#[test]
fn a_clock() {
    let shown = [
        (0., "0:00"),
        (9.6, "0:09"),
        (-1., "0:00"),
        (f64::NAN, "0:00"),
        (65., "1:05"),
        (900., "15:00"),
        (3_725., "1:02:05"),
    ];
    for (seconds, shown) in shown {
        assert_eq!(voice::clock(seconds), shown);
    }
}
