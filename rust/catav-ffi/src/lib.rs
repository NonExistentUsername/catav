//! Catav's C ABI: the Rust core as the Mac app calls it, declared by the hand-written
//! `include/catav.h` (`tests/header.rs` keeps the two in step). The rules below hold for
//! every function: who owns a handle, which thread uses it, and how bad input is answered.
//!
//! - **Handles:** a live cat or a Settings preview ([`CatavCat`]) and a stats book
//!   ([`CatavStats`]) are pointers the caller frees; each is used from one thread at a time (a
//!   cat from the main thread). The instance-free queries (catalog, theme, settings, senses,
//!   placement) need none.
//! - **No panics:** the release profile aborts on a panic, so nothing here may panic on any
//!   input. A null handle is a no-op (or returns false, NULL or a zeroed value); malformed JSON,
//!   unknown names and non-finite numbers return false or NULL and change nothing.
//! - **Data:** cold-path values (setup, settings, theme, labels, stimuli, stats, placement) cross
//!   as UTF-8 JSON (`json`, `stimulus`), hot-path ones (keys, pointer, step, layer ops) as C
//!   values. No callbacks cross: the purr is [`CatavFrameInfo::purring`].
//! - **Ownership:** a returned string is the caller's, freed with [`catav_string_free`]; returned
//!   bytes stay valid until the next call on the same handle.
//! - **Privacy:** typed characters are copied only inside [`catav_handle_key`] and
//!   [`catav_stats_record_key`], never logged; nothing here prints a handle (its op buffer holds
//!   pop-up text).
//!
//! The parts: `cat` (the live cat and its calls), `preview` (a feature's Settings scene behind
//! the same handle), `json` (setup, config, settings, theme,
//! labels), `stimulus` (the stimuli by name), `stats` (the typing statistics and speed), and the
//! instance-free queries: `catalog` (the catalog and theme for Settings and the menu), `settings`
//! (the settings store and bedtime), `keyboard` (the keys and US labels for keycap
//! labelling), `senses` (what the sensors ask) and `placement` (where the window goes).
//!
//! The logic behind them (the live driver and previews, the input bounds, settings checked
//! against the catalog, the stats tracker, what the senses want) is `catav-shell`'s, which the
//! Windows and Linux app shares: this crate marshals C and JSON over it, and keeps what only the
//! Mac needs (the layer diff and op buffer, Core Animation's render options, the C types, the
//! UserDefaults snapshot diff, the placement JSON).

mod cat;
mod catalog;
mod json;
mod keyboard;
mod placement;
mod preview;
mod senses;
mod settings;
mod stats;
mod stimulus;

pub use cat::*;
pub use catalog::*;
pub use keyboard::*;
pub use placement::*;
pub use preview::*;
pub use senses::*;
pub use settings::*;
pub use stats::*;

use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::key_code::KeyCode;
use std::ffi::{CStr, CString, c_char};
use std::ptr;

/// Bytes a handle owns, valid until the next call on it. `len` 0: none, and `ptr` is NULL.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CatavBytes {
    pub ptr: *const u8,
    pub len: usize,
}

impl CatavBytes {
    const EMPTY: CatavBytes = CatavBytes {
        ptr: ptr::null(),
        len: 0,
    };

    fn of(bytes: &[u8]) -> CatavBytes {
        if bytes.is_empty() {
            return CatavBytes::EMPTY;
        }
        CatavBytes {
            ptr: bytes.as_ptr(),
            len: bytes.len(),
        }
    }
}

/// A keyboard event without its characters: `kind` 0 down, 1 up, 2 flagsChanged (`flags_down`:
/// the modifier went down); `modifiers` are `ModifierSet`'s bits.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CatavKeyEvent {
    pub kind: u8,
    pub flags_down: bool,
    pub code: u16,
    pub is_repeat: bool,
    pub modifiers: u8,
}

impl CatavKeyEvent {
    /// The event's kind, if it is one.
    fn event_kind(&self) -> Option<KeyEventKind> {
        match self.kind {
            0 => Some(KeyEventKind::Down),
            1 => Some(KeyEventKind::Up),
            2 => Some(KeyEventKind::FlagsChanged {
                is_down: self.flags_down,
            }),
            _ => None,
        }
    }

    fn modifier_set(&self) -> ModifierSet {
        modifier_set(self.modifiers)
    }

    /// The core's event at `time`, with `characters` copied in (none if NULL or not UTF-8); `None`
    /// if `kind` isn't one. The caller drops it within the call: typed text isn't kept.
    ///
    /// # Safety
    ///
    /// `characters` is NULL or a NUL-terminated string.
    unsafe fn key_event(&self, characters: *const c_char, time: f64) -> Option<KeyEvent> {
        Some(KeyEvent {
            kind: self.event_kind()?,
            code: KeyCode(self.code),
            is_repeat: self.is_repeat,
            // SAFETY: the caller's contract.
            characters: unsafe { utf8(characters) }.unwrap_or_default().to_string(),
            modifiers: self.modifier_set(),
            time,
        })
    }
}

/// `bits` as a `ModifierSet`, without the bits it doesn't define (shift, control, option,
/// command, function and caps lock are the six low ones).
fn modifier_set(bits: u8) -> ModifierSet {
    ModifierSet(bits & 0x3F)
}

/// After a step: the current mode's frame rate (`FrameRatePreference`, for the display link),
/// whether the cat purrs, and the session's time.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct CatavFrameInfo {
    pub fps_min: f32,
    pub fps_max: f32,
    pub fps_preferred: f32,
    pub purring: bool,
    pub now: f64,
}

/// The UTF-8 text at `p`: `None` for NULL or text that isn't UTF-8.
///
/// # Safety
///
/// `p` is NULL or a NUL-terminated string that outlives `'a`.
unsafe fn utf8<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() {
        return None;
    }
    // SAFETY: not NULL, and NUL-terminated by the caller's contract.
    unsafe { CStr::from_ptr(p) }.to_str().ok()
}

/// `s` as a string the caller owns (freed with [`catav_string_free`]); NULL if it holds a NUL.
fn owned_c_string(s: &str) -> *mut c_char {
    CString::new(s).map_or(ptr::null_mut(), CString::into_raw)
}

/// The US key code demo typing presses for `scalar` (`DemoKeys`), or −1: none, or not a
/// Unicode scalar value.
#[unsafe(no_mangle)]
pub extern "C" fn catav_demo_key_code(scalar: u32) -> i32 {
    char::from_u32(scalar)
        .and_then(DemoKeys::code)
        .map_or(-1, |code| i32::from(code.0))
}

/// Frees a string this library returned. NULL is a no-op.
///
/// # Safety
///
/// `s` is NULL or a string returned by this library, not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_string_free(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: made by `CString::into_raw` (`owned_c_string`), freed once by the caller.
        drop(unsafe { CString::from_raw(s) });
    }
}
