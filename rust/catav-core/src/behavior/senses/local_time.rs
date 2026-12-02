//! `Behavior/Senses/LocalTime.swift`. `LocalTime.make(at:timeZone:region:)` reads the Mac's
//! calendar and time-zone table, so it stays in the shell (phase 3).

use super::stimulus::Stimulus;

/// The Mac's local date and time, as numbers only (for seasonal touches). Sent by the app with its
/// regular activity poll.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LocalTime {
    pub month: i64,
    pub day: i64,
    pub seconds_into_day: f64,
    /// The Mac's region is south of the equator (winter in June–August).
    pub southern: bool,
    /// Seconds east of UTC now (daylight saving included).
    pub utc_offset: f64,
    /// The time zone's own city, from macOS's time-zone table; `None` if it isn't there.
    pub zone_latitude: Option<f64>,
    pub zone_longitude: Option<f64>,
    /// Daylight saving is in effect (so the standard offset is an hour less).
    pub daylight_saving: bool,
}

impl LocalTime {
    /// Swift's initializer with `utcOffset: 0, zoneLatitude: nil, zoneLongitude: nil,
    /// daylightSaving: false` defaulted.
    pub fn new(month: i64, day: i64, seconds_into_day: f64, southern: bool) -> LocalTime {
        LocalTime {
            month,
            day,
            seconds_into_day,
            southern,
            utc_offset: 0.0,
            zone_latitude: None,
            zone_longitude: None,
            daylight_saving: false,
        }
    }
}

impl Stimulus for LocalTime {}
