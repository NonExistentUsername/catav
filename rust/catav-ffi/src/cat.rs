//! The live cat (the contract's "Live cat"): `catav-shell`'s `CatDriver` (a `CatSession` stepped
//! on the shell's clock, the `Renderer` drawing each step) behind a C handle, and the
//! `LayerDiff` turning each drawing into layer ops.
//!
//! The stepping contract: each displayed frame is one [`catav_step`] (the clock, the pointer,
//! one session step, then `Renderer::apply`) and then one [`catav_layer_ops`], with nothing in
//! between. Inputs between frames are stamped at the shell's time (`CatSession::set_now`).
//!
//! The same handle holds a Settings preview (`preview`): every call here takes one. A preview's
//! scene keeps a clock of its own, moved on by the shell's at each step, and its cat senses only
//! the scene's steps, so the live inputs (keys, stimuli, the pointer, bedtime, the grab) and a
//! config (its config is the sandbox's) are ignored or refused on it.

use crate::json;
use crate::stimulus;
use crate::{CatavBytes, CatavFrameInfo, CatavKeyEvent, owned_c_string, utf8};
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::preview_player::PreviewPlayer;
use catav_core::geom::Point;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::session::CatSession;
use catav_draw::fonts::MacFonts;
use catav_draw::layer_ops::LayerDiff;
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::CatTheme;
use catav_shell::bounds::time_ok;
use catav_shell::driver::{CatDriver, FrameInfo, Pointer, Source};
use catav_shell::preview::PreviewDriver;
use std::ffi::c_char;
use std::ptr;
use std::sync::{Arc, OnceLock};

/// How the Mac draws: on screen, with text, the Zzz left to Core Animation (its layers are
/// Core Animation's; nothing here rasterizes).
const LIVE: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: true,
};

/// The backing scale handed to `Renderer::layout`, which draws by the width alone; the shell
/// sets each layer's `contentsScale` itself.
const BACKING_SCALE: f64 = 2.0;

/// A live cat or a preview behind a C handle: its driver, layer diff and the last ops. No
/// `Debug`: the op buffer holds pop-up text.
pub struct CatavCat {
    driver: CatDriver,
    diff: LayerDiff,
    /// The last [`catav_layer_ops`] stream.
    ops: Vec<u8>,
}

impl CatavCat {
    /// A cat stepped by `source`, drawn in `theme` with the Mac's options and fonts, `width`
    /// points wide (positive and at most 1e6: the setup JSON checked it).
    pub(crate) fn new(source: Source, theme: CatTheme, width: f64) -> CatavCat {
        let fonts = mac_fonts().map(|f| f as _);
        let mut driver = CatDriver::new(source, theme, LIVE, fonts);
        driver.set_width(width, BACKING_SCALE);
        CatavCat {
            driver,
            diff: LayerDiff::new(),
            ops: vec![],
        }
    }

    /// The cat's session (for tests and Rust callers): a preview's is its scene's.
    pub fn session(&self) -> &CatSession {
        self.driver.session()
    }

    /// The preview player, if this is a preview (for tests and Rust callers).
    pub fn player(&self) -> Option<&PreviewPlayer> {
        self.driver.preview().map(PreviewDriver::player)
    }

    pub(crate) fn driver(&self) -> &CatDriver {
        &self.driver
    }

    pub(crate) fn driver_mut(&mut self) -> &mut CatDriver {
        &mut self.driver
    }

    /// The cat's renderer (for tests and Rust callers).
    pub fn renderer(&self) -> &Renderer {
        self.driver.renderer()
    }
}

impl From<FrameInfo> for CatavFrameInfo {
    fn from(info: FrameInfo) -> CatavFrameInfo {
        CatavFrameInfo {
            fps_min: info.frame_rate.minimum,
            fps_max: info.frame_rate.maximum,
            fps_preferred: info.frame_rate.preferred,
            purring: info.purring,
            now: info.now,
        }
    }
}

/// The Mac's fonts, read once per process (they size the pop-up bubbles); `None` if they can't
/// be read, and the bubbles are square.
fn mac_fonts() -> Option<Arc<MacFonts>> {
    static FONTS: OnceLock<Option<Arc<MacFonts>>> = OnceLock::new();
    FONTS.get_or_init(|| MacFonts::load().map(Arc::new)).clone()
}

/// The handle as a reference, `None` for NULL.
///
/// # Safety
///
/// `cat` is NULL or a live handle from [`catav_cat_new`] or `catav_preview_new`, not used
/// elsewhere meanwhile.
pub(crate) unsafe fn handle<'a>(cat: *mut CatavCat) -> Option<&'a mut CatavCat> {
    // SAFETY: the caller's contract.
    unsafe { cat.as_mut() }
}

// MARK: - Lifetime and clock

/// A live cat at time 0 with `seed` for its random choices, or NULL on bad setup: `{"layout":
/// "ansi"|"iso"|"jis","theme":Theme,"config":Config,"widthPt":number}`.
///
/// # Safety
///
/// `setup_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_cat_new(setup_json: *const c_char, seed: u64) -> *mut CatavCat {
    let catalog = BehaviorCatalog::standard();
    // SAFETY: the caller's contract.
    let Some(setup) = unsafe { utf8(setup_json) }.and_then(|j| json::setup(j, &catalog)) else {
        return ptr::null_mut();
    };
    let geometry = KeyboardGeometry::make(setup.layout);
    let session = CatSession::new(geometry, setup.config, Some(seed), catalog);
    let cat = CatavCat::new(Source::Live(session), setup.theme, setup.width);
    Box::into_raw(Box::new(cat))
}

/// Frees the cat or preview. NULL is a no-op.
///
/// # Safety
///
/// `cat` is NULL or a handle from [`catav_cat_new`] or `catav_preview_new`, not freed before
/// and not used after.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_cat_free(cat: *mut CatavCat) {
    if !cat.is_null() {
        // SAFETY: made by `Box::into_raw` in `catav_cat_new` or `catav_preview_new`, freed once.
        drop(unsafe { Box::from_raw(cat) });
    }
}

/// One displayed frame at `now`: the clock moves there, the pointer is sent (`pointer` 0: not
/// tracked, 1: away, 2: at `x`, `y` in canvas units; anything else, or a coordinate that isn't
/// finite, sends none), the session steps once and the renderer draws the step. A non-finite
/// `now` steps nothing and returns the last info; a NULL handle returns zeros.
///
/// A preview's scene moves on by `clamp(now − last, 0, 0.1)` instead, `last` being the shell's
/// time at its last step (`PreviewDriver::step`); its pointer isn't sent.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_step(
    cat: *mut CatavCat,
    now: f64,
    pointer: u8,
    x: f64,
    y: f64,
) -> CatavFrameInfo {
    // SAFETY: the caller's contract.
    let Some(cat) = (unsafe { handle(cat) }) else {
        return CatavFrameInfo::default();
    };
    let pointer = match pointer {
        1 => Pointer::Away,
        2 => Pointer::At(Point::new(x, y)),
        _ => Pointer::Untracked,
    };
    cat.driver.step(now, pointer).info.into()
}

// MARK: - The layer tree

/// The ops that bring the layer tree from the last call's drawing to the renderer's now
/// (`LayerDiff::ops`); empty when nothing changed. Valid until the next call on `cat`.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_layer_ops(cat: *mut CatavCat) -> CatavBytes {
    // SAFETY: the caller's contract.
    let Some(cat) = (unsafe { handle(cat) }) else {
        return CatavBytes::EMPTY;
    };
    cat.diff.ops(cat.driver.display_list(), &mut cat.ops);
    CatavBytes::of(&cat.ops)
}

/// Forgets the layer tree (`LayerDiff::reset`): the next ops create every layer again, under
/// new handles and with no `Remove`s, for an executor that dropped its layers.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_layer_resync(cat: *mut CatavCat) {
    // SAFETY: the caller's contract.
    if let Some(cat) = unsafe { handle(cat) } {
        cat.diff.reset();
    }
}

// MARK: - Input

/// A key at `now` (`CatSession::handle`). `characters` is what it typed, for the key pop-up:
/// NULL or text that isn't UTF-8 is none. They are copied here only, for the session's
/// pop-up. An unknown `kind` or a non-finite `now` is dropped, as is any key to a preview.
///
/// # Safety
///
/// `cat` is NULL or a live handle; `characters` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_handle_key(
    cat: *mut CatavCat,
    event: CatavKeyEvent,
    characters: *const c_char,
    now: f64,
) {
    // SAFETY: the caller's contract.
    let Some(cat) = (unsafe { handle(cat) }) else {
        return;
    };
    if !time_ok(now) || cat.driver.live().is_none() {
        return;
    }
    // SAFETY: the caller's contract.
    let Some(key) = (unsafe { event.key_event(characters, now) }) else {
        return;
    };
    cat.driver.handle_key(key, now);
}

/// A stimulus at `now`: `{"type":"<name>", …fields}` (the contract's names). False, and
/// nothing sent, for malformed JSON, an unknown name, a non-finite or out-of-range `now` or a preview.
///
/// # Safety
///
/// `cat` is NULL or a live handle; `stimulus_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_receive(
    cat: *mut CatavCat,
    stimulus_json: *const c_char,
    now: f64,
) -> bool {
    // SAFETY: the caller's contract.
    let Some(cat) = (unsafe { handle(cat) }) else {
        return false;
    };
    if !time_ok(now) {
        return false;
    }
    let Some(session) = cat.driver.live() else {
        return false;
    };
    let catalog = session.cat().brain.catalog().clone();
    // SAFETY: the caller's contract.
    let Some(stimulus) = unsafe { utf8(stimulus_json) }.and_then(|j| stimulus::parse(j, &catalog))
    else {
        return false;
    };
    cat.driver.receive(stimulus.as_ref(), now)
}

// MARK: - Configuration

/// The brain's config: `{"settings":Settings,"mirroringPaused":bool,"sleepDelay":number}`
/// (`sleepDelay` may be left out). False, and nothing changed, on bad JSON or a module or
/// option the catalog doesn't have, and on a preview (its config is the sandbox's: set its
/// options with `catav_preview_set_options`).
///
/// # Safety
///
/// `cat` is NULL or a live handle; `config_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_set_config(cat: *mut CatavCat, config_json: *const c_char) -> bool {
    // SAFETY: the caller's contract.
    let Some(cat) = (unsafe { handle(cat) }) else {
        return false;
    };
    let Some(session) = cat.driver.live() else {
        return false;
    };
    let catalog = session.cat().brain.catalog().clone();
    // SAFETY: the caller's contract.
    let Some(config) = unsafe { utf8(config_json) }.and_then(|j| json::config(j, &catalog)) else {
        return false;
    };
    cat.driver.set_config(config)
}

/// The look: a `CatTheme` JSON (`catav_draw::theme`). False, and nothing changed, on a missing key
/// or an unknown raw value.
///
/// # Safety
///
/// `cat` is NULL or a live handle; `theme_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_set_theme(cat: *mut CatavCat, theme_json: *const c_char) -> bool {
    // SAFETY: the caller's contract.
    let Some(cat) = (unsafe { handle(cat) }) else {
        return false;
    };
    // SAFETY: the caller's contract.
    let Some(theme) = unsafe { utf8(theme_json) }.and_then(json::theme) else {
        return false;
    };
    cat.driver.set_theme(theme);
    true
}

/// The key labels of the person's input source, `{"<key code>":"label"}`; keys left out show
/// their symbol or US label.
///
/// # Safety
///
/// `cat` is NULL or a live handle; `labels_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_set_labels(cat: *mut CatavCat, labels_json: *const c_char) -> bool {
    // SAFETY: the caller's contract.
    let Some(cat) = (unsafe { handle(cat) }) else {
        return false;
    };
    // SAFETY: the caller's contract.
    let Some(labels) = unsafe { utf8(labels_json) }.and_then(json::labels) else {
        return false;
    };
    cat.driver.set_labels(labels);
    true
}

/// The keyboard's physical layout, 0 ANSI, 1 ISO, 2 JIS (anything else is ignored): the only
/// place the keyboard changes, so the session's cat and the renderer always agree.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_set_physical_layout(cat: *mut CatavCat, layout: u8) {
    // SAFETY: the caller's contract.
    let Some(cat) = (unsafe { handle(cat) }) else {
        return;
    };
    let layout = match layout {
        0 => PhysicalLayout::Ansi,
        1 => PhysicalLayout::Iso,
        2 => PhysicalLayout::Jis,
        _ => return,
    };
    cat.driver.set_physical_layout(layout);
}

/// The view's width in points (`layout(bounds:scale:)`): key labels fade out on small cats.
/// A width that isn't positive and finite is ignored.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_set_width(cat: *mut CatavCat, pt: f64) {
    // SAFETY: the caller's contract.
    if let Some(cat) = unsafe { handle(cat) } {
        cat.driver.set_width(pt, BACKING_SCALE);
    }
}

// MARK: - Switches

/// Pauses or resumes the cat (hidden, covered, screen asleep). Pausing also drops the
/// renderer's pop-ups: call [`catav_layer_ops`] right after, so their layers and text go in
/// the same main-thread turn.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_set_paused(cat: *mut CatavCat, on: bool) {
    // SAFETY: the caller's contract.
    if let Some(cat) = unsafe { handle(cat) } {
        // The purr's end is the Mac app's to report: it keeps its own last purr.
        let _ = cat.driver.set_paused(on);
    }
}

/// Key pop-ups on or off (off: typed characters aren't kept at all).
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_set_show_popups(cat: *mut CatavCat, on: bool) {
    // SAFETY: the caller's contract.
    if let Some(cat) = unsafe { handle(cat) } {
        cat.driver.set_show_popups(on);
    }
}

/// The system's Reduce Motion.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_set_reduce_motion(cat: *mut CatavCat, on: bool) {
    // SAFETY: the caller's contract.
    if let Some(cat) = unsafe { handle(cat) } {
        cat.driver.set_reduce_motion(on);
    }
}

/// Bedtime began or ended (the brain hears only a change). Ignored by a preview.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_set_bedtime(cat: *mut CatavCat, on: bool) {
    // SAFETY: the caller's contract.
    if let Some(cat) = unsafe { handle(cat) } {
        cat.driver.set_bedtime(on);
    }
}

/// The cat may be picked up (Option held over it): it anticipates the grab. Ignored by a
/// preview.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_set_grabbable(cat: *mut CatavCat, on: bool) {
    // SAFETY: the caller's contract.
    if let Some(cat) = unsafe { handle(cat) } {
        cat.driver.set_grabbable(on);
    }
}

// MARK: - Read-outs and helpers

/// The current mode's name, for the caller to free with `catav_string_free`; NULL for a NULL
/// handle.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_cat_mode(cat: *const CatavCat) -> *mut c_char {
    // SAFETY: the caller's contract.
    match unsafe { cat.as_ref() } {
        Some(cat) => owned_c_string(cat.driver.mode_name()),
        None => ptr::null_mut(),
    }
}

/// `seconds` of the cat's time in steps of `1 / fps`, the last one shorter, each drawn
/// (`advance(by:fps:)` for portraits; a preview's scene time, the shell's clock left as it
/// is). Ignored unless both are positive and finite and it is at most 10 000 steps.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_advance(cat: *mut CatavCat, seconds: f64, fps: f64) {
    // SAFETY: the caller's contract.
    let Some(cat) = (unsafe { handle(cat) }) else {
        return;
    };
    cat.driver.advance(seconds, fps);
}
