//! `Behavior/PreviewPlayer.swift`. Swift's player drives a `CatView` on a manual clock; here the
//! player owns its `Cat` and does the view's part itself: its clock, `skip(_:)`, `advance(by:fps:)`
//! and the per-step order (`beforeStep` fires the due steps, the cat steps, `onFrame` checks what
//! the scene shows). The view-only parts (key pop-ups, rendering, the display link) stay in the
//! shell.

use super::behavior_catalog::BehaviorCatalog;
use super::behavior_preview::{BehaviorPreview, PreviewStep, PreviewStepEvent};
use super::cat_brain::{BrainConfig, BrainOutput};
use super::module::ModuleID;
use super::module_settings::ModuleSettings;
use super::senses::stimulus::{ActivityReport, KeyInput, PointerMoved};
use crate::cat::{Cat, CatFrame};
use crate::keyboard::keyboard_geometry::KeyboardGeometry;
use crate::layout::CatLayout;
use crate::math::{max, min};
use std::cmp::Ordering;
use std::sync::Arc;

/// Plays one `BehaviorPreview` on a cat of its own: a sandbox that runs only the previewed feature,
/// with the person's options for it and the scene's setup on top, and that senses nothing but the
/// scene's scripted steps. Settings shows it live; `catsnap` and the contract test run it on a
/// manual clock.
pub struct PreviewPlayer {
    preview: BehaviorPreview,
    module: ModuleID,
    catalog: Arc<BehaviorCatalog>,
    cat: Cat,
    /// For `is_over_cat` (the view's `CatLayout.standard`).
    layout: CatLayout,
    /// The scene's steps, stable-sorted by time.
    steps: Vec<PreviewStep>,
    /// The next step to fire.
    next: usize,
    /// How many of `preview.shows` have been met, in order.
    reached: usize,
    /// The view's time when the scene started.
    origin: f64,
    /// The view's manual clock: the brain's time.
    time: f64,
    /// The time of the last step (the view's `lastFrame`).
    last_frame: Option<f64>,
}

impl PreviewPlayer {
    /// Every preview's cat makes the same random choices, so what the test checked is what plays.
    pub const SEED: u64 = 7;

    /// Steps between `skip`'s frames: 10 fps, the longest frame the animator takes whole
    /// (`CatView.skipStep`).
    pub(crate) const SKIP_STEP: f64 = 0.1;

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
        let cat = Cat::new(geometry, config, Self::SEED, 0.0, catalog.clone());
        PreviewPlayer {
            preview,
            module,
            catalog,
            cat,
            layout: CatLayout::standard(),
            steps,
            next: 0,
            reached: 0,
            origin: 0.0,
            time: 0.0,
            last_frame: None,
        }
    }

    /// The sandbox config: the person's options, every other switchable feature off, this one on,
    /// then the scene's setup.
    pub fn config(
        preview: &BehaviorPreview,
        module: ModuleID,
        options: &ModuleSettings,
        catalog: &BehaviorCatalog,
    ) -> BrainConfig {
        let mut c = BrainConfig::new();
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

    /// The preview's cat (Swift's `view.brain` and friends).
    pub fn cat(&self) -> &Cat {
        &self.cat
    }

    /// How many of `preview.shows` have been met, in order.
    pub fn reached(&self) -> usize {
        self.reached
    }

    pub fn is_done(&self) -> bool {
        self.reached == self.preview.shows.len()
    }

    /// Seconds since the scene started (the skip included).
    pub fn scene_time(&self) -> f64 {
        self.time - self.origin
    }

    /// Reduce Motion follows the system, as for the desktop cat (Swift's `reduceMotion:`).
    pub fn reduce_motion(&self) -> bool {
        self.cat.reduce_motion()
    }

    pub fn set_reduce_motion(&mut self, on: bool) {
        self.cat.set_reduce_motion(on);
    }

    /// The person changed an option: the cat takes it at once, the scene carries on.
    pub fn set_options(&mut self, options: ModuleSettings) {
        let config = Self::config(&self.preview, self.module, &options, &self.catalog);
        self.cat.brain.set_config(config);
    }

    /// Runs the skip (Swift's `start()`, `CatView.skip(_:)`): `preview.skip` seconds at once, stepped
    /// at 10 fps. Call once, before the scene is shown.
    pub fn skip(&mut self) {
        let seconds = self.preview.skip;
        if seconds > 0.0 {
            // From the brain's own last time, so a seeded cat skips the same way every run.
            let from = self.last_frame.unwrap_or(0.0);
            let n = (seconds / Self::SKIP_STEP - 1e-9).ceil() as i64;
            for i in 1..=n {
                let t = if i == n {
                    from + seconds
                } else {
                    from + (i as f64) * Self::SKIP_STEP
                };
                self.time = t;
                self.step_to(t);
            }
        }
    }

    /// Moves the clock on by `dt` and steps the cat there (one frame of `CatView.advance`).
    pub fn step(&mut self, dt: f64) -> CatFrame {
        self.time += dt;
        let t = self.time;
        self.step_to(t)
    }

    /// `CatView.advance(by:fps:)`: `duration` seconds in frames of `1 / fps`, the last one shorter.
    /// Returns the last frame, if any.
    pub fn advance(&mut self, duration: f64, fps: f64) -> Option<CatFrame> {
        let dt = 1.0 / fps;
        let mut remaining = duration;
        let mut last: Option<CatFrame> = None;
        while remaining > 1e-9 {
            let d = min(dt, remaining);
            last = Some(self.step(d));
            remaining -= d;
        }
        last
    }

    /// `CatView.step(to:)`: fires the steps due at `t`, steps the cat, then checks the targets.
    fn step_to(&mut self, t: f64) -> CatFrame {
        let dt = match self.last_frame {
            Some(last) => min(max(t - last, 0.0), 0.1),
            None => 1.0 / 60.0,
        };
        self.last_frame = Some(t);
        self.fire(t);
        let frame = self.cat.step(dt, t);
        self.check(&frame.output);
        frame
    }

    /// Sends every step due by `t`, at `t` (the view's time).
    fn fire(&mut self, t: f64) {
        while self.next < self.steps.len() && self.steps[self.next].at <= t - self.origin + 1e-9 {
            match &self.steps[self.next].event {
                PreviewStepEvent::Stimulus(s) => self.cat.receive(s.as_ref(), t),
                // The view's keyboard entry point, then the activity the app reports with it.
                PreviewStepEvent::Key(e) => {
                    self.cat.receive(&KeyInput::from_event(e), t);
                    self.cat.receive(
                        &ActivityReport {
                            since_any_input: 0.0,
                            since_keyboard: 0.0,
                        },
                        t,
                    );
                }
                PreviewStepEvent::Pointer(p) => {
                    let over_cat = p.map(|p| self.layout.is_over_cat(p)).unwrap_or(false);
                    self.cat.receive(
                        &PointerMoved {
                            point: *p,
                            over_cat,
                        },
                        t,
                    );
                }
            }
            self.next += 1;
        }
    }

    fn check(&mut self, out: &BrainOutput) {
        while self.reached < self.preview.shows.len()
            && (self.preview.shows[self.reached].is_met)(out)
        {
            self.reached += 1;
        }
    }
}
