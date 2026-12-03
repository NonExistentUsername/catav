//! Previews (the contract's "Previews"): one of a feature's Settings scenes played on a cat of
//! its own (`PreviewPlayer`, CatKit's `Behavior/PreviewPlayer.swift`), behind a cat handle.
//!
//! A preview handle takes every live call (`cat`): its drawing, layer ops, look, keyboard, width
//! and switches are a live cat's. Its scene keeps a clock of its own, which starts at 0 and runs
//! the skip at [`catav_preview_start`]; [`catav_step`](crate::catav_step) moves it on by the
//! shell's time since the last step, so the scene goes on from the skipped time as CatKit's live
//! clock does after `skip(_:)`, and a stage hidden for a while comes back one short step on. Its
//! cat senses only the scene's steps: the live inputs are ignored, and its config is the
//! sandbox's, set through the person's options ([`catav_preview_set_options`]).

use crate::cat::{CatavCat, Driver, handle};
use crate::{json, utf8};
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::preview_player::PreviewPlayer;
use catav_core::cat::CatFrame;
use catav_core::keyboard::keyboard_geometry::KeyboardGeometry;
use catav_core::math::{max, min};
use std::ffi::c_char;
use std::ptr;

/// A scene and the shell's clock that drives it.
pub(crate) struct Preview {
    pub(crate) player: PreviewPlayer,
    /// The shell's time at the last step. The shell's clock starts at 0 with its view, as the
    /// scene's does, so the first step moves the scene on by the time since the view was made.
    last: f64,
}

impl Preview {
    /// The longest step the shell's clock gives the scene: CatKit's frame clamp, the longest frame
    /// the animator takes whole.
    const MAX_STEP: f64 = 0.1;

    /// One displayed frame at the shell's `now` (finite): the scene moves on by
    /// `dt = clamp(now − last, 0, 0.1)` and steps there.
    pub(crate) fn step(&mut self, now: f64) -> CatFrame {
        let dt = min(max(now - self.last, 0.0), Self::MAX_STEP);
        self.last = now;
        self.player.step(dt)
    }
}

/// A preview of the scene `preview_id` of the feature `module_id` (the catalog's ids), its cat
/// seeded `PreviewPlayer::SEED` at scene time 0, or NULL for an unknown module or preview, or a
/// setup [`catav_cat_new`](crate::catav_cat_new) would refuse. The setup is a live cat's; its
/// config's settings are the person's options for the sandbox (every other feature off, this one
/// on, the scene's setup on top), and its `mirroringPaused` isn't used. Free it with
/// `catav_cat_free`.
///
/// # Safety
///
/// Each argument is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_preview_new(
    module_id: *const c_char,
    preview_id: *const c_char,
    setup_json: *const c_char,
) -> *mut CatavCat {
    // SAFETY: the caller's contract.
    let (Some(module_id), Some(preview_id), Some(setup_json)) =
        (unsafe { (utf8(module_id), utf8(preview_id), utf8(setup_json)) })
    else {
        return ptr::null_mut();
    };
    let catalog = BehaviorCatalog::standard();
    let Some(module) = catalog
        .modules()
        .iter()
        .find(|m| m.id().name() == module_id)
    else {
        return ptr::null_mut();
    };
    let Some(preview) = module.previews().into_iter().find(|p| p.id == preview_id) else {
        return ptr::null_mut();
    };
    let Some(setup) = json::setup(setup_json, &catalog) else {
        return ptr::null_mut();
    };
    let geometry = KeyboardGeometry::make(setup.layout);
    let player = PreviewPlayer::new(
        preview,
        module.id(),
        setup.config.modules,
        geometry.clone(),
        catalog.clone(),
    );
    let driver = Driver::Preview(Preview { player, last: 0.0 });
    let cat = CatavCat::new(driver, setup.theme, geometry, setup.width, &catalog);
    Box::into_raw(Box::new(cat))
}

/// Runs the scene's skip (Swift's `start()`): its first seconds at once, unshown, the last step
/// drawn. Call once, before the preview is shown. A live cat or NULL: a no-op.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_preview_start(cat: *mut CatavCat) {
    // SAFETY: the caller's contract.
    let Some(cat) = (unsafe { handle(cat) }) else {
        return;
    };
    if let Some(frame) = cat.preview_mut().and_then(|p| p.player.skip()) {
        cat.apply(&frame);
    }
}

/// The person changed an option (`Settings`, as `catav_set_config` takes it): the scene's cat
/// takes it at once, inside the sandbox, and the scene carries on. False, and nothing changed,
/// on bad JSON, a module or option the catalog doesn't have, or a live cat.
///
/// # Safety
///
/// `cat` is NULL or a live handle; `settings_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_preview_set_options(
    cat: *mut CatavCat,
    settings_json: *const c_char,
) -> bool {
    // SAFETY: the caller's contract.
    let Some(preview) = (unsafe { handle(cat) }).and_then(CatavCat::preview_mut) else {
        return false;
    };
    let catalog = preview.player.session().cat().brain.catalog().clone();
    // SAFETY: the caller's contract.
    let Some(options) = unsafe { utf8(settings_json) }.and_then(|j| json::settings(j, &catalog))
    else {
        return false;
    };
    preview.player.set_options(options);
    true
}

/// Whether the scene has shown everything it shows, in order. False for a live cat or NULL.
///
/// # Safety
///
/// `cat` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_preview_is_done(cat: *const CatavCat) -> bool {
    // SAFETY: the caller's contract.
    unsafe { cat.as_ref() }
        .and_then(CatavCat::player)
        .is_some_and(PreviewPlayer::is_done)
}
