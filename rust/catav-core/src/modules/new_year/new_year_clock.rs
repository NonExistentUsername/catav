//! `Modules/NewYear/NewYearClock.swift`.

use super::new_year_module::NewYearModule;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::module::ModuleID;
use crate::behavior::senses::calendar_fact::CalendarDay;

/// New Year's Eve time: seconds relative to midnight while the fireworks evening applies.
pub struct NewYearClock;

impl NewYearClock {
    /// The evening starts at 18:00 and ends at 00:30.
    pub const EVENING_START: f64 = -6.0 * 3600.0;
    pub const EVENING_END: f64 = 30.0 * 60.0;

    /// The seed of every evening's fireworks: the same show each evening, so nothing changes as
    /// the date does at midnight (with "Always" that's every evening, month ends included).
    pub const SEED: u64 = 1231;

    /// Seconds from the coming (negative) or past (positive) midnight, from 18:00 (−21600) to
    /// 00:30 (+1800), while the fireworks evening applies: Dec 31 into Jan 1, or every evening with
    /// "Always". `None` otherwise, without a date, or with New Year or its fireworks off. Runs
    /// smoothly between the calendar's reports, across the day change too.
    pub fn seconds_from_midnight(facts: &BrainFacts, t: f64) -> Option<f64> {
        Self::evening(facts, t).map(|(seconds, _)| seconds)
    }

    /// `seconds_from_midnight`, with the evening's seed for its fireworks: `(seconds, seed)`.
    pub fn evening(facts: &BrainFacts, t: f64) -> Option<(f64, u64)> {
        let modules = &facts.config.modules;
        if !(modules.is_on_id(ModuleID::NEW_YEAR, true) && modules.get(NewYearModule::FIREWORKS)) {
            return None;
        }
        let day = facts.fact::<CalendarDay>();
        if !day.known {
            return None;
        }
        let always = modules.get(NewYearModule::WHEN) == 2.0;
        let mut s = day.seconds_into_day_at(t);
        let mut month = day.month;
        let mut date = day.day;
        if s >= 86400.0 {
            // past midnight, before the new day's report: it's the next day
            s -= 86400.0;
            if month == 12 && date == 31 {
                month = 1;
                date = 1;
            } else {
                date += 1;
            }
        }
        if s >= 18.0 * 3600.0 && (always || (month == 12 && date == 31)) {
            return Some((s - 86400.0, Self::SEED));
        }
        if s <= Self::EVENING_END && (always || (month == 1 && date == 1)) {
            return Some((s, Self::SEED));
        }
        None
    }
}
