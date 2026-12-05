//! The local time the cat is sent every half second (`catav_shell::local_time`, the Mac's
//! `LocalTime.make`): the OS's clock and zone, the zone's city, the person's region.
//! - **Linux:** `localtime_r` (its `tm_gmtoff`, `tm_isdst`); the zone's IANA id from `TZ`, else
//!   the `/etc/localtime` link ([`zone_from_link`]), else `/etc/timezone`; the city from the
//!   bundled `zone.tab`, else the system's `zone1970.tab`; the region from `LC_ALL`, `LC_TIME`
//!   or `LANG` ([`region_from_locale`]). The zone is looked at again every 30 s (`tzset`), so a
//!   change of zone is followed.
//! - **Windows:** `GetLocalTime` and `GetDynamicTimeZoneInformation` (the offset from its
//!   biases, [`offset_from_bias`]); the IANA id from its zone's key name by the CLDR's table,
//!   bundled ([`windows_zone_to_iana`]: `Windows.Globalization.Calendar` would need WinRT); the
//!   region from `GetUserDefaultGeoName`, else the user's locale name.
//!
//! Nothing here is the person's but their clock, zone and region, as on the Mac; none of it is
//! logged or kept.

use catav_core::stats::LocalDay;

/// The bundled CLDR table: Windows zone name, territory, IANA id (`data/windows_zones.tsv`).
const WINDOWS_ZONES: &str = include_str!("../../data/windows_zones.tsv");

/// Each row of the bundled CLDR table: the Windows zone's name, the territory (`001` for the
/// zone's default) and the IANA id.
pub fn windows_zone_rows() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    WINDOWS_ZONES
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .filter_map(|l| {
            let mut fields = l.split('\t');
            Some((fields.next()?, fields.next()?, fields.next()?))
        })
}

/// The IANA id of the Windows zone `name` (`FLE Standard Time`) for the territory `region`
/// (an ISO country code; its row if the table has one), else the zone's default.
pub fn windows_zone_to_iana(name: &str, region: Option<&str>) -> Option<&'static str> {
    let region = region.map(str::to_ascii_uppercase);
    let mut default = None;
    for (windows, territory, id) in windows_zone_rows() {
        if windows != name {
            continue;
        }
        if region.as_deref() == Some(territory) {
            return Some(id);
        }
        if territory == "001" {
            default = Some(id);
        }
    }
    default
}

/// The UTC offset (seconds east) and daylight saving from Windows' zone biases (minutes, UTC =
/// local + bias) and `GetDynamicTimeZoneInformation`'s answer (`1` standard, `2` daylight,
/// else unknown: the bias alone).
pub fn offset_from_bias(
    bias: i32,
    standard_bias: i32,
    daylight_bias: i32,
    state: u32,
) -> (f64, bool) {
    let (extra, daylight) = match state {
        1 => (standard_bias, false),
        2 => (daylight_bias, true),
        _ => (0, false),
    };
    (-f64::from(bias + extra) * 60.0, daylight)
}

/// Whether `id` looks like an IANA zone id: parts of letters, digits, `_`, `+` and `-` between
/// slashes, none empty or a dot.
fn is_zone_id(id: &str) -> bool {
    !id.is_empty()
        && id.split('/').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'+' || b == b'-')
        })
}

/// The zone id in the target of the `/etc/localtime` link (or a zone file's path): what follows
/// its last `zoneinfo/`, without a `posix/` or `right/` tree.
pub fn zone_from_link(target: &str) -> Option<String> {
    let (_, rest) = target.rsplit_once("zoneinfo/")?;
    let rest = rest
        .strip_prefix("posix/")
        .or_else(|| rest.strip_prefix("right/"))
        .unwrap_or(rest);
    is_zone_id(rest).then(|| rest.to_string())
}

/// The zone id in `TZ` (or `/etc/timezone`'s text): `:Europe/Kyiv`, `Europe/Kyiv`, a zone
/// file's path, or a bare name (`UTC`); not a POSIX rule (`EST5EDT`, `<+03>-3`), which names
/// no zone.
pub fn zone_from_tz(tz: &str) -> Option<String> {
    let tz = tz.trim();
    let tz = tz.strip_prefix(':').unwrap_or(tz);
    if tz.starts_with('/') {
        return zone_from_link(tz);
    }
    if !tz.contains('/') && tz.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    is_zone_id(tz).then(|| tz.to_string())
}

/// The territory in a locale's name (`en_AU.UTF-8`, `de_DE@euro`, Windows' `zh-Hans-CN`): its
/// last two-letter part after the language, uppercased; `None` for `C`, `POSIX`, a language
/// alone or a numeric region.
pub fn region_from_locale(locale: &str) -> Option<String> {
    let name = locale.split(['.', '@']).next()?;
    let mut parts = name.split(['_', '-']);
    parts.next()?;
    parts
        .rfind(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase)
}

/// Today's date where the person is, for the statistics.
pub fn local_day() -> LocalDay {
    let none = LocalDay {
        year: 0,
        month: 0,
        day: 0,
    };
    #[cfg(target_os = "linux")]
    {
        match os::now() {
            Some((tm, _)) => LocalDay {
                year: tm.tm_year + 1900,
                month: u32::try_from(tm.tm_mon + 1).unwrap_or(0),
                day: u32::try_from(tm.tm_mday).unwrap_or(0),
            },
            None => none,
        }
    }
    #[cfg(windows)]
    {
        let _ = none;
        // SAFETY: a plain query.
        let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        LocalDay {
            year: i32::from(st.wYear),
            month: u32::from(st.wMonth),
            day: u32::from(st.wDay),
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    none
}

#[cfg(any(windows, target_os = "linux"))]
pub use os::TimeSense;

#[cfg(target_os = "linux")]
mod os {
    use super::{region_from_locale, zone_from_link, zone_from_tz};
    use catav_core::behavior::senses::local_time::LocalTime;
    use catav_shell::local_time::{LocalClock, ZoneTable, local_time};
    use std::time::{SystemTime, UNIX_EPOCH};

    /// The local broken-down time now, and the nanoseconds.
    pub(super) fn now() -> Option<(libc::tm, u32)> {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        let secs = libc::time_t::try_from(since.as_secs()).ok()?;
        // SAFETY: `localtime_r` writes only the `tm` it is given.
        unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&secs, &mut tm).is_null() {
                return None;
            }
            Some((tm, since.subsec_nanos()))
        }
    }

    unsafe extern "C" {
        /// POSIX `tzset` (libc doesn't declare it): reads `TZ` and `/etc/localtime` again.
        fn tzset();
    }

    /// The zone id: `TZ`, else the `/etc/localtime` link, else `/etc/timezone`.
    fn zone() -> Option<String> {
        if let Ok(tz) = std::env::var("TZ")
            && !tz.is_empty()
        {
            return zone_from_tz(&tz);
        }
        std::fs::read_link("/etc/localtime")
            .ok()
            .and_then(|target| zone_from_link(&target.to_string_lossy()))
            .or_else(|| {
                std::fs::read_to_string("/etc/timezone")
                    .ok()
                    .and_then(|text| zone_from_tz(&text))
            })
    }

    /// The region from `LC_ALL`, `LC_TIME` or `LANG`, the first one set.
    fn region() -> Option<String> {
        ["LC_ALL", "LC_TIME", "LANG"]
            .into_iter()
            .filter_map(|k| std::env::var(k).ok())
            .find(|v| !v.is_empty())
            .and_then(|v| region_from_locale(&v))
    }

    /// The clock's reader, with the zone and region as last looked at.
    pub struct TimeSense {
        zone: Option<String>,
        region: Option<String>,
        /// The system's `zone1970.tab`, for zones the bundled table lacks.
        system: ZoneTable,
    }

    impl TimeSense {
        pub fn new() -> TimeSense {
            let system = std::fs::read_to_string("/usr/share/zoneinfo/zone1970.tab")
                .map(|t| ZoneTable::parse(&t))
                .unwrap_or_default();
            let mut sense = TimeSense {
                zone: None,
                region: None,
                system,
            };
            sense.refresh();
            sense
        }

        /// Looks at the zone and region again (every 30 s).
        pub fn refresh(&mut self) {
            // SAFETY: re-reads the zone for `localtime_r`; called on the loop's thread only.
            unsafe { tzset() };
            self.zone = zone();
            self.region = region();
        }

        /// The local time now; `None` if the clock can't be read.
        pub fn now(&self) -> Option<LocalTime> {
            let (tm, nanos) = now()?;
            let clock = LocalClock {
                month: i64::from(tm.tm_mon) + 1,
                day: i64::from(tm.tm_mday),
                hour: i64::from(tm.tm_hour),
                minute: i64::from(tm.tm_min),
                second: i64::from(tm.tm_sec),
                nanosecond: i64::from(nanos),
                utc_offset: tm.tm_gmtoff as f64,
                daylight_saving: tm.tm_isdst > 0,
            };
            let zone = self.zone.as_deref().unwrap_or("");
            let bundled = ZoneTable::bundled();
            let table = if bundled.lookup(zone).is_some() {
                bundled
            } else {
                &self.system
            };
            Some(local_time(&clock, zone, self.region.as_deref(), table))
        }

        /// Whether the zone's city is known (for the probe's log).
        pub fn has_city(&self) -> bool {
            let zone = self.zone.as_deref().unwrap_or("");
            ZoneTable::bundled().lookup(zone).is_some() || self.system.lookup(zone).is_some()
        }

        /// The zone's IANA id as last looked at (`Europe/Kyiv`), if one is known.
        pub fn zone(&self) -> Option<&str> {
            self.zone.as_deref()
        }
    }

    impl Default for TimeSense {
        fn default() -> TimeSense {
            TimeSense::new()
        }
    }
}

#[cfg(windows)]
mod os {
    use super::{offset_from_bias, region_from_locale, windows_zone_to_iana};
    use catav_core::behavior::senses::local_time::LocalTime;
    use catav_shell::local_time::{LocalClock, ZoneTable, local_time};
    use windows::Win32::Globalization::{GetUserDefaultGeoName, GetUserDefaultLocaleName};
    use windows::Win32::System::SystemInformation::GetLocalTime;
    use windows::Win32::System::Time::{
        DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation,
    };

    fn wide(buffer: &[u16]) -> String {
        let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..end])
    }

    /// The person's region: the geographic setting's ISO code, else the locale's territory.
    fn region() -> Option<String> {
        let mut buffer = [0u16; 16];
        // SAFETY: the buffer is ours.
        let n = unsafe { GetUserDefaultGeoName(&mut buffer) };
        let geo = if n > 0 { wide(&buffer) } else { String::new() };
        if geo.len() == 2 && geo.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Some(geo.to_ascii_uppercase());
        }
        let mut buffer = [0u16; 85];
        // SAFETY: the buffer is ours.
        let n = unsafe { GetUserDefaultLocaleName(&mut buffer) };
        (n > 0).then(|| region_from_locale(&wide(&buffer)))?
    }

    /// The zone now: its biases and state, and its key name.
    fn zone() -> (DYNAMIC_TIME_ZONE_INFORMATION, u32) {
        let mut info = DYNAMIC_TIME_ZONE_INFORMATION::default();
        // SAFETY: writes the struct it is given.
        let state = unsafe { GetDynamicTimeZoneInformation(&mut info) };
        (info, state)
    }

    /// The clock's reader, with the zone's IANA id and the region as last looked at.
    pub struct TimeSense {
        zone: Option<&'static str>,
        region: Option<String>,
    }

    impl TimeSense {
        pub fn new() -> TimeSense {
            let mut sense = TimeSense {
                zone: None,
                region: None,
            };
            sense.refresh();
            sense
        }

        /// Looks at the zone and region again (every 30 s).
        pub fn refresh(&mut self) {
            self.region = region();
            let (info, _) = zone();
            self.zone = windows_zone_to_iana(&wide(&info.TimeZoneKeyName), self.region.as_deref());
        }

        /// The local time now.
        pub fn now(&self) -> Option<LocalTime> {
            // SAFETY: plain queries.
            let st = unsafe { GetLocalTime() };
            let (info, state) = zone();
            let (utc_offset, daylight_saving) =
                offset_from_bias(info.Bias, info.StandardBias, info.DaylightBias, state);
            let clock = LocalClock {
                month: i64::from(st.wMonth),
                day: i64::from(st.wDay),
                hour: i64::from(st.wHour),
                minute: i64::from(st.wMinute),
                second: i64::from(st.wSecond),
                nanosecond: i64::from(st.wMilliseconds) * 1_000_000,
                utc_offset,
                daylight_saving,
            };
            Some(local_time(
                &clock,
                self.zone.unwrap_or(""),
                self.region.as_deref(),
                ZoneTable::bundled(),
            ))
        }

        /// Whether the zone's city is known (for the probe's log).
        pub fn has_city(&self) -> bool {
            self.zone
                .is_some_and(|z| ZoneTable::bundled().lookup(z).is_some())
        }

        /// The zone's IANA id as last looked at (`Europe/Kyiv`), if one is known.
        pub fn zone(&self) -> Option<&str> {
            self.zone
        }
    }

    impl Default for TimeSense {
        fn default() -> TimeSense {
            TimeSense::new()
        }
    }
}
