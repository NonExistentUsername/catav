//! `Modules/NightEyes/NightFact.swift`.

use super::night_eyes_module::NightEyesModule;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::module_settings::ModuleSettings;
use crate::behavior::senses::calendar_fact::CalendarDay;
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::sun::{Sun, SunDay};
use crate::math::{max, min};

/// How dark it is where the cat is (0 day … 1 night), from the date, the time and a place.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Night {
    pub amount: f64,
}

impl Fact for Night {
    fn initial() -> Night {
        Night::default()
    }
}

/// Keeps `Night`: dark from sunset to sunrise, fading over 40 minutes around each (20 either
/// side). The place: the one the person set, else the time zone's city, else 45° on the person's
/// hemisphere at the longitude of the standard UTC offset.
#[derive(Clone, Copy, Debug)]
pub struct NightProjection;

impl NightProjection {
    const FADE: f64 = 1200.0;

    fn amount(day: &CalendarDay, m: &ModuleSettings, t: f64) -> f64 {
        if m.get(NightEyesModule::WHEN) == 1.0 {
            return 1.0;
        }
        if !day.known {
            return 0.0;
        }
        let (lat, lon) = if m.get(NightEyesModule::LOCATED) {
            (
                m.get(NightEyesModule::LATITUDE),
                m.get(NightEyesModule::LONGITUDE),
            )
        } else if let (Some(zl), Some(zo)) = (day.zone_latitude, day.zone_longitude) {
            (zl, zo)
        } else {
            (
                if day.southern { -45.0 } else { 45.0 },
                (day.utc_offset - if day.daylight_saving { 3600.0 } else { 0.0 }) / 240.0,
            )
        };
        let s = day.seconds_into_day_at(t) % 86400.0;
        match Sun::day(day.month, day.day, day.utc_offset, lat, lon) {
            SunDay::PolarDay => 0.0,
            SunDay::PolarNight => 1.0,
            SunDay::Normal {
                sunrise: rise,
                sunset: set,
            } => {
                let ramp = |edge: f64| {
                    min(
                        1.0,
                        max(0.0, (s - (edge - Self::FADE)) / (2.0 * Self::FADE)),
                    )
                };
                let dusk = ramp(set);
                let dawn = 1.0 - ramp(rise);
                // Daylight runs from sunrise to sunset; across midnight when the place is far from
                // the clock's zone.
                if rise < set {
                    max(dusk, dawn)
                } else {
                    min(dusk, dawn)
                }
            }
        }
    }
}

impl Projection for NightProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        let a = Self::amount(&facts.fact::<CalendarDay>(), &facts.config.modules, t);
        if a != facts.fact::<Night>().amount {
            facts.set_fact(Night { amount: a });
        }
    }
}
