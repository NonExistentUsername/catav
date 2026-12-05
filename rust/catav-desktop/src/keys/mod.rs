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
//! - [`LabelSource`] and [`Labeler`]: the keycap labels in the person's layout (`WinLabels`:
//!   `ToUnicodeEx` with an empty key state; `XkbLabels`: a state of its own at level 0 of the
//!   server's active group), made again when the layout changes, never while the gate is shut.
//! - [`Keyboard`]: the key machine both share: modifiers as flags changes, Caps Lock's state,
//!   repeats, the ISO keyboard found at its 102nd key, and each key down's text.
//!
//! **Privacy:** a key's text (its `characters`) is asked of the OS while its event is made and
//! goes with that event to the cat and the statistics, which read it and drop it. While the
//! password gate is shut (a password field, the lock screen) it isn't asked at all
//! ([`Keyboard::set_gated`]). Nothing here keeps it, logs it, prints it or sends it anywhere; nor
//! any key code.

pub mod linux;
pub mod table;
pub mod windows;

use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_shell::labels::labels_for;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Whether the app can read the keyboard, for the tray (Task 10) and the first-run window
/// (phase 4b) to explain.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyboardAccess {
    /// At least one keyboard is read.
    Ok,
    /// No keyboard was found (Linux: no evdev device is one).
    NoDevices,
    /// A keyboard exists but can't be read (Linux: its `/dev/input/event*` isn't readable, the
    /// udev rule isn't installed or another session is the active one; Windows: Raw Input
    /// refused).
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
    /// repeat when `text` asks for it; nothing for an up, or when it doesn't (the password gate
    /// is shut: no text is made at all, `Keyboard::set_gated`). Called for every key event in
    /// order, those the cat's keyboard hasn't got too, so a translator that keeps a state sees
    /// them all, with or without text.
    fn translate(&mut self, key: Self::Key, press: Press, held: &[KeyCode], text: bool) -> String;

    /// Whether Caps Lock is on, after the keys so far.
    fn caps_lock(&self) -> bool;
}

/// The keycap labels in use: what each character key types, by the core's code.
pub type Labels = Arc<BTreeMap<KeyCode, String>>;

/// What the person's layout types on each physical key, for the cat's keycaps, with no key state
/// (no modifier, no dead key pending): a key code and layout in, a character out. Behind a trait
/// so tests can stand in for the OS.
pub trait LabelSource {
    /// What `code` types on a keyboard of `layout`, at its plain level, in the layout active
    /// now; `None` for a key the OS has no character for (a dead key, a control character).
    fn label(&mut self, code: KeyCode, layout: PhysicalLayout) -> Option<String>;

    /// Whether the active layout changed since the last call (the labels are stale).
    fn changed(&mut self) -> bool;
}

/// Keeps the keycap labels up to date: made at the first look, again when the OS says the layout
/// changed ([`LabelSource::changed`], asked on the slow tick only) or the keyboard's shape did,
/// and never while the password gate is shut (the work waits for it to open).
pub struct Labeler<S: LabelSource> {
    source: S,
    /// The labels in use (empty until made).
    labels: Labels,
    /// The shape they were made for; `None`: none made yet.
    made_for: Option<PhysicalLayout>,
    /// The layout changed and the labels are stale.
    stale: bool,
    /// The OS said the layout changed, and nobody has asked since ([`Labeler::layout_changed`]).
    changed: bool,
}

impl<S: LabelSource> Labeler<S> {
    pub fn new(source: S) -> Labeler<S> {
        Labeler {
            source,
            labels: Labels::default(),
            made_for: None,
            stale: false,
            changed: false,
        }
    }

    /// The labels in use; none (empty) until the first [`Labeler::refresh`] makes them.
    pub fn current(&self) -> Labels {
        self.labels.clone()
    }

    /// The new labels, if they are due for a keyboard of `layout`: not made yet, the shape
    /// changed, or the layout did (`tick`: the slow tick is here, so the OS is asked). `gated`
    /// (a password field or the lock screen): nothing is made or asked of the OS for a character,
    /// the change stays pending.
    pub fn refresh(&mut self, layout: PhysicalLayout, gated: bool, tick: bool) -> Option<Labels> {
        // Whether the layout changed is no key's character; it is read behind the gate too, so a
        // switch isn't lost.
        if tick && self.source.changed() {
            self.stale = true;
            self.changed = true;
        }
        if gated || (!self.stale && self.made_for == Some(layout)) {
            return None;
        }
        let geometry = KeyboardGeometry::make(layout);
        let source = &mut self.source;
        let labels = labels_for(&geometry, |code| source.label(code, layout));
        self.labels = Arc::new(labels);
        self.made_for = Some(layout);
        self.stale = false;
        Some(self.labels.clone())
    }

    /// Whether the OS said the layout changed since the last call, gated or not (the Windows hide
    /// shortcut is registered again for the new layout's key).
    pub fn layout_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    pub fn source(&self) -> &S {
        &self.source
    }
}

/// The shape of the keyboard the cat starts with: ISO if the person's is known to be.
pub fn layout_of(prefs: &catav_shell::prefs::AppPrefs) -> PhysicalLayout {
    if prefs.iso_keyboard {
        PhysicalLayout::PcIso
    } else {
        PhysicalLayout::PcAnsi
    }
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
/// keyboards have) says it is ISO; that key is then mapped on ISO. A key typed in a password
/// field mustn't teach it ([`Keyboard::set_gated`]): the cat's keyboard changing shape would
/// show that the password has that key. Nor is its text made: the translator still sees it (its
/// modifiers and locks stay right) but isn't asked for text.
///
/// The keys it has down are its own record: when their key-ups never come (Windows: released on
/// the secure desktop, the lock screen or in an elevated window, which Raw Input doesn't see),
/// the shell asks the OS which are still down ([`Keyboard::release_lost`]) or lets go of all of
/// them ([`Keyboard::release_all`]), so no modifier stays held.
pub struct Keyboard<T: Translator> {
    translator: T,
    layout: PhysicalLayout,
    /// The cat's keys down and the OS's keys they are, in the order they went down (Caps Lock
    /// while its key is down).
    held: Vec<(KeyCode, T::Key)>,
    /// The password gate is shut: keys neither teach the shape nor make text.
    gated: bool,
}

impl<T: Translator> Keyboard<T> {
    pub fn new(translator: T, layout: PhysicalLayout) -> Keyboard<T> {
        Keyboard {
            translator,
            layout,
            held: vec![],
            gated: false,
        }
    }

    /// Whether the password gate is shut for the keys from now on (a password field has the
    /// focus, or the session is locked: `KeyRoute::ready`): they then neither tell the keyboard's
    /// shape nor make text (the translator sees them without being asked for it).
    pub fn set_gated(&mut self, on: bool) {
        self.gated = on;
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

    /// The keys down, by the cat's code and the OS's key, in the order they went down.
    pub fn held(&self) -> impl Iterator<Item = (KeyCode, T::Key)> + '_ {
        self.held.iter().copied()
    }

    /// The flags now: the modifier keys held and Caps Lock.
    pub fn modifiers(&self) -> ModifierSet {
        let mut m = ModifierSet::EMPTY;
        for (code, _) in &self.held {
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
        if press != Press::Up && !self.gated && !self.is_iso() && self.translator.is_iso_key(key) {
            self.layout = match self.layout {
                PhysicalLayout::Ansi => PhysicalLayout::Iso,
                _ => PhysicalLayout::PcIso,
            };
        }
        let code = self.translator.code(key, self.layout);
        let down = code.is_some_and(|c| self.is_held(c));
        let press = match press {
            Press::Down if down => Press::Repeat,
            p => p,
        };
        let modifiers = self.held_modifiers();
        let wants_text = press != Press::Up && !self.gated;
        let text = self
            .translator
            .translate(key, press, &modifiers, wants_text);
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
                    self.held.push((code, key));
                    let on = self.translator.caps_lock();
                    Some(event(
                        KeyEventKind::FlagsChanged { is_down: on },
                        false,
                        String::new(),
                        self.modifiers(),
                    ))
                }
                Press::Repeat if !down => {
                    self.held.push((code, key));
                    None
                }
                Press::Repeat => None,
                Press::Up => {
                    self.held.retain(|(c, _)| *c != code);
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
                self.held.push((code, key));
            } else {
                self.held.retain(|(c, _)| *c != code);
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
                    self.held.push((code, key));
                }
                Some(event(
                    KeyEventKind::Down,
                    press == Press::Repeat,
                    typed_text(text),
                    self.modifiers(),
                ))
            }
            Press::Up if down => {
                self.held.retain(|(c, _)| *c != code);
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

    /// Lets go of the keys held that `is_down` says are up now (`Some(false)`; `None`, it can't
    /// tell, keeps the key), as their lost key-ups would have: a key-up for a key, a flags
    /// change for a modifier; Caps Lock's key just leaves the record. The translator sees each
    /// release. Oldest first.
    pub fn release_lost(
        &mut self,
        mut is_down: impl FnMut(KeyCode, T::Key) -> Option<bool>,
        time: f64,
    ) -> Vec<KeyEvent> {
        let mut out = vec![];
        let mut i = 0;
        while i < self.held.len() {
            let (code, key) = self.held[i];
            if is_down(code, key) == Some(false) {
                out.extend(self.release(i, time));
            } else {
                i += 1;
            }
        }
        out
    }

    /// Lets go of every key held (the session was locked, unlocked or switched), oldest first.
    pub fn release_all(&mut self, time: f64) -> Vec<KeyEvent> {
        self.release_lost(|_, _| Some(false), time)
    }

    /// Lets go of the key held at `i`.
    fn release(&mut self, i: usize, time: f64) -> Option<KeyEvent> {
        let modifiers = self.held_modifiers();
        let (code, key) = self.held.remove(i);
        let _ = self.translator.translate(key, Press::Up, &modifiers, false);
        let kind = if code == KeyCode::CAPS_LOCK {
            return None;
        } else if is_modifier(code) {
            KeyEventKind::FlagsChanged { is_down: false }
        } else {
            KeyEventKind::Up
        };
        Some(KeyEvent {
            kind,
            code,
            is_repeat: false,
            characters: String::new(),
            modifiers: self.modifiers(),
            time,
        })
    }

    fn is_held(&self, code: KeyCode) -> bool {
        self.held.iter().any(|(c, _)| *c == code)
    }

    /// The modifier keys held, in the order they went down.
    fn held_modifiers(&self) -> Vec<KeyCode> {
        self.held
            .iter()
            .map(|(c, _)| *c)
            .filter(|c| is_modifier(*c))
            .collect()
    }

    fn is_iso(&self) -> bool {
        matches!(
            self.layout,
            PhysicalLayout::Iso | PhysicalLayout::PcIso | PhysicalLayout::Jis
        )
    }
}
