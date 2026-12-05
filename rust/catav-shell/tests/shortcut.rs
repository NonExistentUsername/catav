//! The hide shortcut (`catav_shell::shortcut`): the default, the exact match, how it is stored in
//! the preferences, how it is worded and what recording takes.

use catav_core::input::key_event::ModifierSet;
use catav_core::keyboard::key_code::KeyCode;
use catav_shell::app::Desktop;
use catav_shell::form::{self, Change};
use catav_shell::prefs::AppPrefs;
use catav_shell::shortcut::{Note, Os, Recorded, Shortcut, record};
use serde_json::{Value, json};

const CTRL: ModifierSet = ModifierSet::CONTROL;
const ALT: ModifierSet = ModifierSet::OPTION;
const WIN: ModifierSet = ModifierSet::COMMAND;
const SHIFT: ModifierSet = ModifierSet::SHIFT;

/// The Mac's ⌃⌥⌘C with ⌘ as the Windows or Super key, named for each OS.
#[test]
fn default_shortcut_is_ctrl_alt_win_c() {
    let d = Shortcut::DEFAULT;
    assert_eq!(d.modifiers, CTRL | ALT | WIN);
    assert_eq!(d.code, KeyCode::C);
    assert!(d.is_valid());
    assert_eq!(d.label(Os::Windows), "Ctrl+Alt+Win+C");
    assert_eq!(d.label(Os::Linux), "Ctrl+Alt+Super+C");
    assert_eq!(AppPrefs::desktop().hide_shortcut, Some(d));
}

/// The modifiers must be exactly the chord's (one more is another chord); Caps Lock, a lock and
/// not a held key, doesn't count; a different key doesn't match.
#[test]
fn matches_needs_exact_modifiers() {
    let d = Shortcut::DEFAULT;
    assert!(d.matches(CTRL | ALT | WIN, KeyCode::C));
    assert!(!d.matches(CTRL | ALT | WIN | SHIFT, KeyCode::C));
    assert!(!d.matches(CTRL | ALT, KeyCode::C));
    assert!(!d.matches(CTRL | WIN, KeyCode::C));
    assert!(!d.matches(ModifierSet::EMPTY, KeyCode::C));
    assert!(!d.matches(CTRL | ALT | WIN, KeyCode::V));
    assert!(d.matches(CTRL | ALT | WIN | ModifierSet::CAPS_LOCK, KeyCode::C));
    assert!(d.matches(CTRL | ALT | WIN | ModifierSet::FUNCTION, KeyCode::C));
}

#[test]
fn a_shortcut_needs_ctrl_alt_or_win_and_a_key() {
    let with = |modifiers, code| Shortcut { modifiers, code }.is_valid();
    assert!(with(CTRL, KeyCode::H));
    assert!(with(ALT | SHIFT, KeyCode::F5));
    assert!(with(WIN, KeyCode::SPACE));
    assert!(!with(SHIFT, KeyCode::H), "Shift alone types text");
    assert!(!with(ModifierSet::EMPTY, KeyCode::F5));
    assert!(
        !with(ModifierSet::CAPS_LOCK | CTRL, KeyCode::H),
        "a lock isn't one"
    );
    assert!(!with(CTRL, KeyCode::LEFT_SHIFT), "a modifier isn't the key");
    assert!(!with(CTRL, KeyCode::COMMAND));
    assert!(!with(CTRL | ALT, KeyCode::CAPS_LOCK));
}

#[test]
fn keys_are_named_as_on_a_pc() {
    let name = |modifiers, code| Shortcut { modifiers, code }.label(Os::Windows);
    assert_eq!(name(CTRL | SHIFT, KeyCode::F5), "Ctrl+Shift+F5");
    assert_eq!(name(ALT, KeyCode::SPACE), "Alt+Space");
    assert_eq!(name(WIN | CTRL, KeyCode::LEFT_ARROW), "Ctrl+Win+Left");
    assert_eq!(name(CTRL, KeyCode::KEYPAD7), "Ctrl+Num 7");
    assert_eq!(name(CTRL, KeyCode::SEMICOLON), "Ctrl+;");
    assert_eq!(name(CTRL, KeyCode::ESCAPE), "Ctrl+Esc");
}

/// Missing is the default, `null` is none, a value is kept; each reads back as written, and
/// keys this version doesn't know stay in the file over a save.
#[test]
fn shortcut_round_trips_in_prefs() {
    let d = AppPrefs::desktop();
    // Missing: the default.
    assert_eq!(
        AppPrefs::from_json("{}", d).hide_shortcut,
        Some(Shortcut::DEFAULT)
    );
    // The default is written as a value, so a newer default never changes the person's.
    let v: Value = serde_json::from_str(&d.to_json()).unwrap();
    assert_eq!(
        v["catav.hideShortcut"],
        json!({"code": 8, "modifiers": ["ctrl", "alt", "win"]})
    );
    // null: none, and it stays none.
    let none = AppPrefs {
        hide_shortcut: None,
        ..d
    };
    assert!(none.to_json().contains(r#""catav.hideShortcut":null"#));
    assert_eq!(AppPrefs::from_json(&none.to_json(), d), none);
    assert_eq!(
        serde_json::from_str::<AppPrefs>(r#"{"catav.hideShortcut":null}"#).unwrap(),
        none
    );
    // A value.
    let mine = AppPrefs {
        hide_shortcut: Some(Shortcut {
            modifiers: CTRL | SHIFT,
            code: KeyCode::F5,
        }),
        ..d
    };
    let text = mine.to_json();
    assert_eq!(AppPrefs::from_json(&text, d), mine);
    // Over a file with keys of its own, cleared: the key is null, the others stay.
    let over = none.to_json_over(
        r#"{"catav.future":[1],"catav.hideShortcut":{"code":4,"modifiers":["alt"]}}"#,
    );
    let v: Value = serde_json::from_str(&over).unwrap();
    assert_eq!(v["catav.future"], json!([1]));
    assert_eq!(v["catav.hideShortcut"], Value::Null);
}

/// A stored value that doesn't read (the wrong type, an unknown or repeated modifier, a chord
/// with none of Ctrl, Alt or Win, a modifier as its key) is the default, as every bad value is.
#[test]
fn an_unreadable_shortcut_is_the_default() {
    let read = |value: Value| {
        let text = json!({ "catav.hideShortcut": value }).to_string();
        AppPrefs::from_json(&text, AppPrefs::desktop()).hide_shortcut
    };
    for bad in [
        json!("ctrl+c"),
        json!(7),
        json!({"code": 8}),
        json!({"code": "c", "modifiers": ["ctrl"]}),
        json!({"code": 8, "modifiers": ["ctrl", "hyper"]}),
        json!({"code": 8, "modifiers": ["ctrl", "ctrl"]}),
        json!({"code": 8, "modifiers": ["shift"]}),
        json!({"code": 8, "modifiers": []}),
        json!({"code": 56, "modifiers": ["ctrl"]}),
        json!({"code": 70000, "modifiers": ["ctrl"]}),
    ] {
        assert_eq!(read(bad.clone()), Some(Shortcut::DEFAULT), "{bad}");
    }
    assert_eq!(
        read(json!({"code": 4, "modifiers": ["ctrl", "alt"]})),
        Some(Shortcut {
            modifiers: CTRL | ALT,
            code: KeyCode::H
        })
    );
}

/// The one change path: sets the preference, asks the shell to register it again and to save.
#[test]
fn changing_the_shortcut_registers_it_again() {
    let desktop = Desktop::new();
    let mut prefs = AppPrefs::desktop();
    let mut modules =
        desktop.load_settings(&catav_core::behavior::settings_storage::MemoryStorage::new());
    let mine = Shortcut {
        modifiers: CTRL | ALT,
        code: KeyCode::H,
    };
    let e = form::apply(
        &desktop,
        &mut prefs,
        &mut modules,
        &Change::HideShortcut(Some(mine)),
    );
    assert_eq!(prefs.hide_shortcut, Some(mine));
    assert!(e.shortcut && e.save_prefs);
    assert!(!e.config && !e.save_settings && e.visible.is_none());
    let e = form::apply(
        &desktop,
        &mut prefs,
        &mut modules,
        &Change::HideShortcut(None),
    );
    assert_eq!(prefs.hide_shortcut, None);
    assert!(e.shortcut && e.save_prefs);
}

/// Recording takes the next valid chord; a key without Ctrl, Alt or Win is told so, and
/// recording goes on.
#[test]
fn recording_takes_the_next_valid_chord() {
    assert_eq!(
        record(CTRL | SHIFT, KeyCode::F5),
        Recorded::Taken(Shortcut {
            modifiers: CTRL | SHIFT,
            code: KeyCode::F5
        })
    );
    // Caps Lock is on: not part of the chord.
    assert_eq!(
        record(ALT | ModifierSet::CAPS_LOCK, KeyCode::H),
        Recorded::Taken(Shortcut {
            modifiers: ALT,
            code: KeyCode::H
        })
    );
    // Plain typing and Shift alone aren't shortcuts.
    assert_eq!(record(ModifierSet::EMPTY, KeyCode::H), Recorded::Invalid);
    assert_eq!(record(SHIFT, KeyCode::H), Recorded::Invalid);
    assert_eq!(
        Note::Invalid.text(Os::Windows),
        "Use Ctrl, Alt or Win with a key"
    );
    assert_eq!(
        Note::Invalid.text(Os::Linux),
        "Use Ctrl, Alt or Super with a key"
    );
    assert_eq!(
        Note::Taken.text(Os::Linux),
        "Another app uses this shortcut"
    );
}

/// Esc by itself cancels; with a modifier it is a chord like another.
#[test]
fn escape_cancels_recording() {
    assert_eq!(
        record(ModifierSet::EMPTY, KeyCode::ESCAPE),
        Recorded::Cancelled
    );
    assert_eq!(
        record(ModifierSet::CAPS_LOCK, KeyCode::ESCAPE),
        Recorded::Cancelled
    );
    assert_eq!(
        record(CTRL, KeyCode::ESCAPE),
        Recorded::Taken(Shortcut {
            modifiers: CTRL,
            code: KeyCode::ESCAPE
        })
    );
}
