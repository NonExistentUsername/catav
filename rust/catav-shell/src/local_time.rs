//! The local time the cat is sent (`MacShell/Senses/LocalTime+Make.swift`): the Gregorian
//! month, day and time of day, whether the region is south of the equator, the UTC offset and
//! daylight saving, and the time zone's own city from the tz database's `zone.tab`, so night can
//! be placed without asking where the person is.
//!
//! The shell reads its clock and zone from the OS (in the Gregorian calendar, whatever calendar
//! the person uses) and builds the `LocalTime` here. `/usr/share/zoneinfo/zone.tab` exists on
//! macOS and Linux but not on Windows, so a copy is bundled ([`ZoneTable::bundled`]); a shell may
//! parse the system's instead ([`ZoneTable::parse`]).

use catav_core::behavior::senses::calendar_fact::Hemisphere;
use catav_core::behavior::senses::local_time::LocalTime;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The tz database's `zone.tab` (public domain), as macOS 27 ships it (tzdata 2026e).
pub const BUNDLED_ZONE_TAB: &str = include_str!("../data/zone.tab");

/// A time zone's own city.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ZoneCoordinates {
    /// Degrees, north positive.
    pub latitude: f64,
    /// Degrees, east positive.
    pub longitude: f64,
}

/// The coordinates of each time zone in a `zone.tab` or `zone1970.tab`.
#[derive(Clone, Debug, Default)]
pub struct ZoneTable {
    zones: HashMap<String, ZoneCoordinates>,
}

impl ZoneTable {
    /// The table in `text`, as `ZoneCoordinates.load` reads it: lines starting with `#` and
    /// blank lines are skipped; a line's tab-separated fields (empty ones dropped) are the
    /// country codes, the coordinates and the zone; a line with fewer than three, or with
    /// coordinates that aren't any, is skipped; a later line for the same zone wins.
    pub fn parse(text: &str) -> ZoneTable {
        let mut zones = HashMap::new();
        for line in text.split('\n').filter(|l| !l.is_empty()) {
            if line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').filter(|f| !f.is_empty()).collect();
            if fields.len() < 3 {
                continue;
            }
            if let Some(c) = coordinates(fields[1]) {
                zones.insert(fields[2].to_string(), c);
            }
        }
        ZoneTable { zones }
    }

    /// The bundled copy ([`BUNDLED_ZONE_TAB`]), parsed once.
    pub fn bundled() -> &'static ZoneTable {
        static TABLE: OnceLock<ZoneTable> = OnceLock::new();
        TABLE.get_or_init(|| ZoneTable::parse(BUNDLED_ZONE_TAB))
    }

    /// The city of the zone `identifier` (`Europe/Amsterdam`), if the table has it.
    pub fn lookup(&self, identifier: &str) -> Option<ZoneCoordinates> {
        self.zones.get(identifier).copied()
    }

    /// How many zones the table has.
    pub fn len(&self) -> usize {
        self.zones.len()
    }

    pub fn is_empty(&self) -> bool {
        self.zones.is_empty()
    }
}

/// `±DDMM±DDDMM` or `±DDMMSS±DDDMMSS` as degrees (`ZoneCoordinates.coordinates`): the latitude
/// runs to the first sign after the first character, the longitude from it; each part is a sign
/// and 2 (latitude) or 3 (longitude) digits of degrees, 2 of minutes, and optionally 2 of
/// seconds. Digits are ASCII digits only.
pub fn coordinates(s: &str) -> Option<ZoneCoordinates> {
    let first = s.chars().next()?;
    let split = first.len_utf8() + s[first.len_utf8()..].find(['+', '-'])?;
    Some(ZoneCoordinates {
        latitude: angle(&s[..split], 2)?,
        longitude: angle(&s[split..], 3)?,
    })
}

/// One part: a sign (`-` negative, anything else positive), then the digits.
fn angle(part: &str, degrees: usize) -> Option<f64> {
    let mut chars = part.chars();
    let sign = if chars.next()? == '-' { -1.0 } else { 1.0 };
    let digits = chars.as_str();
    if !digits.bytes().all(|b| b.is_ascii_digit())
        || (digits.len() != degrees + 2 && digits.len() != degrees + 4)
    {
        return None;
    }
    let num = |from: usize, to: usize| -> Option<f64> { digits.get(from..to)?.parse().ok() };
    let d = num(0, degrees)?;
    let m = num(degrees, degrees + 2)?;
    let sec = if digits.len() == degrees + 4 {
        num(degrees + 2, degrees + 4)?
    } else {
        0.0
    };
    Some(sign * (d + m / 60.0 + sec / 3600.0))
}

/// The OS's local clock now, in the Gregorian calendar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LocalClock {
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub nanosecond: i64,
    /// Seconds east of UTC now (daylight saving included).
    pub utc_offset: f64,
    /// Daylight saving is in effect.
    pub daylight_saving: bool,
}

/// `LocalTime.make(at:timeZone:region:)`: `clock`'s month and day, its time of day in seconds
/// (with the fraction), whether `region` (an ISO country code) is south of the equator, the
/// offset and daylight saving, and the city of the zone `zone` (an IANA identifier) from
/// `table`.
pub fn local_time(
    clock: &LocalClock,
    zone: &str,
    region: Option<&str>,
    table: &ZoneTable,
) -> LocalTime {
    let seconds = (clock.hour * 3600 + clock.minute * 60 + clock.second) as f64
        + clock.nanosecond as f64 / 1e9;
    let city = table.lookup(zone);
    LocalTime {
        month: clock.month,
        day: clock.day,
        seconds_into_day: seconds,
        southern: Hemisphere::is_southern(region),
        utc_offset: clock.utc_offset,
        zone_latitude: city.map(|c| c.latitude),
        zone_longitude: city.map(|c| c.longitude),
        daylight_saving: clock.daylight_saving,
    }
}
