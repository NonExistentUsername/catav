//! Catav's C ABI: the Rust core as the Mac app calls it, declared by the hand-written
//! `include/catav.h` (`tests/header.rs` keeps the two in step). The contract is the phase 3a
//! plan's "Bridge contracts" (`docs/superpowers/plans/2026-12-03-mac-on-rust.md`).
//!
//! - **Handles:** a live cat ([`CatavCat`]) is a pointer the caller frees; it is used from the
//!   main thread only. The instance-free queries (catalog, theme, settings, senses) need none.
//! - **No panics:** the release profile aborts on a panic, so nothing here may panic on any
//!   input. A null handle is a no-op (or returns false, NULL or a zeroed value); malformed JSON,
//!   unknown names and non-finite numbers return false or NULL and change nothing.
//! - **Data:** cold-path values (setup, settings, theme, labels, stimuli) cross as UTF-8 JSON
//!   (`json`, `stimulus`), hot-path ones (keys, pointer, step, layer ops) as C values. No
//!   callbacks cross: the purr is [`CatavFrameInfo::purring`].
//! - **Ownership:** a returned string is the caller's, freed with [`catav_string_free`]; returned
//!   bytes stay valid until the next call on the same handle.
//! - **Privacy:** typed characters are copied only inside [`catav_handle_key`], never logged;
//!   nothing here prints a handle (its op buffer holds pop-up text).
//!
//! The parts: `cat` (the live cat and its calls), `json` (setup, config, settings, theme,
//! labels), `stimulus` (the stimuli by name), and the instance-free queries: `catalog` (the
//! catalog and theme for Settings and the menu), `settings` (the settings store and bedtime) and
//! `senses` (what the sensors ask).

mod cat;
mod catalog;
mod json;
mod senses;
mod settings;
mod stimulus;

pub use cat::*;
pub use catalog::*;
pub use senses::*;
pub use settings::*;

use catav_core::input::key_event::{KeyEventKind, ModifierSet};
use catav_core::keyboard::demo_keys::DemoKeys;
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
