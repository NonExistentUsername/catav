//! The local time the cat is sent (`MacShell/Senses/LocalTime+Make.swift`): Gregorian numbers,
//! the hemisphere from the region, and the time zone's own city from `zone.tab`
//! (`MacShellTests/ZoneCoordinatesTests.swift`, `LocalTimeTests.swift`).

use catav_shell::local_time::{LocalClock, ZoneCoordinates, ZoneTable, coordinates, local_time};

fn near(c: Option<ZoneCoordinates>, latitude: f64, longitude: f64) -> bool {
    c.is_some_and(|c| {
        (c.latitude - latitude).abs() < 0.05 && (c.longitude - longitude).abs() < 0.05
    })
}

#[test]
fn zone_coordinates() {
    let table = ZoneTable::bundled();
    assert!(near(table.lookup("Europe/Amsterdam"), 52.37, 4.90));
    assert!(near(table.lookup("Australia/Sydney"), -33.87, 151.22));
    assert_eq!(table.lookup("Nowhere/Atlantis"), None);
    assert!(table.len() > 300, "the whole table: {}", table.len());
}

/// `±DDMM±DDDMM` and `±DDMMSS±DDDMMSS`; anything else is no coordinates.
#[test]
fn both_coordinate_forms_parse() {
    let ams = coordinates("+5222+00454").unwrap();
    assert_eq!(ams.latitude, 52.0 + 22.0 / 60.0);
    assert_eq!(ams.longitude, 4.0 + 54.0 / 60.0);
    let ny = coordinates("+404251-0740023").unwrap();
    assert_eq!(ny.latitude, 40.0 + 42.0 / 60.0 + 51.0 / 3600.0);
    assert_eq!(ny.longitude, -(74.0 + 0.0 / 60.0 + 23.0 / 3600.0));
    let syd = coordinates("-3352+15113").unwrap();
    assert_eq!(syd.latitude, -(33.0 + 52.0 / 60.0));
    for bad in [
        "",
        "+",
        "+5222",
        "5222+00454",
        "+522+00454",
        "+5222+0454",
        "+52a2+00454",
        "+5222+004540",
    ] {
        assert_eq!(coordinates(bad), None, "{bad:?}");
    }
}

/// The table's rules: comment lines and blank lines skipped, at least three tab-separated
/// fields (empty ones don't count), the zone in the third, a later line winning; `zone1970.tab`'s
/// comma-separated country codes read alike.
#[test]
fn the_table_parses_zone_tab_and_zone1970_tab() {
    let text = "# a comment\tline\twith tabs\n\
                \n\
                NL\t+5222+00454\tEurope/Amsterdam\n\
                AU,AQ\t-3352+15113\tAustralia/Sydney\tNew South Wales\n\
                XX\tbad\tBad/Zone\n\
                YY\t+0100+00100\n\
                ZZ\t\t+0200+00200\t\tTabs/Doubled\n\
                NL\t+5000+00500\tEurope/Amsterdam\n";
    let t = ZoneTable::parse(text);
    assert_eq!(t.len(), 3);
    assert!(near(t.lookup("Australia/Sydney"), -33.87, 151.22));
    assert!(near(t.lookup("Tabs/Doubled"), 2.0, 2.0));
    assert!(
        near(t.lookup("Europe/Amsterdam"), 50.0, 5.0),
        "the later line"
    );
    assert_eq!(t.lookup("Bad/Zone"), None);
}

/// `LocalTime.make`: the clock's Gregorian numbers as they are, the seconds into the day with
/// the fraction, the region's hemisphere, the offset and daylight saving passed on.
#[test]
fn local_time_is_built_from_the_clock() {
    let clock = LocalClock {
        month: 12,
        day: 15,
        hour: 12,
        minute: 30,
        second: 5,
        nanosecond: 250_000_000,
        utc_offset: 39_600.0,
        daylight_saving: true,
    };
    let table = ZoneTable::bundled();
    let t = local_time(&clock, "Australia/Sydney", Some("AU"), table);
    assert_eq!((t.month, t.day), (12, 15));
    assert_eq!(t.seconds_into_day, 45_005.25);
    assert!(t.southern);
    assert_eq!(t.utc_offset, 39_600.0);
    assert!(t.daylight_saving);
    assert!(t.zone_latitude.is_some_and(|l| (l + 33.87).abs() < 0.05));
    assert!(t.zone_longitude.is_some_and(|l| (l - 151.22).abs() < 0.05));

    let iran = local_time(&clock, "Asia/Tehran", Some("IR"), table);
    assert!(!iran.southern);
    let nowhere = local_time(&clock, "Nowhere/Atlantis", None, table);
    assert!(!nowhere.southern);
    assert_eq!(
        (nowhere.zone_latitude, nowhere.zone_longitude),
        (None, None)
    );
}
