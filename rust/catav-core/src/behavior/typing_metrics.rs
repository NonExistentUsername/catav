//! `Behavior/TypingMetrics.swift`.

use super::senses::stimulus::KeyInput;
use crate::math::{max, min};

/// Rolling typing speed and typing "moods" (in the zone, delete spree). Keeps only timestamps.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct TypingMetrics {
    char_times: Vec<f64>,
    delete_times: Vec<f64>,
    zone: bool,
    above_since: Option<f64>,
    spree_fired: bool,
}

impl TypingMetrics {
    pub const WINDOW: f64 = 60.0;
    pub const MAX_COUNTED_GAP: f64 = 2.0;
    pub const ZONE_ENTER: f64 = 70.0;
    pub const ZONE_EXIT: f64 = 60.0;
    pub const ZONE_HOLD: f64 = 5.0;
    pub const SPREE_COUNT: usize = 5;
    pub const SPREE_WINDOW: f64 = 3.0;

    pub fn new() -> TypingMetrics {
        TypingMetrics::default()
    }

    pub fn record(&mut self, key: &KeyInput, t: f64) {
        if key.types_text && !key.is_repeat {
            self.char_times.push(t);
            Self::trim(&mut self.char_times, t - Self::WINDOW);
        } else if key.is_delete() {
            if let Some(&last) = self.delete_times.last()
                && t - last > Self::SPREE_WINDOW
            {
                self.spree_fired = false;
            }
            if self.delete_times.is_empty() {
                self.spree_fired = false;
            }
            self.delete_times.push(t);
            Self::trim(&mut self.delete_times, t - Self::SPREE_WINDOW);
        }
    }

    /// Words per minute (chars / 5) over the last minute of *active* typing; gaps count at most 2 s.
    /// `None` until there are at least 10 characters in the window.
    pub fn wpm(&self, t: f64) -> Option<f64> {
        let times: Vec<f64> = self
            .char_times
            .iter()
            .copied()
            .filter(|&x| x > t - Self::WINDOW && x <= t)
            .collect();
        if times.len() < 10 {
            return None;
        }
        let mut active = 0.0;
        for i in 1..times.len() {
            active += min(times[i] - times[i - 1], Self::MAX_COUNTED_GAP);
        }
        active += min(max(t - times[times.len() - 1], 0.0), Self::MAX_COUNTED_GAP);
        let long_enough = active > 0.5;
        if !long_enough {
            return None;
        }
        Some((times.len() as f64 / 5.0) / (active / 60.0))
    }

    /// Above 70 WPM for 5 s enters the zone; dropping under 60 leaves it.
    pub fn in_zone(&mut self, t: f64) -> bool {
        let typing_now = self
            .char_times
            .last()
            .map(|&last| t - last <= Self::MAX_COUNTED_GAP)
            .unwrap_or(false);
        let w = if typing_now {
            self.wpm(t).unwrap_or(0.0)
        } else {
            0.0
        };
        if self.zone {
            if w < Self::ZONE_EXIT {
                self.zone = false;
                self.above_since = None;
            }
        } else if w > Self::ZONE_ENTER {
            let since = self.above_since.unwrap_or(t);
            self.above_since = Some(since);
            if t - since >= Self::ZONE_HOLD {
                self.zone = true;
            }
        } else {
            self.above_since = None;
        }
        self.zone
    }

    /// True exactly once when 5+ deletes land within 3 s; re-arms after 3 s without a delete.
    pub fn delete_spree(&mut self, t: f64) -> bool {
        let recent = self
            .delete_times
            .iter()
            .filter(|&&x| x > t - Self::SPREE_WINDOW)
            .count();
        if recent == 0 {
            return false;
        }
        if recent >= Self::SPREE_COUNT && !self.spree_fired {
            self.spree_fired = true;
            return true;
        }
        false
    }

    fn trim(a: &mut Vec<f64>, cutoff: f64) {
        if let Some(i) = a.iter().position(|&x| x > cutoff) {
            a.drain(..i);
        } else {
            a.clear();
        }
    }
}
