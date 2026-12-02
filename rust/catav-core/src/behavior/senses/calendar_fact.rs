//! `Behavior/Senses/CalendarFact.swift`.

use super::local_time::LocalTime;
use super::projection::Projection;
use super::stimulus::Stimulus;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::math::max;

/// Today, from the Mac's local date. Unknown until the app first says (then nothing is seasonal).
/// Named `CalendarDay` so it doesn't shadow Foundation's `Calendar`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CalendarDay {
    pub known: bool,
    pub month: i64,
    pub day: i64,
    pub seconds_into_day: f64,
    pub southern: bool,
    pub utc_offset: f64,
    pub zone_latitude: Option<f64>,
    pub zone_longitude: Option<f64>,
    pub daylight_saving: bool,
    /// The brain time of the report, so the time of day runs on between reports.
    pub reported_at: f64,
}

impl Fact for CalendarDay {
    fn initial() -> CalendarDay {
        CalendarDay {
            known: false,
            month: 0,
            day: 0,
            seconds_into_day: 0.0,
            southern: false,
            utc_offset: 0.0,
            zone_latitude: None,
            zone_longitude: None,
            daylight_saving: false,
            reported_at: 0.0,
        }
    }
}

impl CalendarDay {
    /// Seconds into the day at brain time `t`, running on from the last report (past 86400 when a
    /// report of the new day hasn't come yet). Swift's `secondsIntoDay(at:)`.
    pub fn seconds_into_day_at(&self, t: f64) -> f64 {
        self.seconds_into_day + max(0.0, t - self.reported_at)
    }

    /// Meteorological winter: December–February in the north, June–August in the south.
    pub fn is_winter(&self) -> bool {
        if !self.known {
            return false;
        }
        if self.southern {
            (6..=8).contains(&self.month)
        } else {
            [12, 1, 2].contains(&self.month)
        }
    }

    /// Whether today is within the dates `(month, day)`, inclusive; a range that wraps past New
    /// Year works.
    pub fn within(&self, from: (i64, i64), through: (i64, i64)) -> bool {
        if !self.known {
            return false;
        }
        let today = self.month * 100 + self.day;
        let start = from.0 * 100 + from.1;
        let end = through.0 * 100 + through.1;
        if start <= end {
            today >= start && today <= end
        } else {
            today >= start || today <= end
        }
    }

    /// Seconds left before midnight when today is that date; `None` on any other date.
    pub fn seconds_until_midnight_ending(&self, month: i64, day: i64) -> Option<f64> {
        if !self.known || self.month != month || self.day != day {
            return None;
        }
        Some(86400.0 - self.seconds_into_day)
    }
}

/// Keeps `CalendarDay` from `LocalTime`.
#[derive(Clone, Copy, Debug)]
pub struct CalendarProjection;

impl Projection for CalendarProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        let Some(s) = stimulus.get::<LocalTime>() else {
            return;
        };
        facts.set_fact(CalendarDay {
            known: true,
            month: s.month,
            day: s.day,
            seconds_into_day: s.seconds_into_day,
            southern: s.southern,
            utc_offset: s.utc_offset,
            zone_latitude: s.zone_latitude,
            zone_longitude: s.zone_longitude,
            daylight_saving: s.daylight_saving,
            reported_at: t,
        });
    }
}

/// Which regions are south of the equator (their winter is June–August).
pub struct Hemisphere;

impl Hemisphere {
    const SOUTHERN_REGIONS: [&'static str; 17] = [
        "AU", "NZ", "AR", "CL", "UY", "PY", "ZA", "NA", "BW", "LS", "SZ", "MZ", "MG", "BR", "BO",
        "PE", "FJ",
    ];

    pub fn is_southern(region: Option<&str>) -> bool {
        region
            .map(|r| Self::SOUTHERN_REGIONS.contains(&r))
            .unwrap_or(false)
    }
}
