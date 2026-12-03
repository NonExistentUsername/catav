//! Local typing statistics (`Stats/StatsStore.swift`) without the file, lock, `Date` or `Calendar`.
//! The shell hands over local calendar days and seconds, and reads and writes the JSON text.

use crate::math::max;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// A local calendar day (Gregorian), standing in for `Calendar` + `Date`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct LocalDay {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl LocalDay {
    /// StatsStore's `dayKey`: `"%04d-%02d-%02d"`.
    pub fn key(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Days since 1970-01-01 (civil-date arithmetic).
    pub fn to_epoch_days(&self) -> i64 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.month);
        let mp = (m + 9) % 12;
        let doy = (153 * mp + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    pub fn from_epoch_days(z: i64) -> LocalDay {
        let z = z + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        LocalDay {
            year: year as i32,
            month: month as u32,
            day: day as u32,
        }
    }

    pub fn adding_days(&self, n: i64) -> LocalDay {
        LocalDay::from_epoch_days(self.to_epoch_days() + n)
    }

    /// `Calendar.weekday`: 1 = Sunday ... 7 = Saturday.
    pub fn weekday(&self) -> u32 {
        // 1970-01-01 was a Thursday (5).
        ((self.to_epoch_days() + 4).rem_euclid(7) + 1) as u32
    }
}

/// One day of typing, as counts only. Never which keys, never text.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct DayStats {
    pub day: String,
    pub keys: i64,
    #[serde(rename = "activeSeconds")]
    pub active_seconds: f64,
    #[serde(rename = "wpmSum")]
    pub wpm_sum: f64,
    #[serde(rename = "wpmCount")]
    pub wpm_count: i64,
    #[serde(rename = "peakWPM")]
    pub peak_wpm: f64,
}

impl DayStats {
    pub fn new(day: String) -> DayStats {
        DayStats {
            day,
            keys: 0,
            active_seconds: 0.0,
            wpm_sum: 0.0,
            wpm_count: 0,
            peak_wpm: 0.0,
        }
    }

    pub fn average_wpm(&self) -> Option<f64> {
        if self.wpm_count > 0 {
            Some(self.wpm_sum / self.wpm_count as f64)
        } else {
            None
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct WeeklyRecap {
    pub keys: i64,
    pub previous_week_keys: i64,
    pub best_day: Option<String>,
    pub average_wpm: Option<f64>,
}

#[derive(Debug)]
pub enum StatsError {
    Json(serde_json::Error),
}

impl fmt::Display for StatsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StatsError::Json(e) => write!(f, "invalid stats file: {e}"),
        }
    }
}

impl std::error::Error for StatsError {}

/// Swift's private `File`. Every key is required when decoding, as in Swift.
#[derive(Serialize, Deserialize)]
struct File {
    version: i64,
    days: Vec<DayStats>,
}

/// Typing statistics, kept for a year. The shell persists `to_json()` text.
#[derive(Clone, Debug, Default)]
pub struct StatsBook {
    days: BTreeMap<String, DayStats>,
    last_key_at: Option<(LocalDay, f64)>,
}

impl StatsBook {
    pub const RETENTION_DAYS: i64 = 365;
    pub const STREAK_THRESHOLD: i64 = 500;
    pub const ACTIVE_GAP: f64 = 2.0;
    /// The version [`StatsBook::to_json`] writes: 2, the days Gregorian dates ([`LocalDay`]).
    /// CatKit 1.0.0 wrote 1, naming each day in the person's calendar; a shell takes a file of an
    /// earlier version for one of those (MacShell re-keys it once on a calendar that isn't
    /// Gregorian), so a new version must keep Gregorian days or say how to read them.
    pub const FILE_VERSION: i64 = 2;

    pub fn new() -> StatsBook {
        StatsBook::default()
    }

    /// Days sorted by key (oldest first).
    pub fn all_days(&self) -> Vec<DayStats> {
        self.days.values().cloned().collect()
    }

    // MARK: Recording

    /// `at` is absolute seconds; `day` is the local day it falls on.
    pub fn record_key(&mut self, day: LocalDay, at: f64, _produces_character: bool) {
        let key = day.key();
        let mut d = self
            .days
            .get(&key)
            .cloned()
            .unwrap_or_else(|| DayStats::new(key.clone()));
        d.keys += 1;
        if let Some((last_day, last)) = self.last_key_at
            && last_day.key() == key
        {
            let gap = at - last;
            if gap > 0.0 && gap < Self::ACTIVE_GAP {
                d.active_seconds += gap;
            }
        }
        self.last_key_at = Some((day, at));
        self.days.insert(key, d);
        self.prune(day);
    }

    pub fn record_wpm(&mut self, wpm: f64, day: LocalDay) {
        if !(wpm.is_finite() && wpm > 0.0) {
            return;
        }
        let key = day.key();
        let mut d = self
            .days
            .get(&key)
            .cloned()
            .unwrap_or_else(|| DayStats::new(key.clone()));
        d.wpm_sum += wpm;
        d.wpm_count += 1;
        d.peak_wpm = max(d.peak_wpm, wpm);
        self.days.insert(key, d);
    }

    // MARK: Queries

    fn stats_for(&self, day: LocalDay) -> DayStats {
        let key = day.key();
        self.days
            .get(&key)
            .cloned()
            .unwrap_or_else(|| DayStats::new(key))
    }

    pub fn today(&self, now: LocalDay) -> DayStats {
        self.stats_for(now)
    }

    /// Seven days ending on `day` (oldest first), zero-filled.
    pub fn week(&self, ending_on: LocalDay) -> Vec<DayStats> {
        (0..7)
            .rev()
            .map(|back| self.stats_for(ending_on.adding_days(-back)))
            .collect()
    }

    /// Consecutive days with at least `STREAK_THRESHOLD` keys, counting today only once it qualifies.
    pub fn streak(&self, as_of: LocalDay) -> i64 {
        self.streak_with(as_of, Self::STREAK_THRESHOLD)
    }

    pub fn streak_with(&self, as_of: LocalDay, threshold: i64) -> i64 {
        let keys = |d: LocalDay| self.days.get(&d.key()).map_or(0, |s| s.keys);
        let mut cursor = as_of;
        if keys(cursor) < threshold {
            cursor = cursor.adding_days(-1);
        }
        let mut count = 0;
        while keys(cursor) >= threshold {
            count += 1;
            cursor = cursor.adding_days(-1);
        }
        count
    }

    /// On Mondays: a summary of the week that just ended (Mon-Sun) and the one before it.
    pub fn recap(&self, day: LocalDay) -> Option<WeeklyRecap> {
        if day.weekday() != 2 {
            return None;
        }
        let find = |back: i64| self.days.get(&day.adding_days(-back).key());
        let stats: Vec<&DayStats> = (1..=7).filter_map(find).collect();
        let keys: i64 = stats.iter().map(|s| s.keys).sum();
        if keys <= 0 {
            return None;
        }
        let prev: i64 = (8..=14).filter_map(find).map(|s| s.keys).sum();
        // Swift's `max(by:)` keeps the first of equal elements.
        let mut best: Option<&DayStats> = None;
        for s in &stats {
            if best.is_none_or(|b| b.keys < s.keys) {
                best = Some(s);
            }
        }
        let sum = stats.iter().fold(0.0, |a, s| a + s.wpm_sum);
        let count: i64 = stats.iter().map(|s| s.wpm_count).sum();
        Some(WeeklyRecap {
            keys,
            previous_week_keys: prev,
            best_day: best.map(|b| b.day.clone()),
            average_wpm: if count > 0 {
                Some(sum / count as f64)
            } else {
                None
            },
        })
    }

    // MARK: Persistence

    pub fn reset(&mut self) {
        self.days.clear();
        self.last_key_at = None;
    }

    /// The stats file: `{"days":[...],"version":2}` ([`StatsBook::FILE_VERSION`]), days oldest
    /// first, every object's keys sorted as CatKit's `StatsStore` wrote them.
    pub fn to_json(&self) -> String {
        let file = File {
            version: Self::FILE_VERSION,
            days: self.all_days(),
        };
        // Through a `Value`, whose objects keep their keys sorted.
        serde_json::to_value(&file)
            .map(|v| v.to_string())
            .expect("stats serialise")
    }

    /// Loads a stats file of version 1 (CatKit 1.0.0's) or 2 (this one's) alike: the version
    /// isn't read, as CatKit's store didn't read it. Duplicate days keep the first, as Swift did.
    pub fn from_json(text: &str) -> Result<StatsBook, StatsError> {
        let file: File = serde_json::from_str(text).map_err(StatsError::Json)?;
        let mut days = BTreeMap::new();
        for d in file.days {
            days.entry(d.day.clone()).or_insert(d);
        }
        Ok(StatsBook {
            days,
            last_key_at: None,
        })
    }

    // MARK: Internals

    fn prune(&mut self, now: LocalDay) {
        let cutoff_key = now.adding_days(-Self::RETENTION_DAYS).key();
        self.days.retain(|k, _| *k > cutoff_key);
    }
}
