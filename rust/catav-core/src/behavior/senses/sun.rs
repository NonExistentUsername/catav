//! Sunrise and sunset from the date and a place. `ZoneCoordinates` reads the Mac's `zone.tab`
//! for `LocalTime.make`, so it stays in the shell.

use std::f64::consts::PI;

/// A day's sun at a place: sunrise and sunset in seconds into the local day, or no sunset at all.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SunDay {
    Normal { sunrise: f64, sunset: f64 },
    PolarDay,
    PolarNight,
}

/// Sunrise and sunset (NOAA's solar formulas, the official zenith of 90.833°). The year is taken as
/// a common one: under two minutes off.
pub struct Sun;

impl Sun {
    pub fn day(month: i64, day: i64, utc_offset: f64, latitude: f64, longitude: f64) -> SunDay {
        let starts: [i64; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
        let n = (starts[(month.clamp(1, 12) - 1) as usize] + day) as f64;
        let g = 2.0 * PI / 365.0 * (n - 1.0);
        let eqtime = 229.18
            * (0.000075 + 0.001868 * g.cos()
                - 0.032077 * g.sin()
                - 0.014615 * (2.0 * g).cos()
                - 0.040849 * (2.0 * g).sin());
        let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos()
            + 0.000907 * (2.0 * g).sin()
            - 0.002697 * (3.0 * g).cos()
            + 0.00148 * (3.0 * g).sin();
        let lat = latitude * PI / 180.0;
        let x = (90.833 * PI / 180.0).cos() / (lat.cos() * decl.cos()) - lat.tan() * decl.tan();
        if x > 1.0 {
            return SunDay::PolarNight;
        }
        if x < -1.0 {
            return SunDay::PolarDay;
        }
        let ha = x.acos() * 180.0 / PI;
        let local = |minutes_utc: f64| {
            let s = minutes_utc * 60.0 + utc_offset;
            (s % 86400.0 + 86400.0) % 86400.0
        };
        SunDay::Normal {
            sunrise: local(720.0 - 4.0 * (longitude + ha) - eqtime),
            sunset: local(720.0 - 4.0 * (longitude - ha) - eqtime),
        }
    }
}
