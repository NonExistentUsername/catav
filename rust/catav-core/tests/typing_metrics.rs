//! `CatKitTests/TypingMetricsTests.swift`.

use catav_core::behavior::senses::stimulus::KeyInput;
use catav_core::behavior::typing_metrics::TypingMetrics;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;

fn key_down(code: KeyCode, chars: &str, t: f64, mods: ModifierSet) -> KeyEvent {
    let mut e = KeyEvent::new(KeyEventKind::Down, code, t);
    e.characters = chars.to_string();
    e.modifiers = mods;
    e
}

fn letter() -> KeyInput {
    KeyInput::from_event(&key_down(KeyCode::A, "a", 0.0, ModifierSet::EMPTY))
}

fn delete() -> KeyInput {
    KeyInput::from_event(&key_down(
        KeyCode::DELETE,
        "\u{7f}",
        0.0,
        ModifierSet::EMPTY,
    ))
}

#[test]
fn produces_character_rules() {
    let none = ModifierSet::EMPTY;
    assert!(key_down(KeyCode::A, "a", 0.0, none).produces_character());
    assert!(key_down(KeyCode::SPACE, " ", 0.0, none).produces_character());
    assert!(!key_down(KeyCode::RETURN, "\r", 0.0, none).produces_character());
    assert!(!key_down(KeyCode::DELETE, "\u{7f}", 0.0, none).produces_character());
    assert!(!key_down(KeyCode::C, "c", 0.0, ModifierSet::COMMAND).produces_character());
    assert!(!key_down(KeyCode::LEFT_ARROW, "\u{F702}", 0.0, none).produces_character());
    assert!(!key_down(KeyCode::A, "", 0.0, none).produces_character());
    let mut up = KeyEvent::new(KeyEventKind::Up, KeyCode::A, 0.0);
    up.characters = "a".to_string();
    assert!(!up.produces_character());
}

#[test]
fn wpm_from_60_chars() {
    let mut m = TypingMetrics::new();
    for i in 0..300 {
        m.record(&letter(), f64::from(i) * 0.2);
    }
    let wpm = m.wpm(59.8).expect("a speed");
    assert!((wpm - 60.0).abs() < 1.0);
}

#[test]
fn wpm_ignores_long_gaps() {
    let mut m = TypingMetrics::new();
    for i in 0..100 {
        m.record(&letter(), f64::from(i) * 0.2);
    }
    for i in 0..100 {
        m.record(&letter(), 29.8 + f64::from(i) * 0.2);
    }
    let wpm = m.wpm(49.6).expect("a speed");
    assert!(wpm > 55.0); // a naive wall-clock average would give ~48
}

#[test]
fn wpm_nil_with_too_few_keys() {
    let mut m = TypingMetrics::new();
    m.record(&letter(), 0.0);
    assert_eq!(m.wpm(1.0), None);
}

#[test]
fn in_zone_needs_five_seconds() {
    let mut m = TypingMetrics::new();
    let mut t = 0.0;
    let (mut zone_at_3, mut zone_at_10) = (true, false);
    while t < 10.05 {
        m.record(&letter(), t); // 0.12 s spacing = 100 WPM
        let z = m.in_zone(t);
        if (t - 3.0f64).abs() < 0.07 {
            zone_at_3 = z;
        }
        zone_at_10 = z;
        t += 0.12;
    }
    assert!(!zone_at_3);
    assert!(zone_at_10);
}

#[test]
fn leaves_zone_below_sixty() {
    let mut m = TypingMetrics::new();
    let mut t = 0.0;
    while t < 12.0 {
        m.record(&letter(), t);
        m.in_zone(t);
        t += 0.12;
    }
    assert!(m.in_zone(t));
    // stop typing: WPM over the window drops as time passes with no keys
    assert!(!m.in_zone(t + 30.0));
}

#[test]
fn delete_spree_fires_once_per_spree() {
    let mut m = TypingMetrics::new();
    let mut fired: Vec<bool> = vec![];
    for i in 0..6 {
        let t = f64::from(i) * 0.4;
        m.record(&delete(), t);
        fired.push(m.delete_spree(t));
    }
    assert_eq!(fired, [false, false, false, false, true, false]);
    // a new spree after a quiet period can fire again
    for i in 0..5 {
        let t = 10.0 + f64::from(i) * 0.4;
        m.record(&delete(), t);
        let fired = m.delete_spree(t);
        if i == 4 {
            assert!(fired);
        }
    }
}
