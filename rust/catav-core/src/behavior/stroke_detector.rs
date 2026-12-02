//! `Behavior/StrokeDetector.swift`.

use crate::geom::Point;

/// Recognises "stroking": the pointer sweeping back and forth over the cat's head or back.
#[derive(Clone, Debug, Default)]
pub struct StrokeDetector {
    last_x: Option<f64>,
    extreme_x: f64,
    direction: f64,
    reversals: Vec<f64>,
}

impl StrokeDetector {
    /// Canvas units between direction reversals.
    pub const MIN_TRAVEL: f64 = 2.5;
    pub const WINDOW: f64 = 1.5;
    pub const REVERSALS_NEEDED: usize = 3;

    pub fn new() -> StrokeDetector {
        StrokeDetector::default()
    }

    /// Feed a pointer sample (canvas units). Returns true while the user is stroking.
    pub fn add(&mut self, point: Point, over_cat: bool, t: f64) -> bool {
        if !over_cat {
            self.reset();
            return false;
        }
        let stroking = self.track(point, t);
        self.last_x = Some(point.x);
        stroking
    }

    /// `add`'s body after its guard (Swift's `defer` sets `last_x` once it returns).
    fn track(&mut self, point: Point, t: f64) -> bool {
        let cutoff = t - Self::WINDOW;
        self.reversals.retain(|&r| r >= cutoff);
        if self.last_x.is_none() {
            self.extreme_x = point.x;
            return false;
        }
        let travel = point.x - self.extreme_x;
        if travel.abs() >= Self::MIN_TRAVEL {
            let new_direction = if travel > 0.0 { 1.0 } else { -1.0 };
            if self.direction != 0.0 && new_direction != self.direction {
                self.reversals.push(t);
            }
            self.direction = new_direction;
            self.extreme_x = point.x;
        } else if self.direction != 0.0 && (point.x - self.extreme_x) * self.direction > 0.0 {
            self.extreme_x = point.x; // still moving the same way: track the far edge
        }
        self.reversals.len() >= Self::REVERSALS_NEEDED
    }

    pub fn reset(&mut self) {
        self.last_x = None;
        self.direction = 0.0;
        self.reversals.clear();
    }
}
