//! The typing statistics behind the menu (`catav_stats_*`'s logic): the core's `StatsBook` and
//! `TypingMetrics`, fed each key as CatKit's `AppModel.handle` fed them.

use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::platform::Platform;
use catav_core::stats::{LocalDay, StatsBook};
use catav_shell::stats::{StatsTracker, local_day};

const DAY: LocalDay = LocalDay {
    year: 2026,
    month: 12,
    day: 7,
};

fn key(kind: KeyEventKind, chars: &str, at: f64) -> KeyEvent {
    KeyEvent {
        kind,
        code: KeyCode::J,
        is_repeat: false,
        characters: chars.to_string(),
        modifiers: ModifierSet::EMPTY,
        time: at,
    }
}

#[test]
fn days_are_gregorian_days_in_years_1_to_9999() {
    assert_eq!(local_day(2026, 12, 7), Some(DAY));
    assert_eq!(local_day(2024, 2, 29).map(|d| d.day), Some(29));
    for (y, m, d) in [
        (2026, 2, 29),
        (2026, 13, 1),
        (2026, 0, 1),
        (2026, 4, 31),
        (0, 1, 1),
        (10_000, 1, 1),
        (2026, 1, -1),
    ] {
        assert_eq!(local_day(y, m, d), None, "{y}-{m}-{d}");
    }
}

/// A press that isn't a repeat counts toward the day; a press that types a character, toward
/// the speed too; key-ups, repeats, modifier changes and bad times or days are ignored.
#[test]
fn presses_count_and_the_rest_is_ignored() {
    let mut t = StatsTracker::new();
    let mut at = 100.0;
    for _ in 0..30 {
        t.record_key(&key(KeyEventKind::Down, "j", at), DAY, at);
        t.record_key(&key(KeyEventKind::Up, "j", at + 0.05), DAY, at + 0.05);
        let mut repeat = key(KeyEventKind::Down, "j", at + 0.1);
        repeat.is_repeat = true;
        t.record_key(&repeat, DAY, at + 0.1);
        t.record_key(
            &key(KeyEventKind::FlagsChanged { is_down: true }, "", at),
            DAY,
            at,
        );
        at += 0.2;
    }
    t.record_key(&key(KeyEventKind::Down, "j", f64::NAN), DAY, f64::NAN);
    let bad_day = LocalDay {
        year: 2026,
        month: 2,
        day: 30,
    };
    t.record_key(&key(KeyEventKind::Down, "j", at), bad_day, at);

    let report = t.report(DAY).unwrap();
    assert_eq!(report.today.keys, 30);
    assert_eq!(report.week.len(), 7);
    assert_eq!(report.week[6].keys, 30);
    assert!(report.today.active_seconds > 0.0);
    let wpm = t.wpm(at).expect("30 characters in the minute");
    assert!(wpm > 0.0);

    // The same keys straight into the core's book.
    let mut book = StatsBook::new();
    let mut at = 100.0;
    for _ in 0..30 {
        book.record_key(DAY, at, true);
        at += 0.2;
    }
    assert_eq!(report.today, book.today(DAY));
}

/// A key without a character (Return, an arrow, a ⌘ shortcut) counts toward the day only.
#[test]
fn keys_without_characters_do_not_count_toward_the_speed() {
    let mut t = StatsTracker::new();
    let mut at = 0.0;
    for i in 0..40 {
        let mut e = key(KeyEventKind::Down, if i % 2 == 0 { "\r" } else { "c" }, at);
        if i % 2 == 1 {
            e.modifiers = ModifierSet::COMMAND;
        }
        t.record_key(&e, DAY, at);
        at += 0.1;
    }
    assert_eq!(t.report(DAY).unwrap().today.keys, 40);
    assert_eq!(t.wpm(at), None);
}

/// AltGr text (Windows reports AltGr as Ctrl+Alt) counts toward the speed on the desktop; on
/// the Mac, a key with Control held never types.
#[test]
fn altgr_text_counts_toward_the_speed_on_the_desktop() {
    let typed = |platform| {
        let mut t = StatsTracker::new();
        t.set_platform(platform);
        let mut at = 0.0;
        for _ in 0..20 {
            let mut e = key(KeyEventKind::Down, "@", at);
            e.modifiers = ModifierSet::CONTROL | ModifierSet::OPTION;
            t.record_key(&e, DAY, at);
            at += 0.2;
        }
        assert_eq!(t.report(DAY).unwrap().today.keys, 20);
        t.wpm(at)
    };
    assert!(typed(Platform::Desktop).is_some());
    assert_eq!(typed(Platform::Mac), None);
}

#[test]
fn speed_samples_streaks_and_the_file() {
    let mut t = StatsTracker::new();
    t.record_wpm(60.0, DAY);
    t.record_wpm(f64::NAN, DAY);
    t.record_wpm(2e9, DAY);
    t.record_wpm(
        40.0,
        LocalDay {
            year: 2026,
            month: 2,
            day: 31,
        },
    );
    let r = t.report(DAY).unwrap();
    assert_eq!(r.today.wpm_count, 1);
    assert_eq!(r.today.peak_wpm, 60.0);
    assert_eq!(r.streak, 0);
    assert!(
        t.report(LocalDay {
            year: 2026,
            month: 2,
            day: 31
        })
        .is_none()
    );

    let back = StatsTracker::from_json(&t.to_json()).unwrap();
    assert_eq!(back.to_json(), t.to_json());
    assert!(StatsTracker::from_json("nope").is_none());
    // A number beyond ±1e9 refuses the file.
    let huge = r#"{"days":[{"day":"2026-12-07","keys":2000000000,"activeSeconds":0,"wpmSum":0,"wpmCount":0,"peakWPM":0}],"version":2}"#;
    assert!(StatsTracker::from_json(huge).is_none());

    t.reset();
    assert_eq!(t.report(DAY).unwrap().today.wpm_count, 0);
}

/// Mondays after a week with keys bring a recap.
#[test]
fn a_monday_brings_the_recap() {
    let mut t = StatsTracker::new();
    let sunday = LocalDay {
        year: 2026,
        month: 12,
        day: 6,
    };
    let monday = LocalDay {
        year: 2026,
        month: 12,
        day: 7,
    };
    t.record_key(&key(KeyEventKind::Down, "a", 10.0), sunday, 10.0);
    let recap = t.report(monday).unwrap().recap.expect("a recap on Monday");
    assert_eq!(recap.keys, 1);
    assert!(t.report(sunday).unwrap().recap.is_none());
}
