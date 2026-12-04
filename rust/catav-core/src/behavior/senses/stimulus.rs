//! `Behavior/Senses/Stimulus.swift`.

use crate::behavior::activity::Activity;
use crate::geom::Point;
use crate::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use crate::keyboard::key_code::KeyCode;
use crate::platform::Platform;
use std::any::Any;
use std::fmt::Debug;

/// Something the cat senses, sent to `CatBrain::receive`. A small value type that never carries
/// typed text: key codes, flags and enums only. A new sense adds its own stimulus type.
pub trait Stimulus: Any + Send + Sync + Debug {}

impl dyn Stimulus {
    /// The stimulus as a `T`, if it is one (Swift's `as? T`).
    pub fn get<T: Stimulus>(&self) -> Option<&T> {
        (self as &dyn Any).downcast_ref::<T>()
    }
}

/// A key went down, up or changed a modifier. Carries no characters (only the view sees those,
/// for its key pop-up); `types_text` says whether the press typed visible text.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct KeyInput {
    pub kind: KeyEventKind,
    pub code: KeyCode,
    pub is_repeat: bool,
    pub modifiers: ModifierSet,
    /// True for a press that types visible text (letters, digits, punctuation, space).
    pub types_text: bool,
}

impl KeyInput {
    /// Swift's initializer with `isRepeat: false, modifiers: [], typesText: false` defaulted.
    pub fn new(kind: KeyEventKind, code: KeyCode) -> KeyInput {
        KeyInput {
            kind,
            code,
            is_repeat: false,
            modifiers: ModifierSet::EMPTY,
            types_text: false,
        }
    }

    /// `e` without its characters, on the Mac.
    pub fn from_event(e: &KeyEvent) -> KeyInput {
        KeyInput::from_event_on(e, Platform::Mac)
    }

    /// `e` without its characters, whether it typed text read on `platform`
    /// (`KeyEvent::produces_character_on`: AltGr text types on Windows and Linux).
    pub fn from_event_on(e: &KeyEvent, platform: Platform) -> KeyInput {
        KeyInput {
            kind: e.kind,
            code: e.code,
            is_repeat: e.is_repeat,
            modifiers: e.modifiers,
            types_text: e.produces_character_on(platform),
        }
    }

    pub fn is_delete(&self) -> bool {
        self.kind == KeyEventKind::Down
            && (self.code == KeyCode::DELETE || self.code == KeyCode::FORWARD_DELETE)
    }
}

impl Stimulus for KeyInput {}

/// The pointer is at `point` (canvas units), or left the cat's window (`None`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointerMoved {
    pub point: Option<Point>,
    pub over_cat: bool,
}

impl Stimulus for PointerMoved {}

/// The cat started an activity (forced or spontaneous). Sent through `receive` in the tick it
/// starts, so projections can react to the cat's own actions.
#[derive(Clone, PartialEq, Debug)]
pub struct ActivityStarted {
    pub activity: Activity,
}

impl Stimulus for ActivityStarted {}

/// The system's idle times: seconds since any input and since the last keyboard event.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ActivityReport {
    pub since_any_input: f64,
    pub since_keyboard: f64,
}

impl Stimulus for ActivityReport {}

/// Secure Input (a password field) turned on or off. Sent only on a change; the brain starts with it off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SecureInputChanged {
    pub on: bool,
}

impl Stimulus for SecureInputChanged {}

/// Bedtime started or ended. Sent only on a change; the brain starts outside bedtime.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BedtimeChanged {
    pub on: bool,
}

impl Stimulus for BedtimeChanged {}

/// "Nap Now": sleep until a key press or a stroke.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NapRequested;

impl Stimulus for NapRequested {}

/// The modifiers the system says are down; held modifiers not in the set are released (lost key-ups).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ModifiersReported {
    pub modifiers: ModifierSet,
}

impl Stimulus for ModifiersReported {}

/// Drop queued paw commands and release every hold (the view paused or hid).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TransientInputReset;

impl Stimulus for TransientInputReset {}

/// The person picked the cat up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DragBegan;

impl Stimulus for DragBegan {}

/// The person put the cat down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DragEnded;

impl Stimulus for DragEnded {}

/// Play `activity` now (menu, settings preview).
#[derive(Clone, PartialEq, Debug)]
pub struct ActivityRequested {
    pub activity: Activity,
}

impl Stimulus for ActivityRequested {}
