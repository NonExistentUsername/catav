//! The break nudge: when it comes after a pause, and what happens when it falls due while the
//! cat is being petted.
//!
//! - `breakGap`: a pause of exactly 120 s between two keys ends the session, so the next key
//!   starts a new one and the nudge comes one "every" after that key, not after the first.
//! - `breakWhilePetted45` and `breakWhilePetted90`: the nudge falls due while the cat is petted
//!   and is skipped today, because petting outranks it, and it does not show afterwards either.
//!   The 45 s petting ends 46 s after the last key, before a 60 s pause counts as a break; the
//!   90 s one ends 91 s after it, after the pause counts. These two traces cannot show that the
//!   nudge fell due, because it is invisible today by design: `breakGap` and
//!   `breakRemindersToggled` (`toggles.rs`) show that the nudge machinery works.
//!
//! The moments step is expected to move `breakWhilePetted45` and `breakRemindersToggled`, and to
//! leave `breakWhilePetted90` as it is.

use super::scenario::{ModuleScenario, Subject, taps_every};
use super::support::events::GoldenScenarios;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::mode::Mode;
use catav_core::keyboard::key_code::KeyCode;

fn reminding_every(seconds: f64) -> BrainConfig {
    let mut config = BrainConfig::new();
    config.set_break_reminder(Some(seconds));
    config
}

pub fn break_gap() -> ModuleScenario {
    let mut config = reminding_every(130.0);
    config.set_sleep_delay(600.0);
    let mut events = taps_every(KeyCode::A, "a", 1.0, 5.0, 2.0);
    events.extend(taps_every(KeyCode::A, "a", 125.0, 250.0, 5.0));
    ModuleScenario::new(290.0, 2.0)
        .with_config(config)
        .with_events(events)
        .showing(vec![
            Subject::Mode(Mode::BREAK_NUDGE),
            Subject::Why("BreakDue"),
        ])
}

/// A key every half second until 20 s, a reminder every 25 s, the petting from 20 s to
/// `petting_ends`, and the trace to `duration`. The cat is petted and never shows the nudge.
fn while_petted(petting_ends: f64, duration: f64) -> ModuleScenario {
    let mut events = taps_every(KeyCode::A, "a", 0.5, 20.0, 0.5);
    events.extend(GoldenScenarios::strokes(20.0, petting_ends));
    ModuleScenario::new(duration, 5.0)
        .with_config(reminding_every(25.0))
        .with_events(events)
        .showing(vec![Subject::Mode(Mode::PETTING)])
        .lacking(vec![Subject::Mode(Mode::BREAK_NUDGE)])
}

pub fn break_while_petted_45() -> ModuleScenario {
    while_petted(65.0, 80.0)
}

pub fn break_while_petted_90() -> ModuleScenario {
    while_petted(110.0, 125.0)
}
