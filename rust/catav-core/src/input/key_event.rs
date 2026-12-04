//! `Input/KeyEvent.swift`.

use crate::keyboard::key_code::KeyCode;
use crate::platform::Platform;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct ModifierSet(pub u8);

impl ModifierSet {
    pub const SHIFT: ModifierSet = ModifierSet(1 << 0);
    pub const CONTROL: ModifierSet = ModifierSet(1 << 1);
    pub const OPTION: ModifierSet = ModifierSet(1 << 2);
    pub const COMMAND: ModifierSet = ModifierSet(1 << 3);
    pub const FUNCTION: ModifierSet = ModifierSet(1 << 4);
    /// Caps Lock is on (a lock, not a held key).
    pub const CAPS_LOCK: ModifierSet = ModifierSet(1 << 5);

    pub const EMPTY: ModifierSet = ModifierSet(0);

    pub fn contains(self, other: ModifierSet) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn insert(&mut self, other: ModifierSet) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: ModifierSet) {
        self.0 &= !other.0;
    }
}

impl std::ops::BitOr for ModifierSet {
    type Output = ModifierSet;
    fn bitor(self, rhs: ModifierSet) -> ModifierSet {
        ModifierSet(self.0 | rhs.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyEventKind {
    Down,
    Up,
    FlagsChanged { is_down: bool },
}

/// One keyboard event as the cat sees it. `characters` is only ever held in memory for the
/// current event (for the key pop-up); it is never stored or logged, and `Debug` prints it as
/// `<redacted>`.
#[derive(Clone, PartialEq)]
pub struct KeyEvent {
    pub kind: KeyEventKind,
    pub code: KeyCode,
    pub is_repeat: bool,
    pub characters: String,
    pub modifiers: ModifierSet,
    pub time: f64,
}

impl std::fmt::Debug for KeyEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyEvent")
            .field("kind", &self.kind)
            .field("code", &self.code)
            .field("is_repeat", &self.is_repeat)
            .field("characters", &format_args!("<redacted>"))
            .field("modifiers", &self.modifiers)
            .field("time", &self.time)
            .finish()
    }
}

impl KeyEvent {
    /// Swift's initializer with `isRepeat: false, characters: "", modifiers: []` defaulted.
    pub fn new(kind: KeyEventKind, code: KeyCode, time: f64) -> KeyEvent {
        KeyEvent {
            kind,
            code,
            is_repeat: false,
            characters: String::new(),
            modifiers: ModifierSet::EMPTY,
            time,
        }
    }

    /// True for a key press that types visible text (letters, digits, punctuation, space), on
    /// the Mac: never with ⌘ or Control held.
    pub fn produces_character(&self) -> bool {
        self.produces_character_on(Platform::Mac)
    }

    /// `produces_character` on `platform`. On Windows and Linux, Ctrl+Alt with a character (and
    /// no Win) types it: Windows reports AltGr as Ctrl+Alt, and AltGr types Polish ą, German @
    /// and Ukrainian ґ. Ctrl alone, or Win, still never types.
    pub fn produces_character_on(&self, platform: Platform) -> bool {
        let m = self.modifiers;
        let alt_gr = platform == Platform::Desktop
            && m.contains(ModifierSet::CONTROL | ModifierSet::OPTION)
            && !m.contains(ModifierSet::COMMAND);
        if self.kind != KeyEventKind::Down
            || m.contains(ModifierSet::COMMAND)
            || (m.contains(ModifierSet::CONTROL) && !alt_gr)
        {
            return false;
        }
        let Some(scalar) = self.characters.chars().next() else {
            return false;
        };
        let v = u32::from(scalar);
        if v < 0x20 || v == 0x7F {
            return false; // control characters, Return, Delete
        }
        if (0xF700..=0xF8FF).contains(&v) {
            return false; // AppKit function-key range (arrows, F-keys)
        }
        true
    }
}
