//! `View/CatView.swift`'s logic: the view's clock (`advance(by:fps:)`, `skip(_:)`, `step(to:)`),
//! its keyboard entry point with the paused and mirroring-paused rules and the key pop-up text, the
//! pointer, bedtime, the mode's frame rate and status text, and the hooks. The drawing half (the
//! layer host, the renderer, the display link, `snapshot`) belongs to the shells and `catav-draw`,
//! which draw each frame this returns. `DemoKeys` is `keyboard/demo_keys.rs`. Demo typing
//! (`demoText`, timed by the system's random numbers) and a live view's pointer polling are the Mac
//! shell's (phase 3).
//!
//! The session keeps one clock, started at 0: Swift's manual clock. `advance` and `skip` run it;
//! `step_to` is the display link's tick, and moves it to the shell's time; `set_now` moves it there
//! between ticks, so inputs carry the shell's time.

use crate::behavior::behavior_catalog::BehaviorCatalog;
use crate::behavior::cat_brain::{BrainConfig, BrainOutput};
use crate::behavior::decision::Decision;
use crate::behavior::modes::mode_traits::StatusText;
use crate::behavior::modes::strategies::FrameRatePreference;
use crate::behavior::senses::stimulus::{
    ActivityReport, BedtimeChanged, KeyInput, PointerMoved, Stimulus, TransientInputReset,
};
use crate::cat::{Cat, CatFrame};
use crate::geom::Point;
use crate::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use crate::keyboard::key_code::{KeyCode, KeyRole};
use crate::keyboard::keyboard_geometry::KeyboardGeometry;
use crate::layout::CatLayout;
use crate::math::{max, min};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// Typed text over a key: waiting for a paw to land there (`at` is the key-down), then a pop-up on
/// show (`at` is when it popped, `CatRenderer.pop(_:over:)`). This is the only typed text the core
/// holds; `Debug` never prints it.
#[derive(Clone, PartialEq)]
pub struct Popup {
    pub code: KeyCode,
    pub text: String,
    pub at: f64,
}

impl fmt::Debug for Popup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Popup")
            .field("code", &self.code)
            .field("text", &format_args!("<redacted>"))
            .field("at", &self.at)
            .finish()
    }
}

/// `beforeStep`: called at the start of every step with its time, before the cat moves. It gets the
/// session, to send what is due then (previews fire their steps here).
pub type BeforeStep = Arc<dyn Fn(&mut CatSession, f64) + Send + Sync>;
/// `onFrame`: called after every step with its time and what the brain decided.
pub type OnFrame = Arc<dyn Fn(f64, &BrainOutput) + Send + Sync>;
/// `onDecision`: each decision of a step, with its time (while the cat is tracing).
pub type OnDecision = Arc<dyn Fn(f64, &Decision) + Send + Sync>;
/// `onPurrChanged`: the purr started or stopped.
pub type OnPurrChanged = Arc<dyn Fn(bool) + Send + Sync>;

/// The living cat without its drawing: a `Cat` on a clock, with what `CatView` adds around it.
pub struct CatSession {
    cat: Cat,
    /// For the pointer's `over_cat`.
    cat_layout: CatLayout,
    /// The clock: the brain's time (Swift's `manualTime`).
    manual_time: f64,
    last_frame: Option<f64>,
    /// Text to show when a paw lands on a key, by the key the cat has, kept for at most `POPUP_TTL`
    /// seconds (`popupText`).
    popup_text: BTreeMap<KeyCode, Popup>,
    /// The pop-ups on show, oldest first, each for `POPUP_LIFETIME` seconds.
    popups: Vec<Popup>,
    last_purring: bool,
    bedtime: bool,
    is_paused: bool,
    /// When false a paw landing on a key pops nothing (the person turned key pop-ups off).
    pub show_popups: bool,
    pub before_step: Option<BeforeStep>,
    pub on_frame: Option<OnFrame>,
    pub on_decision: Option<OnDecision>,
    pub on_purr_changed: Option<OnPurrChanged>,
}

impl CatSession {
    /// How long typed text waits for a paw to land on its key (`CatView.popupTTL`).
    const POPUP_TTL: f64 = 0.3;
    /// How long a pop-up shows (`CatRenderer.pop`'s 0.77 s animation).
    pub const POPUP_LIFETIME: f64 = 0.77;
    /// Steps between `skip`'s frames: 10 fps, the longest frame the animator takes whole.
    const SKIP_STEP: f64 = 0.1;

    /// `seed` fixes the cat's random choices; `None` picks 42, as for a manual `CatView`. The clock
    /// starts at 0.
    pub fn new(
        geometry: KeyboardGeometry,
        config: BrainConfig,
        seed: Option<u64>,
        catalog: Arc<BehaviorCatalog>,
    ) -> CatSession {
        let seed = seed.unwrap_or(42);
        CatSession {
            cat: Cat::new(geometry, config, seed, 0.0, catalog),
            cat_layout: CatLayout::standard(),
            manual_time: 0.0,
            last_frame: None,
            popup_text: BTreeMap::new(),
            popups: vec![],
            last_purring: false,
            bedtime: false,
            is_paused: false,
            show_popups: true,
            before_step: None,
            on_frame: None,
            on_decision: None,
            on_purr_changed: None,
        }
    }

    pub fn cat(&self) -> &Cat {
        &self.cat
    }

    /// The cat, for its config, geometry, Reduce Motion, tracing and grab (the view's pass-throughs).
    pub fn cat_mut(&mut self) -> &mut Cat {
        &mut self.cat
    }

    /// The session's time: the brain's clock (`currentTime`).
    pub fn now(&self) -> f64 {
        self.manual_time
    }

    /// A live shell's clock: inputs between steps are stamped at the shell's time
    /// (`CatView.currentTime` on a live clock), so the shell moves the clock to it before each
    /// input. The next `step_to` still measures its step from the last one. A non-finite `t` is
    /// ignored.
    pub fn set_now(&mut self, t: f64) {
        if t.is_finite() {
            self.manual_time = t;
        }
    }

    /// The pop-ups on show, oldest first.
    pub fn popups(&self) -> &[Popup] {
        &self.popups
    }

    /// The current mode's frame rate (`adjustFrameRate(for:)`'s lookup).
    pub fn frame_rate(&self) -> FrameRatePreference {
        let brain = &self.cat.brain;
        brain
            .catalog()
            .modes()
            .resolved(brain.mode())
            .get::<FrameRatePreference>()
    }

    /// What the cat is doing, in words (the menu bar's `Mode.statusText`).
    pub fn status_text(&self) -> &'static str {
        let brain = &self.cat.brain;
        brain
            .catalog()
            .modes()
            .resolved(brain.mode())
            .get::<StatusText>()
            .text
    }

    // MARK: - Inputs

    /// Sends what the cat senses to its brain, at the session's time. Unlike `handle`, it doesn't
    /// apply the paused rule, so keys go through `handle`, not here as `KeyInput`.
    pub fn receive(&mut self, stimulus: &dyn Stimulus) {
        let now = self.now();
        self.cat.receive(stimulus, now);
    }

    /// The keyboard entry point: the characters stay here, for the key pop-up (and only while
    /// `show_popups` is on); the brain gets a `KeyInput` without them.
    pub fn handle(&mut self, e: KeyEvent) {
        if self.is_paused {
            self.receive(&ActivityReport {
                since_any_input: 0.0,
                since_keyboard: 0.0,
            });
            return;
        }
        // With pop-ups off the characters are not kept at all (Swift kept them for 0.3 s
        // regardless): nothing needs them, and password-field detection is best effort.
        if self.show_popups
            && !self.cat.brain.config().mirroring_paused
            && (e.kind == KeyEventKind::Down
                || e.kind == KeyEventKind::FlagsChanged { is_down: true })
        {
            let canonical = self.cat.geometry().cap(e.code).map_or(e.code, |c| c.code);
            match self.popup_label(&e) {
                Some(text) => {
                    let at = self.now();
                    self.popup_text.insert(
                        canonical,
                        Popup {
                            code: canonical,
                            text,
                            at,
                        },
                    );
                }
                None => {
                    self.popup_text.remove(&canonical);
                }
            }
        }
        let platform = self.cat.brain.catalog().platform();
        self.receive(&KeyInput::from_event_on(&e, platform));
    }

    /// A pointer position in canvas units, or `None` when it left (`pointer(canvas:)`).
    pub fn pointer(&mut self, canvas: Option<Point>) {
        let over_cat = canvas.is_some_and(|p| self.cat_layout.is_over_cat(p));
        self.receive(&PointerMoved {
            point: canvas,
            over_cat,
        });
    }

    /// Bedtime began or ended; the brain hears only a change.
    pub fn set_bedtime(&mut self, on: bool) {
        if on != self.bedtime {
            self.bedtime = on;
            self.receive(&BedtimeChanged { on });
        }
    }

    /// While paused (hidden, covered, screen asleep) keys only count as activity: nothing is queued
    /// and no characters are kept, so nothing typed meanwhile is replayed later.
    pub fn set_paused(&mut self, on: bool) {
        let was = self.is_paused;
        self.is_paused = on;
        if on && !was {
            self.popup_text.clear();
            // No frames come while paused to end the pop-ups on show.
            self.popups.clear();
            self.receive(&TransientInputReset);
        }
    }

    // MARK: - Clock

    /// `advance(by:fps:)`: `by` seconds in steps of `1 / fps`, the last one shorter, each drawn.
    ///
    /// The frames are for tests and traces: every step has run by the time they return, so the
    /// session's clock and pop-ups are the batch's end. To draw, step once per displayed frame
    /// (`step_to`, or `advance` over exactly one frame) and call `Renderer::apply` right after
    /// that step: `apply` reads the session's clock and pop-ups live.
    pub fn advance(&mut self, by: f64, fps: f64) -> Vec<CatFrame> {
        let dt = 1.0 / fps;
        let mut remaining = by;
        let mut frames: Vec<CatFrame> = vec![];
        while remaining > 1e-9 {
            let d = min(dt, remaining);
            self.manual_time += d;
            let t = self.manual_time;
            frames.push(self.step(t, true));
            remaining -= d;
        }
        frames
    }

    /// `skip(_:)`: runs `seconds` of the cat's time at once, unshown. The cat is stepped at 10 fps
    /// (hooks included) and only the last step is drawn; it is returned. Nothing runs for a time
    /// that isn't positive and finite.
    pub fn skip(&mut self, seconds: f64) -> Option<CatFrame> {
        // Swift's `guard seconds > 0`, and no endless skip.
        if !seconds.is_finite() || seconds <= 0.0 {
            return None;
        }
        // From the brain's own last time, so a seeded cat skips the same way every run.
        let from = self.last_frame.unwrap_or(0.0);
        let n = (seconds / Self::SKIP_STEP - 1e-9).ceil() as i64;
        let mut last: Option<CatFrame> = None;
        for i in 1..=n {
            let t = if i == n {
                from + seconds
            } else {
                from + (i as f64) * Self::SKIP_STEP
            };
            self.manual_time = t;
            let frame = self.step(t, i == n);
            if i == n {
                last = Some(frame);
            }
        }
        last
    }

    /// The display link's tick (`frameTick`, `step(to:)`): moves the clock to `t` and draws a step
    /// there.
    pub fn step_to(&mut self, t: f64) -> CatFrame {
        self.manual_time = t;
        self.step(t, true)
    }

    /// Moves the cat to `t`; with `render` false (a skip) the frame isn't shown, so the pop-ups stay
    /// as they were.
    fn step(&mut self, t: f64, render: bool) -> CatFrame {
        let dt = match self.last_frame {
            Some(last) => min(max(t - last, 0.0), 0.1),
            None => 1.0 / 60.0,
        };
        self.last_frame = Some(t);
        if let Some(hook) = self.before_step.clone() {
            hook(self, t);
        }

        let frame = self.cat.step(dt, t);
        let out = &frame.output;
        if let Some(hook) = &self.on_decision {
            for decision in &out.decisions {
                hook(t, decision);
            }
        }
        if let Some(hook) = &self.on_frame {
            hook(t, out);
        }
        if out.purring != self.last_purring {
            self.last_purring = out.purring;
            if let Some(hook) = &self.on_purr_changed {
                hook(out.purring);
            }
        }
        if render {
            self.render_popups(t, &frame.landed_keys);
        }
        frame
    }

    /// A drawn step's pop-ups: a paw landing on a key with fresh text pops it; text and pop-ups past
    /// their time are dropped.
    fn render_popups(&mut self, t: f64, landed_keys: &[KeyCode]) {
        for code in landed_keys {
            if let Some(entry) = self.popup_text.remove(code)
                && self.show_popups
                && t - entry.at <= Self::POPUP_TTL
            {
                self.popups.push(Popup { at: t, ..entry });
            }
        }
        self.popup_text.retain(|_, e| t - e.at <= Self::POPUP_TTL);
        self.popups.retain(|p| t - p.at < Self::POPUP_LIFETIME);
    }

    /// The pop-up's text for a key-down: what it typed (trimmed, at most 2 characters), else the
    /// key's symbol, else "esc"; nothing for a character key whose typing is hidden. What types
    /// is read on the catalog's platform: on Windows and Linux, AltGr text pops up too.
    fn popup_label(&self, e: &KeyEvent) -> Option<String> {
        if e.produces_character_on(self.cat.brain.catalog().platform()) {
            let s = e.characters.trim();
            return if s.is_empty() {
                None
            } else {
                Some(s.chars().take(2).collect())
            };
        }
        let cap = self.cat.geometry().cap(e.code);
        if let Some(cap) = cap
            && cap.role == KeyRole::Character
            && !e.characters.is_empty()
            && !e.modifiers.contains(ModifierSet::COMMAND)
            && !e.modifiers.contains(ModifierSet::CONTROL)
        {
            return None;
        }
        if let Some(symbol) = cap.and_then(|c| c.symbol) {
            return Some(symbol.to_string());
        }
        if e.code == KeyCode::ESCAPE {
            return Some("esc".to_string());
        }
        None
    }
}

/// Typed text is printed as `<redacted>` (in `Popup`'s `Debug`).
impl fmt::Debug for CatSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CatSession")
            .field("now", &self.now())
            .field("last_frame", &self.last_frame)
            .field("mode", &self.cat.brain.mode())
            .field("popup_text", &self.popup_text)
            .field("popups", &self.popups)
            .field("bedtime", &self.bedtime)
            .field("is_paused", &self.is_paused)
            .field("show_popups", &self.show_popups)
            .finish_non_exhaustive()
    }
}
