//! `Behavior/Reactions/AttentionBudget.swift`.

use crate::math::min;

/// "Never needy", as code: ambient reactions spend from a small allowance that refills slowly.
/// At most `CAPACITY` in a burst, then one every `REFILL_EVERY` seconds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AttentionBudget {
    tokens: f64,
    last_refill: f64,
}

impl Default for AttentionBudget {
    fn default() -> AttentionBudget {
        AttentionBudget::new()
    }
}

impl AttentionBudget {
    pub const CAPACITY: f64 = 3.0;
    pub const REFILL_EVERY: f64 = 20.0;

    pub fn new() -> AttentionBudget {
        AttentionBudget {
            tokens: Self::CAPACITY,
            last_refill: -f64::INFINITY,
        }
    }

    pub fn tokens(&self) -> f64 {
        self.tokens
    }

    /// Spends one token if there is one; refills for the time since the last call first.
    pub fn spend(&mut self, t: f64) -> bool {
        self.tokens = min(
            Self::CAPACITY,
            self.tokens + (t - self.last_refill) / Self::REFILL_EVERY,
        );
        self.last_refill = t;
        let has_token = self.tokens >= 1.0;
        if !has_token {
            return false;
        }
        self.tokens -= 1.0;
        true
    }
}
