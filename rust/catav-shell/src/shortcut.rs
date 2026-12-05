//! The hide shortcut: a chord of modifiers and one physical key that shows or hides the cat (the
//! Mac's ⌃⌥⌘C, `KeyboardShortcuts_toggleCat`), how it is stored, matched, worded and recorded.
//! No OS in it: the desktop registers it (Windows' `RegisterHotKey`) or matches it in its key
//! flow (Linux) and takes the chord to record from the keys that passed the password gate.
//!
//! **Matched on key codes only** (the core's physical key codes, never a character), so the
//! shortcut does not depend on what the keys type, and nothing typed is read for it.
//!
//! **Stored** in `catav.hideShortcut` as a small JSON object, `{"code":8,"modifiers":["ctrl",
//! "alt","win"]}`: `code` the core's key code number (the Mac's virtual key code), `modifiers`
//! from `ctrl`, `alt`, `shift` and `win` (the Windows or Super key, the core's ⌘), each at most
//! once. A value that doesn't read, or isn't a valid chord, is the default; `null` is "none".

use catav_core::input::key_event::ModifierSet;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::us_key_labels::USKeyLabels;
use serde::de::{Deserializer, Error as _};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};

/// The modifiers a shortcut is made of (Caps Lock and Fn are never part of one).
const CHORD: ModifierSet = ModifierSet(
    ModifierSet::CONTROL.0 | ModifierSet::OPTION.0 | ModifierSet::COMMAND.0 | ModifierSet::SHIFT.0,
);

/// Which words name the modifiers: Windows' key is "Win", Linux's "Super".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Os {
    Windows,
    Linux,
}

/// A chord: modifiers held and one key that isn't a modifier.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shortcut {
    /// `CONTROL`, `OPTION` (Alt), `COMMAND` (Win or Super) and `SHIFT` only.
    pub modifiers: ModifierSet,
    pub code: KeyCode,
}

impl Shortcut {
    /// The default, Ctrl+Alt+Win/Super+C: the Mac's ⌃⌥⌘C with ⌘ as Win. (Ctrl+Alt alone is AltGr
    /// on many layouts.)
    pub const DEFAULT: Shortcut = Shortcut {
        modifiers: ModifierSet(
            ModifierSet::CONTROL.0 | ModifierSet::OPTION.0 | ModifierSet::COMMAND.0,
        ),
        code: KeyCode::C,
    };

    /// Whether the modifiers `held` and the key `code` pressed are this chord: the modifiers
    /// exactly (one more or fewer is another chord), Caps Lock and Fn ignored.
    pub fn matches(&self, held: ModifierSet, code: KeyCode) -> bool {
        code == self.code && ModifierSet(held.0 & CHORD.0) == self.modifiers
    }

    /// At least one of Ctrl, Alt or Win, and a key that isn't a modifier or a lock; only the
    /// four modifiers a shortcut takes.
    pub fn is_valid(&self) -> bool {
        let wanted = ModifierSet::CONTROL | ModifierSet::OPTION | ModifierSet::COMMAND;
        self.modifiers.0 & !CHORD.0 == 0
            && self.modifiers.0 & wanted.0 != 0
            && !is_modifier_or_lock(self.code)
    }

    /// Its name for `os`: "Ctrl+Alt+Win+C", "Ctrl+Alt+Super+C" (Ctrl, Alt, Shift, Win, then the
    /// key).
    pub fn label(&self, os: Os) -> String {
        let mut parts: Vec<String> = vec![];
        let held = |m: ModifierSet| self.modifiers.contains(m);
        if held(ModifierSet::CONTROL) {
            parts.push("Ctrl".into());
        }
        if held(ModifierSet::OPTION) {
            parts.push("Alt".into());
        }
        if held(ModifierSet::SHIFT) {
            parts.push("Shift".into());
        }
        if held(ModifierSet::COMMAND) {
            parts.push(win_name(os).into());
        }
        parts.push(key_name(self.code));
        parts.join("+")
    }
}

/// The Windows or Super key's name.
fn win_name(os: Os) -> &'static str {
    match os {
        Os::Windows => "Win",
        Os::Linux => "Super",
    }
}

/// Modifier keys and the locks: never the key of a chord.
fn is_modifier_or_lock(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::LEFT_SHIFT
            | KeyCode::RIGHT_SHIFT
            | KeyCode::CONTROL
            | KeyCode::RIGHT_CONTROL
            | KeyCode::OPTION
            | KeyCode::RIGHT_OPTION
            | KeyCode::COMMAND
            | KeyCode::RIGHT_COMMAND
            | KeyCode::CAPS_LOCK
            | KeyCode::FUNCTION
    )
}

/// What the key is called on a PC keyboard: its character on a US one, else its name.
pub fn key_name(code: KeyCode) -> String {
    if let Some(label) = USKeyLabels::labels().get(&code) {
        return (*label).to_string();
    }
    let fixed = [
        (KeyCode::SPACE, "Space"),
        (KeyCode::TAB, "Tab"),
        (KeyCode::RETURN, "Enter"),
        (KeyCode::DELETE, "Backspace"),
        (KeyCode::FORWARD_DELETE, "Delete"),
        (KeyCode::ESCAPE, "Esc"),
        (KeyCode::HELP, "Insert"),
        (KeyCode::HOME, "Home"),
        (KeyCode::END, "End"),
        (KeyCode::PAGE_UP, "Page Up"),
        (KeyCode::PAGE_DOWN, "Page Down"),
        (KeyCode::LEFT_ARROW, "Left"),
        (KeyCode::RIGHT_ARROW, "Right"),
        (KeyCode::UP_ARROW, "Up"),
        (KeyCode::DOWN_ARROW, "Down"),
        (KeyCode::KEYPAD_ENTER, "Num Enter"),
        (KeyCode::KEYPAD_DECIMAL, "Num ."),
        (KeyCode::KEYPAD_MINUS, "Num -"),
        (KeyCode::KEYPAD_EQUALS, "Num ="),
    ];
    if let Some((_, name)) = fixed.iter().find(|(c, _)| *c == code) {
        return (*name).to_string();
    }
    let function = [
        KeyCode::F1,
        KeyCode::F2,
        KeyCode::F3,
        KeyCode::F4,
        KeyCode::F5,
        KeyCode::F6,
        KeyCode::F7,
        KeyCode::F8,
        KeyCode::F9,
        KeyCode::F10,
        KeyCode::F11,
        KeyCode::F12,
        KeyCode::F13,
        KeyCode::F14,
        KeyCode::F15,
        KeyCode::F16,
        KeyCode::F17,
        KeyCode::F18,
        KeyCode::F19,
    ];
    if let Some(n) = function.iter().position(|c| *c == code) {
        return format!("F{}", n + 1);
    }
    let keypad = [
        KeyCode::KEYPAD0,
        KeyCode::KEYPAD1,
        KeyCode::KEYPAD2,
        KeyCode::KEYPAD3,
        KeyCode::KEYPAD4,
        KeyCode::KEYPAD5,
        KeyCode::KEYPAD6,
        KeyCode::KEYPAD7,
        KeyCode::KEYPAD8,
        KeyCode::KEYPAD9,
    ];
    if let Some(n) = keypad.iter().position(|c| *c == code) {
        return format!("Num {n}");
    }
    format!("Key {}", code.0)
}

// MARK: - Stored form

/// `{"code":8,"modifiers":["ctrl","alt","win"]}`.
#[derive(Serialize, Deserialize)]
struct Stored {
    code: u16,
    modifiers: Vec<String>,
}

const NAMES: [(&str, ModifierSet); 4] = [
    ("ctrl", ModifierSet::CONTROL),
    ("alt", ModifierSet::OPTION),
    ("shift", ModifierSet::SHIFT),
    ("win", ModifierSet::COMMAND),
];

impl Serialize for Shortcut {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Stored {
            code: self.code.0,
            modifiers: NAMES
                .iter()
                .filter(|(_, m)| self.modifiers.contains(*m))
                .map(|(name, _)| (*name).to_string())
                .collect(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Shortcut {
    /// A stored chord; one that isn't valid (a modifier as its key, none of Ctrl, Alt or Win, an
    /// unknown or repeated modifier) is an error.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Shortcut, D::Error> {
        let stored = Stored::deserialize(deserializer)?;
        let mut modifiers = ModifierSet::EMPTY;
        for name in &stored.modifiers {
            let (_, m) = NAMES
                .iter()
                .find(|(n, _)| n == name)
                .ok_or_else(|| D::Error::custom("unknown modifier"))?;
            if modifiers.contains(*m) {
                return Err(D::Error::custom("repeated modifier"));
            }
            modifiers.insert(*m);
        }
        let shortcut = Shortcut {
            modifiers,
            code: KeyCode(stored.code),
        };
        if shortcut.is_valid() {
            Ok(shortcut)
        } else {
            Err(D::Error::custom("not a valid shortcut"))
        }
    }
}

// MARK: - Recording

/// What a key pressed while the person records a shortcut did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Recorded {
    /// The chord is the new shortcut.
    Taken(Shortcut),
    /// A chord that isn't one ([`Note::Invalid`] says why): recording goes on.
    Invalid,
    /// Esc by itself: recording stops, nothing changes.
    Cancelled,
}

/// A key `code` went down (not a repeat) with the modifiers `held` while recording: the next
/// chord is taken, a bare Esc cancels. Modifier keys alone never come here (they aren't key
/// downs); a key with no Ctrl, Alt or Win is invalid.
pub fn record(held: ModifierSet, code: KeyCode) -> Recorded {
    if code == KeyCode::ESCAPE && ModifierSet(held.0 & CHORD.0) == ModifierSet::EMPTY {
        return Recorded::Cancelled;
    }
    let chord = Shortcut {
        modifiers: ModifierSet(held.0 & CHORD.0),
        code,
    };
    if chord.is_valid() {
        Recorded::Taken(chord)
    } else {
        Recorded::Invalid
    }
}

/// A word beside the recorder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Note {
    /// The chord typed isn't a shortcut.
    Invalid,
    /// Another app has the chord (Windows' `RegisterHotKey` said so); the shortcut stays saved.
    Taken,
}

impl Note {
    /// In words, for `os`.
    pub fn text(self, os: Os) -> String {
        match self {
            Note::Invalid => format!("Use Ctrl, Alt or {} with a key", win_name(os)),
            Note::Taken => "Another app uses this shortcut".to_string(),
        }
    }
}
