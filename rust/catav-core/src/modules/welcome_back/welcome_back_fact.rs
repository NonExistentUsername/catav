//! `Modules/WelcomeBack/WelcomeBackFact.swift`. Only the `WelcomeBack` fact so far (Sleep's
//! `AsleepLifecycle` greets a return as the cat wakes); `MacSlept`, `WelcomeBackProjection` and
//! `WelcomeBackRule` arrive with the module in Task 9.

use crate::behavior::modes::brain_facts::Fact;

/// When the person last came back after the chosen absence, and whether that's been greeted.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct WelcomeBack {
    /// The last input time seen (`None` before the first).
    pub seen_input_at: Option<f64>,
    /// Time the Mac slept since that input (the brain's clock stops while it sleeps).
    pub slept: f64,
    /// The input that ended the last long absence.
    pub returned_at: Option<f64>,
    /// A return noticed as its input arrived, for the next tick.
    pub pending: bool,
    /// True for exactly the tick after a return is noticed.
    pub returned_now: bool,
    /// The return already greeted (by the wake from sleep, or the rule).
    pub greeted_at: Option<f64>,
}

impl Fact for WelcomeBack {
    fn initial() -> WelcomeBack {
        WelcomeBack::default()
    }
}

impl WelcomeBack {
    /// A return to greet as a sleeping cat wakes: one at or after it fell asleep, not yet greeted.
    pub(crate) fn greets_on_waking(&self, asleep_since: f64) -> Option<f64> {
        let r = self.returned_at?;
        if r < asleep_since || self.greeted_at == Some(r) {
            return None;
        }
        Some(r)
    }
}
