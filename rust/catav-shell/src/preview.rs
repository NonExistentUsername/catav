//! A Settings preview (moved from `catav-ffi`'s `preview.rs`): one of a feature's scenes played
//! on a cat of its own (`PreviewPlayer`, CatKit's `Behavior/PreviewPlayer.swift`).
//!
//! Its scene keeps a clock of its own, which starts at 0 and runs the skip at
//! [`PreviewDriver::start`]; [`PreviewDriver::step`] moves it on by the shell's time since the
//! last step, so the scene goes on from the skipped time as CatKit's live clock does after
//! `skip(_:)`, and a stage hidden for a while comes back one short step on. Its cat senses only
//! the scene's steps: a [`CatDriver`](crate::driver::CatDriver) holding it ignores the live
//! inputs, and its config is the sandbox's, set through the person's options
//! ([`PreviewDriver::set_options`]).

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::preview_player::PreviewPlayer;
use catav_core::cat::CatFrame;
use catav_core::keyboard::keyboard_geometry::KeyboardGeometry;
use catav_core::math::{max, min};
use std::sync::Arc;

/// A scene and the shell's clock that drives it.
pub struct PreviewDriver {
    player: PreviewPlayer,
    /// The shell's time at the last step. The shell's clock starts at 0 with its view, as the
    /// scene's does, so the first step moves the scene on by the time since the view was made.
    last: f64,
}

impl PreviewDriver {
    /// The longest step the shell's clock gives the scene: CatKit's frame clamp, the longest frame
    /// the animator takes whole.
    pub const MAX_STEP: f64 = 0.1;

    /// The scene `preview_id` of the feature `module_id` (the catalog's ids), its cat seeded
    /// `PreviewPlayer::SEED` at scene time 0 on `geometry`; `None` for an unknown module or
    /// preview, and for a feature the catalog's computer can't serve (it would read as off in
    /// its own scene). `options` are the person's, for the sandbox (every other feature off,
    /// this one on, the scene's setup on top).
    pub fn new(
        module_id: &str,
        preview_id: &str,
        options: ModuleSettings,
        geometry: KeyboardGeometry,
        catalog: Arc<BehaviorCatalog>,
    ) -> Option<PreviewDriver> {
        let module = catalog
            .modules()
            .iter()
            .find(|m| m.id().name() == module_id)?;
        if !catalog.availability().is_available(module.id()) {
            return None;
        }
        let preview = module
            .previews_on(catalog.platform())
            .into_iter()
            .find(|p| p.id == preview_id)?;
        let player = PreviewPlayer::new(preview, module.id(), options, geometry, catalog.clone());
        Some(PreviewDriver { player, last: 0.0 })
    }

    /// Runs the scene's skip (Swift's `start()`): its first seconds at once, unshown; the last
    /// step's frame, for the caller to draw. Call once, before the preview is shown.
    pub fn start(&mut self) -> Option<CatFrame> {
        self.player.skip()
    }

    /// One displayed frame at the shell's `now` (finite): the scene moves on by
    /// `dt = clamp(now − last, 0, 0.1)` and steps there.
    pub fn step(&mut self, now: f64) -> CatFrame {
        let dt = min(max(now - self.last, 0.0), Self::MAX_STEP);
        self.last = now;
        self.player.step(dt)
    }

    /// The person changed an option: the scene's cat takes it at once, inside the sandbox, and
    /// the scene carries on.
    pub fn set_options(&mut self, options: ModuleSettings) {
        self.player.set_options(options);
    }

    /// Whether the scene has shown everything it shows, in order.
    pub fn is_done(&self) -> bool {
        self.player.is_done()
    }

    pub fn player(&self) -> &PreviewPlayer {
        &self.player
    }

    /// The scene's player, for the driver (its session).
    pub(crate) fn player_mut(&mut self) -> &mut PreviewPlayer {
        &mut self.player
    }
}
