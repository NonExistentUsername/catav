//! `Behavior/PreviewPlayer.swift`. As Swift's player drives a `CatView`, this one drives a
//! `CatSession` on its clock: `before_step` fires the scene's due steps, `on_frame` checks what the
//! scene shows.

use super::behavior_catalog::BehaviorCatalog;
use super::behavior_preview::{BehaviorPreview, PreviewStep, PreviewStepEvent, PreviewTarget};
use super::cat_brain::{BrainConfig, BrainOutput};
use super::module::ModuleID;
use super::module_settings::ModuleSettings;
use super::senses::stimulus::ActivityReport;
use crate::cat::{Cat, CatFrame};
use crate::keyboard::keyboard_geometry::KeyboardGeometry;
use crate::session::CatSession;
use std::cmp::Ordering;
use std::sync::Arc;
use std::sync::atomic::{self, AtomicUsize};

/// Plays one `BehaviorPreview` on a cat of its own: a sandbox that runs only the previewed feature,
/// with the person's options for it and the scene's setup on top, and that senses nothing but the
/// scene's scripted steps. Settings shows it live; `catsnap` and the contract test run it on a
/// manual clock.
pub struct PreviewPlayer {
    preview: BehaviorPreview,
    module: ModuleID,
    catalog: Arc<BehaviorCatalog>,
    session: CatSession,
    /// The session's time when the scene started.
    origin: f64,
    /// How many of `preview.shows` have been met, in order (counted by the session's `on_frame`).
    reached: Arc<AtomicUsize>,
}

impl PreviewPlayer {
    /// Every preview's cat makes the same random choices, so what the test checked is what plays.
    pub const SEED: u64 = 7;

    /// A player for `preview` of `module`, its cat started at time 0 (cat time is scene time).
    pub fn new(
        preview: BehaviorPreview,
        module: ModuleID,
        options: ModuleSettings,
        geometry: KeyboardGeometry,
        catalog: Arc<BehaviorCatalog>,
    ) -> PreviewPlayer {
        let mut steps = preview.steps.clone();
        // Swift sorts by `(at, offset)`; a stable sort by `at` is the same order.
        steps.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap_or(Ordering::Equal));
        let config = Self::config(&preview, module, &options, &catalog);
        let mut session = CatSession::new(geometry, config, Some(Self::SEED), catalog.clone());
        let origin = session.now();
        let script = Script {
            steps,
            next: AtomicUsize::new(0),
            origin,
        };
        session.before_step = Some(Arc::new(move |s, t| script.fire(s, t)));
        let reached = Arc::new(AtomicUsize::new(0));
        let shows = preview.shows.clone();
        let counter = reached.clone();
        session.on_frame = Some(Arc::new(move |_, out| check(&shows, &counter, out)));
        PreviewPlayer {
            preview,
            module,
            catalog,
            session,
            origin,
            reached,
        }
    }

    /// The sandbox config: the catalog's platform's (its shortcut modifier), the person's options,
    /// every other switchable feature off, this one on, then the scene's setup.
    pub fn config(
        preview: &BehaviorPreview,
        module: ModuleID,
        options: &ModuleSettings,
        catalog: &BehaviorCatalog,
    ) -> BrainConfig {
        let mut c = BrainConfig::for_platform(catalog.platform());
        c.modules = options.clone();
        for m in catalog.modules() {
            if m.switchable() {
                c.modules.set_on(m.id(), m.id() == module);
            }
        }
        (preview.setup)(&mut c);
        c
    }

    pub fn preview(&self) -> &BehaviorPreview {
        &self.preview
    }

    /// The session the scene plays on (Swift's `view`).
    pub fn session(&self) -> &CatSession {
        &self.session
    }

    /// The session, for what a shell sets on any view (Swift's `view.geometry`, `isPaused`,
    /// `showPopups`). The scene's hooks are the player's: leave `before_step` and `on_frame` be.
    pub fn session_mut(&mut self) -> &mut CatSession {
        &mut self.session
    }

    /// The preview's cat (Swift's `view.brain` and friends).
    pub fn cat(&self) -> &Cat {
        self.session.cat()
    }

    /// How many of `preview.shows` have been met, in order.
    pub fn reached(&self) -> usize {
        self.reached.load(atomic::Ordering::Relaxed)
    }

    pub fn is_done(&self) -> bool {
        self.reached() == self.preview.shows.len()
    }

    /// Seconds since the scene started (the skip included).
    pub fn scene_time(&self) -> f64 {
        self.session.now() - self.origin
    }

    /// Reduce Motion follows the system, as for the desktop cat (Swift's `reduceMotion:`).
    pub fn reduce_motion(&self) -> bool {
        self.session.cat().reduce_motion()
    }

    pub fn set_reduce_motion(&mut self, on: bool) {
        self.session.cat_mut().set_reduce_motion(on);
    }

    /// The person changed an option: the cat takes it at once, the scene carries on.
    pub fn set_options(&mut self, options: ModuleSettings) {
        let config = Self::config(&self.preview, self.module, &options, &self.catalog);
        self.session.cat_mut().brain.set_config(config);
    }

    /// Runs the skip (Swift's `start()`): `preview.skip` seconds at once, stepped at 10 fps. Call
    /// once, before the scene is shown. Returns the frame the skip draws (its last step), if any.
    pub fn skip(&mut self) -> Option<CatFrame> {
        self.session.skip(self.preview.skip)
    }

    /// Moves the clock on by `dt` and steps the cat there (one frame of `CatView.advance`).
    pub fn step(&mut self, dt: f64) -> CatFrame {
        let t = self.session.now() + dt;
        self.session.step_to(t)
    }

    /// `CatView.advance(by:fps:)`: `duration` seconds in frames of `1 / fps`, the last one shorter.
    /// Returns the last frame, if any.
    pub fn advance(&mut self, duration: f64, fps: f64) -> Option<CatFrame> {
        self.session.advance(duration, fps).pop()
    }
}

/// The scene's steps, fired by the session's `before_step`.
struct Script {
    /// Stable-sorted by time.
    steps: Vec<PreviewStep>,
    /// The next step to fire.
    next: AtomicUsize,
    /// The session's time when the scene started.
    origin: f64,
}

impl Script {
    /// Sends every step due by `t`, at the session's time (`fire(until:)`).
    fn fire(&self, session: &mut CatSession, t: f64) {
        let mut next = self.next.load(atomic::Ordering::Relaxed);
        while next < self.steps.len() && self.steps[next].at <= t - self.origin + 1e-9 {
            match &self.steps[next].event {
                PreviewStepEvent::Stimulus(s) => session.receive(s.as_ref()),
                PreviewStepEvent::Key(e) => {
                    session.handle(e.clone());
                    session.receive(&ActivityReport {
                        since_any_input: 0.0,
                        since_keyboard: 0.0,
                    });
                }
                PreviewStepEvent::Pointer(p) => session.pointer(*p),
            }
            next += 1;
        }
        self.next.store(next, atomic::Ordering::Relaxed);
    }
}

/// Counts the targets `out` meets, in order (`check(_:)`).
fn check(shows: &[PreviewTarget], reached: &AtomicUsize, out: &BrainOutput) {
    let mut n = reached.load(atomic::Ordering::Relaxed);
    while n < shows.len() && (shows[n].is_met)(out) {
        n += 1;
    }
    reached.store(n, atomic::Ordering::Relaxed);
}
