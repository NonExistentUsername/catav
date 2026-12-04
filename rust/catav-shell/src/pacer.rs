//! Frame pacing (`MacShell/View/CatView.swift` `adjustFrameRate` and `handle`): each mode asks
//! for a frame rate (`FrameRatePreference`); the shell runs its clock at it, changes it only
//! when the mode's changes, and wakes it at once for the first key after a nap.
//!
//! The Mac hands the whole range to its display link, which runs at the preferred rate
//! ([`Policy::Mac`]). The desktop has no display link: it schedules its own timer at the user's
//! rates (2026-12-04), idle 20, typing 30, asleep 10 fps, each clamped into the mode's range
//! ([`Policy::Desktop`]).

use catav_core::behavior::modes::strategies::FrameRatePreference;

/// How a shell turns a mode's frame-rate preference into its clock's rate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Policy {
    /// The preference's preferred rate (the display link's choice).
    Mac,
    /// The desktop's rates: [`ASLEEP_FPS`] for `SLEEPING`, [`TYPING_FPS`] for `ACTIVE`
    /// (typing, covering the eyes, being dragged), [`IDLE_FPS`] for any other preference, each
    /// clamped into the preference's `[minimum, maximum]`.
    Desktop,
}

/// The desktop's rate while idle (CALM and any range that isn't SLEEPING or ACTIVE).
pub const IDLE_FPS: f32 = 20.0;
/// The desktop's rate while typing (ACTIVE).
pub const TYPING_FPS: f32 = 30.0;
/// The desktop's rate while asleep (SLEEPING).
pub const ASLEEP_FPS: f32 = 10.0;

/// The display link's range before the first frame (`CatView.viewDidMoveToWindow`).
pub const START: FrameRatePreference = FrameRatePreference::new(15.0, 60.0, 60.0);
/// The range a key raises a napping clock to (`CatView.handle`).
pub const WAKE: FrameRatePreference = FrameRatePreference::new(30.0, 60.0, 60.0);

/// The rate the clock runs at, and the rule for changing it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FramePacer {
    policy: Policy,
    current: FrameRatePreference,
    paused: bool,
}

impl FramePacer {
    /// A pacer at the display link's starting range ([`START`]).
    pub fn new(policy: Policy) -> FramePacer {
        FramePacer {
            policy,
            current: START,
            paused: false,
        }
    }

    /// The rate `policy` runs `pref` at, in frames per second.
    pub fn target_fps(pref: &FrameRatePreference, policy: &Policy) -> f32 {
        match policy {
            Policy::Mac => pref.preferred,
            Policy::Desktop => {
                let rate = if *pref == FrameRatePreference::SLEEPING {
                    ASLEEP_FPS
                } else if *pref == FrameRatePreference::ACTIVE {
                    TYPING_FPS
                } else {
                    IDLE_FPS
                };
                clamp(rate, pref.minimum, pref.maximum)
            }
        }
    }

    /// The range the clock runs at now.
    pub fn current(&self) -> FrameRatePreference {
        self.current
    }

    /// The rate the clock runs at now.
    pub fn fps(&self) -> f32 {
        FramePacer::target_fps(&self.current, &self.policy)
    }

    pub fn policy(&self) -> Policy {
        self.policy
    }

    /// After a step: the mode's range (`FrameInfo::frame_rate`). The new rate if the range
    /// changed (re-arm the timer, hand it to the link); `None` if it didn't.
    pub fn on_frame(&mut self, pref: FrameRatePreference) -> Option<f32> {
        if pref == self.current {
            return None;
        }
        self.current = pref;
        Some(self.fps())
    }

    /// A key came: if the clock naps (its range's maximum is under 60) and isn't paused, it
    /// runs at [`WAKE`] at once, so the first key after a nap doesn't wait for a slow frame. The
    /// new rate if it changed; the next frame's mode takes over again.
    pub fn on_key(&mut self) -> Option<f32> {
        if self.paused || self.current.maximum >= 60.0 {
            return None;
        }
        self.current = WAKE;
        Some(self.fps())
    }

    /// Paused (hidden, covered, screen asleep): no frames, and a key doesn't wake the clock.
    pub fn set_paused(&mut self, on: bool) {
        self.paused = on;
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }
}

/// `x` within `[lo, hi]`, `lo` winning if they cross (`f32::clamp` is banned: Swift's order).
fn clamp(x: f32, lo: f32, hi: f32) -> f32 {
    let x = if x > hi { hi } else { x };
    if x < lo { lo } else { x }
}
