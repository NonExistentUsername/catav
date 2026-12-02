//! `Behavior/ActivityPicker.swift`. Its `SplitMix64` is `random::Random`.

use super::activity::Activity;
use crate::random::Random;

/// Picks what an idle cat does next: weighted, never the same thing twice in a row.
#[derive(Clone, Debug)]
pub struct ActivityPicker {
    rng: Random,
    last: Option<Activity>,
    /// Candidates in a fixed order (the order affects which one a given random draw picks).
    activities: Vec<Activity>,
    /// Never picked (their module is off); usually none.
    pub(crate) excluded: Vec<Activity>,
}

impl ActivityPicker {
    pub fn new(seed: u64, activities: Vec<Activity>) -> ActivityPicker {
        ActivityPicker {
            rng: Random::new(seed),
            last: None,
            activities,
            excluded: vec![],
        }
    }

    fn weight(a: &Activity, sleepy: bool) -> f64 {
        if sleepy { a.sleepy_weight } else { a.weight }
    }

    /// `sleepy` is true when drowsy or at bedtime (more yawns). `None` when nothing can be picked
    /// (Idle life is off); then no random draw is made.
    pub fn next(&mut self, sleepy: bool) -> Option<Activity> {
        let pickable: Vec<usize> = (0..self.activities.len())
            .filter(|&i| {
                let a = &self.activities[i];
                Self::weight(a, sleepy) > 0.0 && !self.excluded.contains(a)
            })
            .collect();
        let mut candidates: Vec<usize> = pickable
            .iter()
            .copied()
            .filter(|&i| self.last.as_ref() != Some(&self.activities[i]))
            .collect();
        // Only one thing to do: doing it again beats doing nothing.
        if candidates.is_empty() {
            candidates = pickable;
        }
        if candidates.is_empty() {
            return None;
        }
        let total = candidates.iter().fold(0.0, |sum, &i| {
            sum + Self::weight(&self.activities[i], sleepy)
        });
        let mut pick = self.rng.in_half_open(0.0..total);
        for &i in &candidates {
            pick -= Self::weight(&self.activities[i], sleepy);
            if pick < 0.0 {
                self.last = Some(self.activities[i].clone());
                return self.last.clone();
            }
        }
        self.last = candidates.last().map(|&i| self.activities[i].clone());
        self.last.clone()
    }

    /// Seconds until the next activity: 8–25 s, halved at bedtime.
    pub fn interval(&mut self, bedtime: bool) -> f64 {
        let base = self.rng.in_closed(8.0..=25.0);
        if bedtime { base / 2.0 } else { base }
    }
}
