//! The password-field gate (spec §2, §4): while a password field has focus no key reaches the
//! cat, its stats or its pop-ups; the keys held as it takes focus are released, and the cat is
//! told Secure Input is on (it covers its eyes).

use catav_core::behavior::senses::stimulus::SecureInputChanged;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_shell::gate::{Admit, KeyGate};

fn key(kind: KeyEventKind, code: KeyCode, chars: &str) -> KeyEvent {
    KeyEvent {
        kind,
        code,
        is_repeat: false,
        characters: chars.to_string(),
        modifiers: ModifierSet::EMPTY,
        time: 0.0,
    }
}

fn down(code: KeyCode, chars: &str) -> KeyEvent {
    key(KeyEventKind::Down, code, chars)
}

fn up(code: KeyCode) -> KeyEvent {
    key(KeyEventKind::Up, code, "")
}

#[test]
fn gate_drops_everything_while_focused() {
    let mut gate = KeyGate::new();
    assert_eq!(gate.admit(&down(KeyCode::J, "j")), Admit::Pass);
    assert_eq!(gate.admit(&up(KeyCode::J)), Admit::Pass);

    gate.password_focused(true, 1.0);
    assert!(gate.is_focused());
    let mut repeat = down(KeyCode::A, "a");
    repeat.is_repeat = true;
    let shift_down = KeyEvent {
        modifiers: ModifierSet::SHIFT,
        ..key(
            KeyEventKind::FlagsChanged { is_down: true },
            KeyCode::LEFT_SHIFT,
            "",
        )
    };
    let shift_up = key(
        KeyEventKind::FlagsChanged { is_down: false },
        KeyCode::LEFT_SHIFT,
        "",
    );
    for e in [
        down(KeyCode::A, "a"),
        repeat,
        up(KeyCode::A),
        shift_down,
        shift_up,
        down(KeyCode::RETURN, "\r"),
        down(KeyCode::B, "b"),
    ] {
        assert_eq!(gate.admit(&e), Admit::Drop, "{e:?}");
    }

    // Focus leaves while Return and B are down (the field took them): their key-ups and
    // repeats stay out too, once; every other key passes again.
    gate.password_focused(false, 2.0);
    assert!(!gate.is_focused());
    let mut b_repeat = down(KeyCode::B, "b");
    b_repeat.is_repeat = true;
    assert_eq!(gate.admit(&b_repeat), Admit::Drop);
    assert_eq!(gate.admit(&up(KeyCode::RETURN)), Admit::Drop);
    assert_eq!(gate.admit(&up(KeyCode::B)), Admit::Drop);
    assert_eq!(gate.admit(&down(KeyCode::B, "b")), Admit::Pass);
    assert_eq!(gate.admit(&up(KeyCode::B)), Admit::Pass);
    assert_eq!(gate.admit(&down(KeyCode::J, "j")), Admit::Pass);
}

#[test]
fn focus_releases_held_keys_and_turns_secure_input_on() {
    let mut gate = KeyGate::new();
    let shift = KeyEvent {
        modifiers: ModifierSet::SHIFT | ModifierSet::CAPS_LOCK,
        ..key(
            KeyEventKind::FlagsChanged { is_down: true },
            KeyCode::LEFT_SHIFT,
            "",
        )
    };
    assert_eq!(gate.admit(&shift), Admit::Pass);
    let caps_on = KeyEvent {
        modifiers: ModifierSet::SHIFT | ModifierSet::CAPS_LOCK,
        ..key(
            KeyEventKind::FlagsChanged { is_down: true },
            KeyCode::CAPS_LOCK,
            "",
        )
    };
    assert_eq!(gate.admit(&caps_on), Admit::Pass, "a tap, not a hold");
    let mut j = down(KeyCode::J, "J");
    j.modifiers = ModifierSet::SHIFT | ModifierSet::CAPS_LOCK;
    assert_eq!(gate.admit(&j), Admit::Pass);
    let caps = |mut e: KeyEvent| {
        e.modifiers = ModifierSet::SHIFT | ModifierSet::CAPS_LOCK;
        e
    };
    assert_eq!(gate.admit(&caps(down(KeyCode::K, "K"))), Admit::Pass);
    assert_eq!(gate.admit(&caps(up(KeyCode::K))), Admit::Pass);

    let change = gate.password_focused(true, 4.5);
    assert_eq!(change.secure, Some(SecureInputChanged { on: true }));
    // In the order they went down, stamped at the focus, without characters; only Caps Lock
    // (a lock, not a held key) stays in the flags.
    let releases: Vec<(KeyEventKind, KeyCode)> =
        change.releases.iter().map(|e| (e.kind, e.code)).collect();
    assert_eq!(
        releases,
        [
            (
                KeyEventKind::FlagsChanged { is_down: false },
                KeyCode::LEFT_SHIFT
            ),
            (KeyEventKind::Up, KeyCode::J),
        ]
    );
    for e in &change.releases {
        assert_eq!(e.time, 4.5);
        assert!(e.characters.is_empty());
        assert!(!e.is_repeat);
        assert_eq!(e.modifiers, ModifierSet::CAPS_LOCK);
    }

    // No change, no news.
    let again = gate.password_focused(true, 5.0);
    assert!(again.releases.is_empty() && again.secure.is_none());
    // The keys released at the focus are forgotten: their real key-ups are dropped with the rest.
    assert_eq!(gate.admit(&up(KeyCode::J)), Admit::Drop);

    let left = gate.password_focused(false, 6.0);
    assert_eq!(left.secure, Some(SecureInputChanged { on: false }));
    assert!(left.releases.is_empty());
    assert_eq!(
        gate.admit(&up(KeyCode::J)),
        Admit::Pass,
        "a stray key-up passes"
    );
}
