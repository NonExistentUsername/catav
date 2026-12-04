//! The keyboard on Windows and Linux: every key the person presses, wherever they type, as the
//! cat's key events (`catav_core::input::key_event::KeyEvent`), as the Mac's event tap makes
//! them (`MacShell/Input/EventTapLogic.swift`).
//!
//! - [`windows`]: Raw Input, keyboard only, delivered to the cat's window in the background
//!   (`RIDEV_INPUTSINK`); the records cleaned of what isn't a key, Windows' synthetic left Ctrl
//!   before AltGr among them; `ToUnicodeEx` for the text.
//! - [`linux`]: a thread reading the keyboards' evdev devices (`/dev/input/event*`, readable
//!   through the `uaccess` udev rule) and sending them to the event loop; xkbcommon for the
//!   text, with the X server's keymap.
//! - [`table`]: the OS's physical keys (scan codes, evdev codes) → the core's key codes.
//! - [`Keyboard`]: the key machine both share: modifiers as flags changes, Caps Lock's state,
//!   repeats, the ISO keyboard found at its 102nd key, and each key down's text.
//!
//! **Privacy:** a key's text (its `characters`) is asked of the OS while its event is made and
//! goes with that event to the cat and the statistics, which read it and drop it. Nothing here
//! keeps it, logs it, prints it or sends it anywhere; nor any key code.

pub mod linux;
pub mod table;
pub mod windows;

use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;

/// Whether the app can read the keyboard, for the tray (Task 10) and the first-run window
/// (phase 4b) to explain.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyboardAccess {
    /// At least one keyboard is read.
    Ok,
    /// No keyboard was found (Linux: no evdev device is one).
    NoDevices,
    /// The keyboards can't be read (Linux: `/dev/input/event*` denied, the udev rule isn't
    /// installed or the session isn't the active one; Windows: Raw Input refused).
    Denied,
}

impl KeyboardAccess {
    /// In words, for the probe's log.
    pub fn describe(self) -> &'static str {
        match self {
            KeyboardAccess::Ok => "keyboards read",
            KeyboardAccess::NoDevices => "no keyboard found",
            KeyboardAccess::Denied => "keyboards not readable",
        }
    }
}

/// What a key did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Down,
    /// The OS's auto-repeat (evdev's value 2); Windows' repeats are downs again.
    Repeat,
    Up,
}

/// What the OS says a physical key is and types: the table's key code, and the text with every
/// modifier applied (Windows: `ToUnicodeEx` over a key state kept from the keys; Linux:
/// xkbcommon's state, fed every key). Behind a trait so tests can stand in for the OS.
pub trait Translator {
    /// The OS's name for a physical key.
    type Key: Copy;

    /// The cat's key for `key` on a keyboard of `layout` ([`table`]).
    fn code(&self, key: Self::Key, layout: PhysicalLayout) -> Option<KeyCode>;

    /// Whether `key` is the ISO keyboard's 102nd key, left of Z.
    fn is_iso_key(&self, key: Self::Key) -> bool;

    /// `key` went down, repeated or came up (`press`; a down of a key already down comes as a
    /// repeat), with the cat's modifier keys in `held` down before it, in the order they went
    /// down. Returns the text the key types now with every modifier applied, for a down or a
    /// repeat; nothing for an up. Called for every key event in order, those the cat's keyboard
    /// hasn't got too, so a translator that keeps a state sees them all.
    fn translate(&mut self, key: Self::Key, press: Press, held: &[KeyCode]) -> String;

    /// Whether Caps Lock is on, after the keys so far.
    fn caps_lock(&self) -> bool;
}

/// The modifier keys, by the core's codes (Win is the core's ⌘, Alt its ⌥).
pub const MODIFIER_KEYS: [KeyCode; 8] = [
    KeyCode::LEFT_SHIFT,
    KeyCode::RIGHT_SHIFT,
    KeyCode::CONTROL,
    KeyCode::RIGHT_CONTROL,
    KeyCode::OPTION,
    KeyCode::RIGHT_OPTION,
    KeyCode::COMMAND,
    KeyCode::RIGHT_COMMAND,
];

/// Whether `code` is a modifier key (not Caps Lock, a lock).
pub fn is_modifier(code: KeyCode) -> bool {
    MODIFIER_KEYS.contains(&code)
}

/// The flag a modifier key sets.
fn flag(code: KeyCode) -> ModifierSet {
    match code {
        KeyCode::LEFT_SHIFT | KeyCode::RIGHT_SHIFT => ModifierSet::SHIFT,
        KeyCode::CONTROL | KeyCode::RIGHT_CONTROL => ModifierSet::CONTROL,
        KeyCode::OPTION | KeyCode::RIGHT_OPTION => ModifierSet::OPTION,
        KeyCode::COMMAND | KeyCode::RIGHT_COMMAND => ModifierSet::COMMAND,
        _ => ModifierSet::EMPTY,
    }
}

/// `text` without its control characters (below U+0020, and DEL): Return, Tab, Backspace,
/// Escape and Ctrl+letter type no text.
pub fn typed_text(text: String) -> String {
    if text.chars().all(|c| c >= ' ' && c != '\u{7f}') {
        return text;
    }
    text.chars()
        .filter(|c| *c >= ' ' && *c != '\u{7f}')
        .collect()
}

/// The key machine: the OS's key events → the cat's, as the Mac's event tap makes them.
/// - A key that isn't a modifier: `Down` (a down while it is down is its repeat,
///   `is_repeat`), with the text it types; `Up` once, if it was seen down.
/// - A modifier key: `FlagsChanged { is_down }` as it goes down and up (its repeats dropped),
///   its flags already changed.
/// - Caps Lock: one `FlagsChanged` a press, `is_down` its new state (its up is nothing).
/// - Every event's flags: the modifier keys held, and Caps Lock if it is on.
///
/// The keyboard is taken for ANSI until its first 102nd key (the key left of Z, which only ISO
/// keyboards have) says it is ISO; that key is then mapped on ISO.
pub struct Keyboard<T: Translator> {
    translator: T,
    layout: PhysicalLayout,
    /// The cat's keys down, in the order they went down (Caps Lock while its key is down).
    held: Vec<KeyCode>,
}

impl<T: Translator> Keyboard<T> {
    pub fn new(translator: T, layout: PhysicalLayout) -> Keyboard<T> {
        Keyboard {
            translator,
            layout,
            held: vec![],
        }
    }

    /// The keyboard's shape as far as its keys have told.
    pub fn layout(&self) -> PhysicalLayout {
        self.layout
    }

    pub fn translator(&self) -> &T {
        &self.translator
    }

    pub fn translator_mut(&mut self) -> &mut T {
        &mut self.translator
    }

    /// The flags now: the modifier keys held and Caps Lock.
    pub fn modifiers(&self) -> ModifierSet {
        let mut m = ModifierSet::EMPTY;
        for code in &self.held {
            m.insert(flag(*code));
        }
        if self.translator.caps_lock() {
            m.insert(ModifierSet::CAPS_LOCK);
        }
        m
    }

    /// `key` went down, repeated or came up at `time` (the cat's clock): the cat's event, if
    /// the key is on its keyboard and the event is one the cat gets.
    pub fn key(&mut self, key: T::Key, press: Press, time: f64) -> Option<KeyEvent> {
        if press != Press::Up && !self.is_iso() && self.translator.is_iso_key(key) {
            self.layout = match self.layout {
                PhysicalLayout::Ansi => PhysicalLayout::Iso,
                _ => PhysicalLayout::PcIso,
            };
        }
        let code = self.translator.code(key, self.layout);
        let down = code.is_some_and(|c| self.held.contains(&c));
        let press = match press {
            Press::Down if down => Press::Repeat,
            p => p,
        };
        let modifiers: Vec<KeyCode> = self
            .held
            .iter()
            .copied()
            .filter(|c| is_modifier(*c))
            .collect();
        let text = self.translator.translate(key, press, &modifiers);
        let code = code?;
        let event = |kind, is_repeat, characters, modifiers| KeyEvent {
            kind,
            code,
            is_repeat,
            characters,
            modifiers,
            time,
        };
        if code == KeyCode::CAPS_LOCK {
            return match press {
                Press::Down => {
                    self.held.push(code);
                    let on = self.translator.caps_lock();
                    Some(event(
                        KeyEventKind::FlagsChanged { is_down: on },
                        false,
                        String::new(),
                        self.modifiers(),
                    ))
                }
                Press::Repeat if !down => {
                    self.held.push(code);
                    None
                }
                Press::Repeat => None,
                Press::Up => {
                    self.held.retain(|c| *c != code);
                    None
                }
            };
        }
        if is_modifier(code) {
            let is_down = match press {
                Press::Down | Press::Repeat if !down => true,
                Press::Up if down => false,
                _ => return None,
            };
            if is_down {
                self.held.push(code);
            } else {
                self.held.retain(|c| *c != code);
            }
            return Some(event(
                KeyEventKind::FlagsChanged { is_down },
                false,
                String::new(),
                self.modifiers(),
            ));
        }
        match press {
            Press::Down | Press::Repeat => {
                if !down {
                    self.held.push(code);
                }
                Some(event(
                    KeyEventKind::Down,
                    press == Press::Repeat,
                    typed_text(text),
                    self.modifiers(),
                ))
            }
            Press::Up if down => {
                self.held.retain(|c| *c != code);
                Some(event(
                    KeyEventKind::Up,
                    false,
                    String::new(),
                    self.modifiers(),
                ))
            }
            Press::Up => None,
        }
    }

    fn is_iso(&self) -> bool {
        matches!(
            self.layout,
            PhysicalLayout::Iso | PhysicalLayout::PcIso | PhysicalLayout::Jis
        )
    }
}
