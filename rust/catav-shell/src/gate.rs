//! The password-field gate (spec §2 and §4): while a password field has focus, no key reaches
//! the cat, its stats or its pop-ups, and the cat covers its eyes as it does for the Mac's
//! Secure Input.
//!
//! The shell runs every key event through [`KeyGate::admit`] before the driver, the stats and
//! anything else, and tells the gate when a password field gains or loses focus
//! ([`KeyGate::password_focused`]). On the change to focused it gets back key-ups for the keys
//! held at that moment, to hand the driver before anything else (they end those keys in the
//! brain: the paws' holds, and the held key a shortcut reaction leans on, which Secure Input
//! alone doesn't end), and the `SecureInputChanged` to send it (the brain releases every paw
//! hold as it turns on, `key_mirror.rs`, and covers the eyes while the keyboard is in use, which
//! the shell's activity report keeps telling it). Keys that go down while focused stay out after
//! the focus leaves too: their repeats and key-ups are dropped, once.

use catav_core::behavior::senses::stimulus::SecureInputChanged;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;

/// What to do with a key event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Admit {
    /// Hand it on (driver, stats, pop-ups).
    Pass,
    /// Drop it: nothing after the focus reaches anything.
    Drop,
}

/// What a focus change asks of the shell, in this order: hand `releases` to the driver, then
/// send `secure`.
#[derive(Clone, Debug, Default)]
pub struct FocusChange {
    /// A key-up (a modifier's release for a modifier) for each key held as the field took
    /// focus, in the order they went down, stamped at the focus, without characters. Caps Lock
    /// is a lock, not a held key: it keeps its flag and gets no release.
    pub releases: Vec<KeyEvent>,
    /// The Secure Input change; `None` when the focus didn't change.
    pub secure: Option<SecureInputChanged>,
}

/// A key held down: its code, and whether it's a modifier (a flags change).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Held {
    code: KeyCode,
    modifier: bool,
}

/// The gate: a pure state machine over the key events and the focus.
#[derive(Clone, Debug, Default)]
pub struct KeyGate {
    focused: bool,
    /// Keys down that passed, in the order they went down.
    held: Vec<Held>,
    /// Keys that went down while focused and haven't come up.
    swallowed: Vec<KeyCode>,
    /// The flags of the last event that passed (for Caps Lock, a lock rather than a key).
    modifiers: ModifierSet,
}

impl KeyGate {
    pub fn new() -> KeyGate {
        KeyGate::default()
    }

    /// A password field gained (`true`) or lost focus at `now`.
    pub fn password_focused(&mut self, on: bool, now: f64) -> FocusChange {
        if on == self.focused {
            return FocusChange::default();
        }
        self.focused = on;
        let mut change = FocusChange {
            releases: vec![],
            secure: Some(SecureInputChanged { on }),
        };
        if on {
            let lock = ModifierSet(self.modifiers.0 & ModifierSet::CAPS_LOCK.0);
            change.releases = self
                .held
                .drain(..)
                .map(|h| KeyEvent {
                    kind: if h.modifier {
                        KeyEventKind::FlagsChanged { is_down: false }
                    } else {
                        KeyEventKind::Up
                    },
                    code: h.code,
                    is_repeat: false,
                    characters: String::new(),
                    modifiers: lock,
                    time: now,
                })
                .collect();
            self.modifiers = lock;
        }
        change
    }

    /// Whether a password field has focus.
    pub fn is_focused(&self) -> bool {
        self.focused
    }

    /// Whether `e` may go on: every event is dropped while focused, and so are the repeats and
    /// key-ups of keys that went down while focused.
    pub fn admit(&mut self, e: &KeyEvent) -> Admit {
        let (down, modifier) = match e.kind {
            KeyEventKind::Down => (true, false),
            KeyEventKind::Up => (false, false),
            KeyEventKind::FlagsChanged { is_down } => (is_down, true),
        };
        // Caps Lock's flags change is a tap either way (`key_mirror.rs`): never held.
        let tap = modifier && e.code == KeyCode::CAPS_LOCK;
        if self.focused {
            match (tap, down) {
                (true, _) => {}
                (false, true) if !self.swallowed.contains(&e.code) => self.swallowed.push(e.code),
                (false, true) => {}
                (false, false) => self.swallowed.retain(|c| *c != e.code),
            }
            return Admit::Drop;
        }
        if self.swallowed.contains(&e.code) {
            if !down {
                self.swallowed.retain(|c| *c != e.code);
            }
            return Admit::Drop;
        }
        match (tap, down) {
            (true, _) => {}
            (false, true) if !self.held.iter().any(|h| h.code == e.code) => self.held.push(Held {
                code: e.code,
                modifier,
            }),
            (false, true) => {}
            (false, false) => self.held.retain(|h| h.code != e.code),
        }
        self.modifiers = e.modifiers;
        Admit::Pass
    }
}
