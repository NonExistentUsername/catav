use catav_core::stats::{LocalDay, StatsBook, StatsError};

fn day(y: i32, m: u32, d: u32) -> LocalDay {
    LocalDay {
        year: y,
        month: m,
        day: d,
    }
}

/// A local moment: the day plus absolute seconds (epoch days * 86400 + time of day).
fn at(y: i32, m: u32, d: u32, h: u32, mi: u32, s: u32) -> (LocalDay, f64) {
    let ld = day(y, m, d);
    (
        ld,
        ld.to_epoch_days() as f64 * 86400.0 + (h * 3600 + mi * 60 + s) as f64,
    )
}

fn noon(y: i32, m: u32, d: u32) -> (LocalDay, f64) {
    at(y, m, d, 12, 0, 0)
}

fn add_keys(st: &mut StatsBook, n: u32, on: (LocalDay, f64)) {
    for i in 0..n {
        st.record_key(on.0, on.1 + i as f64 * 0.2, true);
    }
}

#[test]
fn counts_keys_per_day() {
    let mut st = StatsBook::new();
    add_keys(&mut st, 42, noon(2026, 12, 1));
    assert_eq!(st.today(day(2026, 12, 1)).keys, 42);
    assert_eq!(st.today(day(2026, 12, 2)).keys, 0);
}

#[test]
fn active_seconds_ignore_gaps_over_two_seconds() {
    let mut st = StatsBook::new();
    let (d, t) = noon(2026, 12, 1);
    st.record_key(d, t, true);
    st.record_key(d, t + 1.0, true);
    st.record_key(d, t + 30.0, true);
    st.record_key(d, t + 31.5, true);
    assert!((st.today(d).active_seconds - 2.5).abs() < 1e-9);
}

#[test]
fn rolls_over_at_local_midnight() {
    let mut st = StatsBook::new();
    let (d1, t1) = at(2026, 12, 1, 23, 59, 59);
    let (d2, t2) = at(2026, 12, 2, 0, 0, 1);
    st.record_key(d1, t1, true);
    st.record_key(d2, t2, true);
    assert_eq!(st.today(day(2026, 12, 1)).keys, 1);
    assert_eq!(st.today(day(2026, 12, 2)).keys, 1);
    // gap crosses days: not counted on the new day
    assert_eq!(st.today(day(2026, 12, 2)).active_seconds, 0.0);
}

#[test]
fn streak_counts_consecutive_days_over_500() {
    let mut st = StatsBook::new();
    for d in 1..=4 {
        add_keys(&mut st, 600, noon(2026, 11, d));
    }
    add_keys(&mut st, 600, noon(2026, 11, 6));
    assert_eq!(st.streak(day(2026, 11, 6)), 1);
    assert_eq!(st.streak(day(2026, 11, 4)), 4);
}

#[test]
fn streak_includes_yesterday_when_today_below_threshold() {
    let mut st = StatsBook::new();
    for d in 1..=3 {
        add_keys(&mut st, 600, noon(2026, 11, d));
    }
    add_keys(&mut st, 10, noon(2026, 11, 4));
    assert_eq!(st.streak(day(2026, 11, 4)), 3);
    assert_eq!(st.streak(day(2026, 11, 6)), 0);
}

// Swift's version crossed a DST change in Europe/Kyiv. LocalDay carries no time zone (the
// shell hands over local days), so this keeps the intent with plain consecutive days.
#[test]
fn streak_across_dst_change() {
    let mut st = StatsBook::new();
    for d in 28..=30 {
        add_keys(&mut st, 600, at(2026, 3, d, 1, 0, 0));
    }
    assert_eq!(st.streak(day(2026, 3, 30)), 3);
}

#[test]
fn week_is_seven_entries_zero_filled() {
    let mut st = StatsBook::new();
    add_keys(&mut st, 5, noon(2026, 12, 1));
    let w = st.week(day(2026, 12, 3));
    assert_eq!(w.len(), 7);
    assert_eq!(w.last().unwrap().day, "2026-12-03");
    assert_eq!(w.first().unwrap().day, "2026-11-27");
    assert_eq!(
        w.iter().map(|d| d.keys).collect::<Vec<_>>(),
        [0, 0, 0, 0, 5, 0, 0]
    );
}

#[test]
fn recap_only_on_monday() {
    let mut st = StatsBook::new();
    add_keys(&mut st, 700, noon(2026, 11, 24)); // Tue of the week before
    add_keys(&mut st, 100, noon(2026, 11, 18));
    st.record_wpm(64.0, day(2026, 11, 24));
    assert!(st.recap(day(2026, 12, 1)).is_none()); // a Tuesday
    let r = st.recap(day(2026, 11, 30)).unwrap(); // Monday
    assert_eq!(r.keys, 700);
    assert_eq!(r.previous_week_keys, 100);
    assert_eq!(r.best_day.as_deref(), Some("2026-11-24"));
    assert_eq!(r.average_wpm, Some(64.0));
}

#[test]
fn wpm_average_and_peak() {
    let mut st = StatsBook::new();
    st.record_wpm(50.0, day(2026, 12, 1));
    st.record_wpm(70.0, day(2026, 12, 1));
    assert_eq!(st.today(day(2026, 12, 1)).average_wpm(), Some(60.0));
    assert_eq!(st.today(day(2026, 12, 1)).peak_wpm, 70.0);
}

#[test]
fn retains_365_days() {
    let mut st = StatsBook::new();
    add_keys(&mut st, 1, noon(2025, 11, 1));
    add_keys(&mut st, 1, noon(2026, 12, 1));
    assert_eq!(st.all_days().len(), 1);
}

#[test]
fn save_load_round_trip() {
    let mut a = StatsBook::new();
    add_keys(&mut a, 12, noon(2026, 12, 1));
    a.record_wpm(55.0, day(2026, 12, 1));
    let b = StatsBook::from_json(&a.to_json()).unwrap();
    assert_eq!(b.today(day(2026, 12, 1)), a.today(day(2026, 12, 1)));
}

#[test]
fn reset_clears_everything() {
    let mut st = StatsBook::new();
    add_keys(&mut st, 12, noon(2026, 12, 1));
    st.reset();
    assert!(st.all_days().is_empty());
}

#[test]
fn stores_no_key_identities() {
    let mut st = StatsBook::new();
    add_keys(&mut st, 3, noon(2026, 12, 1));
    let json: serde_json::Value = serde_json::from_str(&st.to_json()).unwrap();
    let keys = |v: &serde_json::Value| -> Vec<String> {
        let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        k.sort();
        k
    };
    assert_eq!(keys(&json), ["days", "version"]);
    assert_eq!(
        keys(&json["days"][0]),
        [
            "activeSeconds",
            "day",
            "keys",
            "peakWPM",
            "wpmCount",
            "wpmSum"
        ]
    );
}

#[test]
fn reads_the_swift_stats_file() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/stats_swift.json"
    ))
    .unwrap();
    let st = StatsBook::from_json(&text).unwrap();
    let d = st.today(day(2026, 12, 1));
    assert_eq!(d.keys, 1200);
    assert_eq!(d.average_wpm(), Some(60.0));
    assert_eq!(d.peak_wpm, 72.5);
    assert_eq!(d.active_seconds, 600.5);

    let json: serde_json::Value = serde_json::from_str(&st.to_json()).unwrap();
    let keys = |v: &serde_json::Value| -> Vec<String> {
        let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        k.sort();
        k
    };
    assert_eq!(keys(&json), ["days", "version"]);
    // Swift's file is version 1; saved again it is the core's version 2 (Gregorian days), which
    // CatKit 1.0.0 never wrote (`the_core_writes_stats_version_2`).
    assert_eq!(json["version"], 2);
    assert_eq!(
        keys(&json["days"][0]),
        [
            "activeSeconds",
            "day",
            "keys",
            "peakWPM",
            "wpmCount",
            "wpmSum"
        ]
    );
}

/// The file's version is the core's: 2, its days Gregorian dates (`LocalDay`), keys sorted as
/// CatKit's `StatsStore` wrote them. CatKit 1.0.0 wrote 1, its days named in the person's
/// calendar; both load (MacShell re-keys a version-1 file on another calendar before it does).
#[test]
fn the_core_writes_stats_version_2() {
    assert_eq!(StatsBook::FILE_VERSION, 2);
    assert_eq!(StatsBook::new().to_json(), r#"{"days":[],"version":2}"#);
    let mut st = StatsBook::new();
    add_keys(&mut st, 3, noon(2026, 12, 1));
    let text = st.to_json();
    assert!(text.ends_with(r#"],"version":2}"#), "{text}");
    let load = |version: &str| {
        StatsBook::from_json(&text.replace(r#""version":2"#, &format!(r#""version":{version}"#)))
            .expect("a version it reads")
            .all_days()
    };
    assert_eq!(load("2").len(), 1);
    assert_eq!(load("1"), load("2"));
}

#[test]
fn rejects_files_missing_required_keys() {
    // Swift's synthesized decoder requires every non-optional key.
    let r = StatsBook::from_json(r#"{"days":[{"day":"2026-12-01","keys":1}],"version":1}"#);
    assert!(matches!(r, Err(StatsError::Json(_))));
    assert!(StatsBook::from_json(r#"{"days":[]}"#).is_err());
}

#[test]
fn local_day_arithmetic() {
    assert_eq!(day(2024, 2, 28).adding_days(1).key(), "2024-02-29");
    assert_eq!(day(2026, 12, 31).adding_days(1).key(), "2027-01-01");
    assert_eq!(day(2026, 3, 1).adding_days(-1).key(), "2026-02-28");
}

#[test]
fn local_day_weekday_is_calendar_numbered() {
    // Calendar.weekday: 1 = Sunday ... 7 = Saturday.
    assert_eq!(day(2026, 11, 30).weekday(), 2);
    assert_eq!(day(2026, 12, 6).weekday(), 1);
    assert_eq!(day(1970, 1, 1).weekday(), 5);
}
