//! The words and numbers of the stats window (`catav_shell::stats`): the Mac's `Format` and
//! `RecapCard`, and the "This Week" chart's bars.

use catav_core::stats::{DayStats, WeeklyRecap};
use catav_shell::stats::{Report, format_count, format_wpm, recap_line, weekday_short};

fn day(key: &str, keys: i64) -> DayStats {
    DayStats {
        keys,
        ..DayStats::new(key.to_string())
    }
}

#[test]
fn weekdays_come_from_the_day_key() {
    assert_eq!(weekday_short("2026-12-04"), Some("Fri"));
    assert_eq!(weekday_short("2026-12-06"), Some("Sun"));
    assert_eq!(weekday_short("2026-12-07"), Some("Mon"));
    assert_eq!(weekday_short("2024-02-29"), Some("Thu"));
    assert_eq!(weekday_short("1970-01-01"), Some("Thu"));
    for bad in [
        "",
        "2026-12",
        "2026-13-01",
        "2026-02-30",
        "26-12-04",
        "2026-12-04-1",
        "x",
    ] {
        assert_eq!(weekday_short(bad), None, "{bad:?}");
    }
}

#[test]
fn counts_are_grouped() {
    for (n, text) in [
        (0, "0"),
        (999, "999"),
        (1000, "1,000"),
        (8020, "8,020"),
        (1_234_567, "1,234,567"),
        (-1234, "-1,234"),
    ] {
        assert_eq!(format_count(n), text);
    }
}

#[test]
fn speed_is_rounded_or_a_dash() {
    assert_eq!(format_wpm(None), "—");
    assert_eq!(format_wpm(Some(0.0)), "—");
    assert_eq!(format_wpm(Some(-3.0)), "—");
    assert_eq!(format_wpm(Some(f64::NAN)), "—");
    assert_eq!(format_wpm(Some(41.4)), "41");
    assert_eq!(format_wpm(Some(41.5)), "42");
}

#[test]
fn the_recap_reads_as_the_macs_card() {
    let recap = |keys, previous_week_keys, average_wpm| WeeklyRecap {
        keys,
        previous_week_keys,
        best_day: None,
        average_wpm,
    };
    assert_eq!(
        recap_line(&recap(8020, 7000, Some(41.2))),
        "8,020 keys · +15% · 41 wpm"
    );
    assert_eq!(recap_line(&recap(900, 1000, None)), "900 keys · −10%");
    assert_eq!(recap_line(&recap(900, 900, None)), "900 keys · +0%");
    assert_eq!(recap_line(&recap(500, 0, Some(30.0))), "500 keys · 30 wpm");
}

#[test]
fn bars_mark_today_and_floor_negatives() {
    let report = Report {
        today: day("2026-12-04", 120),
        week: vec![
            day("2026-11-28", 10),
            day("2026-11-29", -5),
            day("2026-11-30", 0),
            day("2026-12-01", 1234),
            day("2026-12-02", 7),
            day("2026-12-03", 8),
            day("2026-12-04", 120),
        ],
        streak: 0,
        recap: None,
    };
    let bars = report.bars();
    let labels: Vec<_> = bars.iter().map(|b| b.label).collect();
    assert_eq!(labels, ["Sat", "Sun", "Mon", "Tue", "Wed", "Thu", "Fri"]);
    let keys: Vec<_> = bars.iter().map(|b| b.keys).collect();
    assert_eq!(keys, [10, 0, 0, 1234, 7, 8, 120]);
    let today: Vec<_> = bars.iter().map(|b| b.today).collect();
    assert_eq!(today, [false, false, false, false, false, false, true]);
}
