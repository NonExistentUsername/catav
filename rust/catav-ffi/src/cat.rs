//! The live cat (the contract's "Live cat"): a `CatSession` stepped on the shell's clock, the
//! `Renderer` drawing each step, and the `LayerDiff` turning each drawing into layer ops.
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
use crate::preview::Preview;
use crate::stimulus;
use crate::{CatavBytes, CatavFrameInfo, CatavKeyEvent, owned_c_string, utf8};
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::preview_player::PreviewPlayer;
use catav_core::cat::CatFrame;
use catav_core::geom::{Point, Rect};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_core::math::min;
use catav_core::session::CatSession;
use catav_draw::fonts::MacFonts;
use catav_draw::layer_ops::LayerDiff;
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::CatTheme;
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

/// The most steps one [`catav_advance`] takes: more is refused rather than run (a portrait is
/// 18).
const MAX_ADVANCE_STEPS: f64 = 10_000.0;
/// Times beyond ±this many seconds are refused like non-finite ones: they would overflow the
/// f32s of the op stream, which Swift refuses whole.
const MAX_SECONDS: f64 = 1e9;
/// A pointer beyond ±this many canvas units (the canvas is 200 x 172) is sent as none.
const MAX_POINTER: f64 = 1e6;
/// The widest view, in points, `catav_set_width` accepts.
const MAX_WIDTH: f64 = 1e6;

fn time_ok(now: f64) -> bool {
    now.is_finite() && now.abs() <= MAX_SECONDS
}

/// What steps the cat.
pub(crate) enum Driver {
    /// The person's cat, on the shell's clock.
    Live(CatSession),
    /// A Settings preview: a scene on a clock of its own, moved on by the shell's.
    Preview(Preview),
}

impl Driver {
    fn session(&self) -> &CatSession {
        match self {
            Driver::Live(session) => session,
            Driver::Preview(preview) => preview.player.session(),
        }
    }

    fn session_mut(&mut self) -> &mut CatSession {
        match self {
            Driver::Live(session) => session,
            Driver::Preview(preview) => preview.player.session_mut(),
        }
    }

    /// The person's cat's session, for the live inputs; `None` for a preview, whose cat senses
    /// only its scene's steps.
    fn live_mut(&mut self) -> Option<&mut CatSession> {
        match self {
            Driver::Live(session) => Some(session),
            Driver::Preview(_) => None,
        }
    }
}

/// A live cat or a preview behind a C handle: its session, renderer, layer diff and the last
/// ops. No `Debug`: the op buffer holds pop-up text.
pub struct CatavCat {
    driver: Driver,
    renderer: Renderer,
    diff: LayerDiff,
    /// The last [`catav_layer_ops`] stream.
    ops: Vec<u8>,
    /// What the last step returned (a refused step returns it again).
    last_info: CatavFrameInfo,
}

impl CatavCat {
    /// A cat stepped by `driver`, whose session has `geometry`, drawn in `theme`, `width` points
    /// wide.
    pub(crate) fn new(
        driver: Driver,
        theme: CatTheme,
        geometry: KeyboardGeometry,
        width: f64,
        catalog: &BehaviorCatalog,
    ) -> CatavCat {
        let mut renderer = Renderer::new(theme, geometry, catalog);
        if let Some(fonts) = mac_fonts() {
            renderer.set_fonts(fonts);
        }
        let mut cat = CatavCat {
            last_info: info(driver.session(), false),
            driver,
            renderer,
            diff: LayerDiff::new(),
            ops: vec![],
        };
        cat.set_width(width);
        cat
    }

    /// The cat's session (for tests and Rust callers): a preview's is its scene's.
    pub fn session(&self) -> &CatSession {
        self.driver.session()
    }

    /// The preview player, if this is a preview (for tests and Rust callers).
    pub fn player(&self) -> Option<&PreviewPlayer> {
        match &self.driver {
            Driver::Live(_) => None,
            Driver::Preview(preview) => Some(&preview.player),
        }
    }

    pub(crate) fn preview_mut(&mut self) -> Option<&mut Preview> {
        match &mut self.driver {
            Driver::Live(_) => None,
            Driver::Preview(preview) => Some(preview),
        }
    }

    /// The cat's renderer (for tests and Rust callers).
    pub fn renderer(&self) -> &Renderer {
        &self.renderer
    }

    /// Draws a frame the session just stepped to.
    pub(crate) fn apply(&mut self, frame: &CatFrame) {
        self.renderer.apply(frame, self.driver.session(), LIVE);
        self.last_info = info(self.driver.session(), frame.output.purring);
    }

    /// `width` points wide; the height follows the canvas.
    fn set_width(&mut self, width: f64) {
        let canvas = CatLayout::standard().canvas;
        let bounds = Rect::new(0.0, 0.0, width, width * canvas.height / canvas.width);
        self.renderer.layout(bounds, BACKING_SCALE);
    }
}

fn info(session: &CatSession, purring: bool) -> CatavFrameInfo {
    let rate = session.frame_rate();
    CatavFrameInfo {
        fps_min: rate.minimum,
        fps_max: rate.maximum,
        fps_preferred: rate.preferred,
        purring,
        now: session.now(),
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
    let session = CatSession::new(geometry.clone(), setup.config, Some(seed), catalog.clone());
    let cat = CatavCat::new(
        Driver::Live(session),
        setup.theme,
        geometry,
        setup.width,
        &catalog,
    );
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
/// time at its last step (`Preview::step`); its pointer isn't sent.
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
    if !time_ok(now) {
        return cat.last_info;
    }
    let frame = match &mut cat.driver {
        Driver::Live(session) => {
            session.set_now(now);
            match pointer {
                1 => session.pointer(None),
                2 if x.abs() <= MAX_POINTER && y.abs() <= MAX_POINTER => {
                    session.pointer(Some(Point::new(x, y)))
                }
                _ => {}
            }
            session.step_to(now)
        }
        Driver::Preview(preview) => preview.step(now),
    };
    cat.apply(&frame);
    cat.last_info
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
    cat.diff.ops(cat.renderer.display_list(), &mut cat.ops);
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
    if !time_ok(now) {
        return;
    }
    let Some(session) = cat.driver.live_mut() else {
        return;
    };
    // SAFETY: the caller's contract.
    let Some(key) = (unsafe { event.key_event(characters, now) }) else {
        return;
    };
    session.set_now(now);
    session.handle(key);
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
    let Some(session) = cat.driver.live_mut() else {
        return false;
    };
    let catalog = session.cat().brain.catalog().clone();
    // SAFETY: the caller's contract.
    let Some(stimulus) = unsafe { utf8(stimulus_json) }.and_then(|j| stimulus::parse(j, &catalog))
    else {
        return false;
    };
    session.set_now(now);
    session.receive(stimulus.as_ref());
    true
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
    let Some(session) = (unsafe { handle(cat) }).and_then(|cat| cat.driver.live_mut()) else {
        return false;
    };
    let catalog = session.cat().brain.catalog().clone();
    // SAFETY: the caller's contract.
    let Some(config) = unsafe { utf8(config_json) }.and_then(|j| json::config(j, &catalog)) else {
        return false;
    };
    session.cat_mut().brain.set_config(config);
    true
}

/// The look: Swift's `CatTheme` JSON. False, and nothing changed, on a missing key or an
/// unknown raw value.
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
    cat.renderer.set_theme(theme);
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
    cat.renderer.set_labels(labels);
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
    let geometry = KeyboardGeometry::make(layout);
    cat.driver
        .session_mut()
        .cat_mut()
        .set_geometry(geometry.clone());
    cat.renderer.set_geometry(geometry);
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
    if let Some(cat) = unsafe { handle(cat) }
        && pt.is_finite()
        && pt > 0.0
        && pt <= MAX_WIDTH
    {
        cat.set_width(pt);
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
        cat.driver.session_mut().set_paused(on);
        if on {
            cat.renderer.clear_popups();
        }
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
        cat.driver.session_mut().show_popups = on;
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
        cat.driver.session_mut().cat_mut().set_reduce_motion(on);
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
    if let Some(session) = unsafe { handle(cat) }.and_then(|cat| cat.driver.live_mut()) {
        session.set_bedtime(on);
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
    if let Some(session) = unsafe { handle(cat) }.and_then(|cat| cat.driver.live_mut()) {
        session.cat_mut().set_anticipating_grab(on);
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
        Some(cat) => owned_c_string(cat.session().cat().brain.mode().name()),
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
    let valid = time_ok(seconds) && fps.is_finite() && seconds > 0.0 && fps > 0.0;
    if !valid || seconds * fps > MAX_ADVANCE_STEPS {
        return;
    }
    let dt = 1.0 / fps;
    let mut remaining = seconds;
    // `CatSession::advance`'s steps, each drawn right after it is taken.
    while remaining > 1e-9 {
        let d = min(dt, remaining);
        let session = cat.driver.session_mut();
        let frame = session.step_to(session.now() + d);
        cat.apply(&frame);
        remaining -= d;
    }
}
