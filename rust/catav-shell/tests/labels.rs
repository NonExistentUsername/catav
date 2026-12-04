//! Keycap labels (`MacShell/Input/LayoutLabels.swift` `labels(for:geometry:)`, and the values of
//! `MacShellTests/LayoutLabelTests.swift`): character keys show the layout's text, one character
//! uppercased like a real keycap; a control character or nothing falls back to the US label;
//! space is blank; every other key shows its fixed symbol.

use catav_core::keyboard::key_code::{KeyCode, KeyRole};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::keyboard::us_key_labels::USKeyLabels;
use catav_shell::labels::{keycap_label, labels_for};

/// The US layout's unshifted text.
fn us(code: KeyCode) -> Option<String> {
    USKeyLabels::labels().get(&code).map(|l| l.to_lowercase())
}

#[test]
fn us_layout_labels_letters() {
    let labels = labels_for(&KeyboardGeometry::make(PhysicalLayout::Ansi), us);
    assert_eq!(labels[&KeyCode::A], "A");
    assert_eq!(labels[&KeyCode::Q], "Q");
    assert_eq!(labels[&KeyCode::ONE], "1");
    assert_eq!(labels[&KeyCode::SEMICOLON], ";");
}

#[test]
fn labels_for_a_non_latin_layout() {
    let ua = |code: KeyCode| {
        (code == KeyCode::A)
            .then(|| "ф".to_string())
            .or_else(|| us(code))
    };
    let labels = labels_for(&KeyboardGeometry::make(PhysicalLayout::Ansi), ua);
    assert_eq!(labels[&KeyCode::A], "Ф");
}

#[test]
fn special_keys_use_symbols() {
    let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let labels = labels_for(&geometry, us);
    assert_eq!(labels[&KeyCode::RETURN], "⏎");
    assert_eq!(labels[&KeyCode::COMMAND], "⌘");
    assert_eq!(labels[&KeyCode::SPACE], "");
    // Every key has a label: its text, its symbol, or a blank space bar.
    for cap in &geometry.keys {
        match cap.role {
            KeyRole::Character | KeyRole::Space => assert!(labels.contains_key(&cap.code)),
            _ => assert_eq!(labels.get(&cap.code).map(String::as_str), cap.symbol),
        }
    }
}

/// `translate`'s guards: nothing, empty text, a control character (below 0x20) or DEL fall back
/// to the US label; text of more than one character is kept as it is.
#[test]
fn control_characters_and_nothing_fall_back_to_us_labels() {
    let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let odd = |code: KeyCode| match code {
        KeyCode::A => None,
        KeyCode::S => Some(String::new()),
        KeyCode::D => Some("\u{1}".to_string()),
        KeyCode::F => Some("\u{7f}".to_string()),
        KeyCode::G => Some("ab".to_string()),
        KeyCode::H => Some("ß".to_string()),
        KeyCode::J => Some("e\u{301}".to_string()),
        _ => us(code),
    };
    let labels = labels_for(&geometry, odd);
    assert_eq!(labels[&KeyCode::A], "A");
    assert_eq!(labels[&KeyCode::S], "S");
    assert_eq!(labels[&KeyCode::D], "D");
    assert_eq!(labels[&KeyCode::F], "F");
    assert_eq!(labels[&KeyCode::G], "ab");
    assert_eq!(labels[&KeyCode::H], "SS", "Swift's uppercased()");
    assert_eq!(
        labels[&KeyCode::J],
        "E\u{301}",
        "one character of two scalars"
    );

    assert_eq!(keycap_label("q"), Some("Q".to_string()));
    assert_eq!(keycap_label("\u{1f}x"), None);
    assert_eq!(keycap_label(" "), Some(" ".to_string()));
}
