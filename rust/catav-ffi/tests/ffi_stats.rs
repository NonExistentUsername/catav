//! Typing statistics and placement through the C ABI (the contract's "Stats" and "Placement"),
//! called as the shell's `StatsStore` and window controller call them. The core's `StatsBook`,
//! `TypingMetrics`, `Placement` and `FullScreen` are the oracle, fed as CatKit's `AppModel` fed
//! its store and metrics: presses only, no auto-repeats.

use catav_core::behavior::senses::stimulus::KeyInput;
use catav_core::behavior::typing_metrics::TypingMetrics;
use catav_core::geom::{Rect, Size, Vector};
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::placement::{CornerAnchor, FullScreen, Placement, ScreenCorner};
use catav_core::stats::{DayStats, LocalDay, StatsBook};
use catav_ffi::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char};
use std::ptr;

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

/// A returned string, freed; `None` for NULL.
fn take_text(p: *mut c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string();
    unsafe { catav_string_free(p) };
    Some(text)
}

fn take(p: *mut c_char) -> Option<Value> {
    take_text(p).map(|t| serde_json::from_str(&t).expect("the core's JSON parses"))
}

fn day(year: i32, month: u32, day: u32) -> LocalDay {
    LocalDay { year, month, day }
}

/// A key as the shell sends it: `kind` 0 down, 1 up, 2 flagsChanged.
#[derive(Clone, Copy)]
struct Key {
    kind: u8,
    code: KeyCode,
    characters: &'static [u8],
    modifiers: u8,
    is_repeat: bool,
}

const fn press(code: KeyCode, characters: &'static [u8]) -> Key {
    Key {
        kind: 0,
        code,
        characters,
        modifiers: 0,
        is_repeat: false,
    }
}

const LETTER: Key = press(KeyCode::J, b"j");
const SPACE: Key = press(KeyCode::SPACE, b" ");
const DELETE: Key = press(KeyCode::DELETE, b"\x7f");
const RETURN: Key = press(KeyCode::RETURN, b"\r");
/// ← (AppKit's function-key range).
const ARROW: Key = press(KeyCode(0x7B), "\u{F702}".as_bytes());
const COPY: Key = Key {
    modifiers: 8,
    ..press(KeyCode(0x08), b"c")
};
const LETTER_UP: Key = Key { kind: 1, ..LETTER };
const REPEAT: Key = Key {
    is_repeat: true,
    ..LETTER
};
const SHIFT_DOWN: Key = Key {
    kind: 2,
    ..press(KeyCode(0x38), b"")
};

impl Key {
    fn event(self) -> CatavKeyEvent {
        CatavKeyEvent {
            kind: self.kind,
            flags_down: self.kind == 2,
            code: self.code.0,
            is_repeat: self.is_repeat,
            modifiers: self.modifiers,
        }
    }

    /// The core's event, as the oracle sees it.
    fn core(self, at: f64) -> KeyEvent {
        KeyEvent {
            kind: match self.kind {
                0 => KeyEventKind::Down,
                1 => KeyEventKind::Up,
                _ => KeyEventKind::FlagsChanged { is_down: true },
            },
            code: self.code,
            is_repeat: self.is_repeat,
            characters: String::from_utf8(self.characters.to_vec()).unwrap(),
            modifiers: ModifierSet(self.modifiers),
            time: at,
        }
    }
}

/// A `CatavStats` handle, freed on drop.
struct Stats(*mut CatavStats);

impl Drop for Stats {
    fn drop(&mut self) {
        unsafe { catav_stats_free(self.0) };
    }
}

impl Stats {
    fn new(json: Option<&str>) -> Option<Stats> {
        let json = json.map(c);
        let p = unsafe { catav_stats_new(json.as_ref().map_or(ptr::null(), |j| j.as_ptr())) };
        (!p.is_null()).then_some(Stats(p))
    }

    fn key(&self, key: Key, on: LocalDay, at: f64) {
        let characters = CString::new(key.characters).unwrap();
        unsafe {
            catav_stats_record_key(
                self.0,
                key.event(),
                characters.as_ptr(),
                on.year,
                on.month as i32,
                on.day as i32,
                at,
            )
        };
    }

    fn record_wpm(&self, wpm: f64, on: LocalDay) {
        unsafe { catav_stats_record_wpm(self.0, wpm, on.year, on.month as i32, on.day as i32) };
    }

    fn wpm(&self, now: f64) -> f64 {
        unsafe { catav_stats_wpm(self.0, now) }
    }

    fn report(&self, on: LocalDay) -> Option<Value> {
        take(unsafe { catav_stats_report(self.0, on.year, on.month as i32, on.day as i32) })
    }

    fn json(&self) -> String {
        take_text(unsafe { catav_stats_to_json(self.0) }).expect("the book's JSON")
    }

    fn file(&self) -> Value {
        serde_json::from_str(&self.json()).unwrap()
    }
}

/// The oracle: a book and the metrics, recorded as CatKit's `AppModel.handle` did.
#[derive(Default)]
struct Oracle {
    book: StatsBook,
    metrics: TypingMetrics,
}

impl Oracle {
    fn key(&mut self, key: Key, on: LocalDay, at: f64) {
        let e = key.core(at);
        if e.kind != KeyEventKind::Down || e.is_repeat {
            return;
        }
        self.book.record_key(on, at, e.produces_character());
        self.metrics.record(&KeyInput::from_event(&e), at);
    }

    /// `catav_stats_report`'s reply, from the core's own queries.
    fn report(&self, on: LocalDay) -> Value {
        let recap = self.book.recap(on).map(|r| {
            json!({
                "keys": r.keys,
                "previousWeekKeys": r.previous_week_keys,
                "bestDay": r.best_day,
                "averageWPM": r.average_wpm,
            })
        });
        json!({
            "today": self.book.today(on),
            "week": self.book.week(on),
            "streak": self.book.streak(on),
            "recap": recap,
        })
    }
}

/// A stats file as CatKit's `StatsStore.save` writes it: sorted keys, whole doubles without a
/// fraction. Two weeks: 2026-11-16 … 11-29, Mondays on the 16th, 23rd and 30th.
fn catkit_file() -> String {
    let mut days = vec![];
    for d in 16..=29u32 {
        if d == 21 {
            continue; // a day without typing
        }
        let keys = if d >= 24 {
            480 + 10 * d
        } else {
            100 * (d - 15)
        };
        let (sum, count, peak) = if d % 3 == 0 {
            ("0", "0", "0")
        } else {
            ("130.75", "2", "70.5")
        };
        days.push(format!(
            r#"{{"activeSeconds":{},"day":"2026-11-{d:02}","keys":{keys},"peakWPM":{peak},"wpmCount":{count},"wpmSum":{sum}}}"#,
            if d % 2 == 0 { "0".to_string() } else { format!("{}.25", d * 3) }
        ));
    }
    format!(r#"{{"days":[{}],"version":1}}"#, days.join(","))
}

/// The stats file the bridge writes for `book`: its days, Gregorian, as version 2 (CatKit's
/// 1.0.0 files are version 1, named in the person's calendar).
fn gregorian_file(book: &StatsBook) -> Value {
    json!({ "version": 2, "days": book.all_days() })
}

#[test]
fn records_and_reports() {
    let file = catkit_file();
    let stats = Stats::new(Some(&file)).expect("a CatKit-written file loads");
    let mut oracle = Oracle {
        book: StatsBook::from_json(&file).unwrap(),
        ..Oracle::default()
    };
    assert_eq!(
        stats.file(),
        gregorian_file(&oracle.book),
        "the file loads unchanged"
    );

    // A day of keys: active time within 2 s gaps, the presses counted, ups and repeats not.
    let today = day(2026, 11, 30);
    let keys = [
        LETTER, LETTER_UP, SPACE, REPEAT, DELETE, COPY, SHIFT_DOWN, RETURN, ARROW, LETTER,
    ];
    let mut at = 1_000.0;
    for (i, key) in keys.iter().cycle().take(800).enumerate() {
        at += if i % 50 == 49 { 5.0 } else { 0.25 };
        stats.key(*key, today, at);
        oracle.key(*key, today, at);
    }
    // Over midnight: the gap isn't counted on the new day.
    let tomorrow = day(2026, 12, 1);
    for i in 0..3 {
        stats.key(LETTER, tomorrow, at + 1.0 + f64::from(i));
        oracle.key(LETTER, tomorrow, at + 1.0 + f64::from(i));
    }
    for (wpm, on) in [(64.5, today), (71.25, today), (58.0, tomorrow)] {
        stats.record_wpm(wpm, on);
        oracle.book.record_wpm(wpm, on);
    }

    let report = stats.report(today).expect("a report");
    assert_eq!(
        report["today"]["keys"], 560,
        "presses only: 7 of every 10 keys"
    );
    assert_eq!(report["today"]["wpmCount"], 2);
    assert_eq!(report["week"].as_array().unwrap().len(), 7);
    assert_eq!(report["week"][6]["day"], "2026-11-30");
    assert_eq!(report["streak"], 9, "11-22 … 11-30 (11-21 has none)");
    assert_eq!(report["recap"]["keys"], 5_270);
    assert_eq!(report["recap"]["bestDay"], "2026-11-23");
    assert_eq!(report["recap"]["previousWeekKeys"], 2_200);
    assert!(
        stats.report(tomorrow).unwrap()["recap"].is_null(),
        "not a Monday"
    );
    assert_eq!(stats.report(tomorrow).unwrap()["today"]["keys"], 3);
    assert_eq!(
        stats.report(tomorrow).unwrap()["today"]["activeSeconds"],
        2.0
    );

    for d in (0..30).map(|n| day(2026, 11, 10).adding_days(n)) {
        assert_eq!(stats.report(d).unwrap(), oracle.report(d), "{}", d.key());
    }
    // A day's JSON is the file's (`DayStats` as CatKit's Codable writes it).
    let monday: DayStats = serde_json::from_value(report["today"].clone()).unwrap();
    assert_eq!(monday, oracle.book.today(today));
    assert_eq!(stats.file(), gregorian_file(&oracle.book));
    assert!(StatsBook::from_json(&stats.json()).is_ok());

    // A year on, the old days are pruned.
    let next_year = day(2027, 12, 1);
    stats.key(LETTER, next_year, 1e9);
    oracle.key(LETTER, next_year, 1e9);
    assert_eq!(stats.file(), gregorian_file(&oracle.book));
    assert_eq!(
        StatsBook::from_json(&stats.json())
            .unwrap()
            .all_days()
            .len(),
        1
    );

    // Reset empties the book; the typing speed is the metrics', which stay (CatKit's reset
    // didn't touch them).
    let wpm = stats.wpm(at);
    unsafe { catav_stats_reset(stats.0) };
    assert_eq!(stats.json(), r#"{"days":[],"version":2}"#);
    assert_eq!(stats.report(today).unwrap()["today"]["keys"], 0);
    assert_eq!(stats.report(today).unwrap()["streak"], 0);
    assert_eq!(stats.wpm(at).to_bits(), wpm.to_bits());

    // No file: an empty book.
    let empty = Stats::new(None).expect("an empty book");
    assert_eq!(empty.json(), r#"{"days":[],"version":2}"#);
    assert_eq!(
        empty.report(today).unwrap(),
        Oracle::default().report(today)
    );
}

#[test]
fn wpm_follows_typing() {
    let stats = Stats::new(None).unwrap();
    let mut oracle = Oracle::default();
    let on = day(2026, 12, 3);
    let same = |stats: &Stats, oracle: &Oracle, t: f64| {
        let got = stats.wpm(t);
        match oracle.metrics.wpm(t) {
            Some(w) => assert_eq!(got.to_bits(), w.to_bits(), "at {t}"),
            None => assert!(got.is_nan(), "at {t}: {got}"),
        }
    };

    // Nine characters: no speed yet.
    let mut t = 7.5e8;
    for _ in 0..9 {
        t += 0.2;
        stats.key(LETTER, on, t);
        oracle.key(LETTER, on, t);
    }
    assert!(stats.wpm(t).is_nan());
    // Keys that type no character, ups, repeats and modifiers don't count.
    for key in [
        LETTER_UP, REPEAT, DELETE, COPY, RETURN, ARROW, SHIFT_DOWN, REPEAT,
    ] {
        t += 0.2;
        stats.key(key, on, t);
        oracle.key(key, on, t);
        assert!(stats.wpm(t).is_nan(), "counted a key that types nothing");
    }
    // The tenth character: a speed, then a minute of steady typing at 60 WPM.
    for i in 0..300 {
        t += 0.2;
        let key = if i % 6 == 5 { SPACE } else { LETTER };
        stats.key(key, on, t);
        oracle.key(key, on, t);
        same(&stats, &oracle, t);
        same(&stats, &oracle, t + 0.1);
    }
    assert!((stats.wpm(t) - 60.0).abs() < 1.0, "{}", stats.wpm(t));
    // Pauses count at most 2 s; a minute later, nothing is left.
    for dt in [0.5, 1.0, 2.0, 3.0, 10.0, 30.0, 59.0, 60.0, 61.0, 600.0] {
        same(&stats, &oracle, t + dt);
    }
    assert!(stats.wpm(t + 61.0).is_nan());
    // A burst after a long gap.
    t += 30.0;
    for _ in 0..40 {
        t += 0.1;
        stats.key(LETTER, on, t);
        oracle.key(LETTER, on, t);
        same(&stats, &oracle, t);
    }
    // Every key also went to the book: presses only.
    assert_eq!(stats.report(on).unwrap()["today"]["keys"], 9 + 4 + 300 + 40);
}

#[test]
fn bad_input_is_refused() {
    // Stats files: malformed, missing keys, wrong types, numbers out of range.
    let good_day =
        r#"{"activeSeconds":1.5,"day":"2026-11-30","keys":12,"peakWPM":0,"wpmCount":0,"wpmSum":0}"#;
    let files = [
        "".to_string(),
        "{".to_string(),
        "[]".to_string(),
        "null".to_string(),
        r#"{"days":[]}"#.to_string(),
        r#"{"version":1}"#.to_string(),
        r#"{"version":1,"days":{}}"#.to_string(),
        r#"{"version":1,"days":[{"day":"2026-11-30"}]}"#.to_string(),
        format!(
            r#"{{"version":1,"days":[{}]}}"#,
            good_day.replace("12", r#""12""#)
        ),
        format!(
            r#"{{"version":1,"days":[{}]}}"#,
            good_day.replace("12", "1.5")
        ),
        format!(
            r#"{{"version":1,"days":[{}]}}"#,
            good_day.replace("12", "10000000000")
        ),
        format!(
            r#"{{"version":1,"days":[{}]}}"#,
            good_day.replace("1.5", "1e300")
        ),
        format!(
            r#"{{"version":1,"days":[{}]}}"#,
            good_day.replace("1.5", "-2e9")
        ),
        format!(
            r#"{{"version":1,"days":[{}]}}"#,
            good_day.replace("1.5", "1e999")
        ),
        format!(
            r#"{{"version":1,"days":[{}]}}"#,
            good_day.replace("\"day\":\"2026-11-30\"", "\"day\":7")
        ),
    ];
    for f in &files {
        assert!(Stats::new(Some(f)).is_none(), "accepted {f}");
    }
    assert!(Stats::new(Some(&format!(r#"{{"version":1,"days":[{good_day}]}}"#))).is_some());
    let not_utf8 = CString::new(vec![b'{', 0xFF, 0xFE, b'}']).unwrap();
    assert!(unsafe { catav_stats_new(not_utf8.as_ptr()) }.is_null());

    // Null handles: no-ops, NaN or NULL.
    let null: *mut CatavStats = ptr::null_mut();
    unsafe {
        catav_stats_record_key(null, LETTER.event(), c("j").as_ptr(), 2026, 12, 3, 1.0);
        catav_stats_record_wpm(null, 60.0, 2026, 12, 3);
        assert!(catav_stats_wpm(null, 1.0).is_nan());
        assert!(catav_stats_report(null, 2026, 12, 3).is_null());
        assert!(catav_stats_to_json(null).is_null());
        catav_stats_reset(null);
        catav_stats_free(null);
    }

    // A live book: nothing bad is recorded.
    let stats = Stats::new(None).unwrap();
    let on = day(2026, 12, 3);
    for i in 0..12 {
        stats.key(LETTER, on, 100.0 + f64::from(i) * 0.2);
    }
    let book = stats.json();
    let wpm = stats.wpm(102.4);
    assert!(wpm.is_finite());
    let unchanged = |what: &str| {
        assert_eq!(stats.json(), book, "{what}");
        assert_eq!(stats.wpm(102.4).to_bits(), wpm.to_bits(), "{what}");
    };
    // Events that aren't one, and times that aren't numbers.
    stats.key(Key { kind: 3, ..LETTER }, on, 102.3);
    unchanged("kind 3");
    for at in [f64::NAN, f64::INFINITY, -f64::INFINITY] {
        stats.key(LETTER, on, at);
        unchanged("a non-finite time");
    }
    // Days that aren't one.
    let bad_days = [
        (2026, 0, 1),
        (2026, 13, 1),
        (2026, -1, 1),
        (2026, 12, 0),
        (2026, 12, 32),
        (2026, 2, 29),
        (2026, 4, 31),
        (0, 1, 1),
        (10_000, 1, 1),
        (i32::MIN, i32::MIN, i32::MIN),
        (i32::MAX, i32::MAX, i32::MAX),
    ];
    for (y, m, d) in bad_days {
        unsafe {
            catav_stats_record_key(stats.0, LETTER.event(), c("j").as_ptr(), y, m, d, 102.3);
            catav_stats_record_wpm(stats.0, 60.0, y, m, d);
            assert!(
                catav_stats_report(stats.0, y, m, d).is_null(),
                "{y}-{m}-{d}"
            );
        }
        unchanged("a day that isn't one");
    }
    assert!(
        stats.report(day(2028, 2, 29)).is_some(),
        "a leap day is one"
    );
    // Speeds that aren't one, or not a person's.
    for w in [f64::NAN, f64::INFINITY, -f64::INFINITY, 0.0, -5.0, 2e9] {
        stats.record_wpm(w, on);
        unchanged("a speed out of range");
    }
    assert!(stats.wpm(f64::NAN).is_nan());
    assert!(stats.wpm(f64::INFINITY).is_nan());
    // Characters that aren't UTF-8 (or none): the press counts, but types no character.
    let not_utf8 = CString::new(vec![0xFF, 0xFE]).unwrap();
    unsafe {
        catav_stats_record_key(
            stats.0,
            LETTER.event(),
            not_utf8.as_ptr(),
            2026,
            12,
            3,
            200.0,
        );
        catav_stats_record_key(stats.0, LETTER.event(), ptr::null(), 2026, 12, 3, 200.2);
    }
    assert_eq!(stats.report(on).unwrap()["today"]["keys"], 14);
    assert!(stats.wpm(200.2).is_nan(), "they typed nothing");

    // Placement requests.
    let rect = "[[0,0],[100,80]]";
    let screen = "[[0,0],[1440,875]]";
    let anchor = r#"{"displayID":1,"corner":"bottomRight","offset":[16,16]}"#;
    let requests = [
        "".to_string(),
        "{".to_string(),
        "[]".to_string(),
        "null".to_string(),
        r#"{"op":"bogus"}"#.to_string(),
        r#"{"frame":[[0,0],[1,1]]}"#.to_string(),
        r#"{"op":"clamp"}"#.to_string(),
        format!(r#"{{"op":"clamp","rect":{rect}}}"#),
        format!(r#"{{"op":"clamp","rect":[[0,0],[100]],"bounds":{screen}}}"#),
        format!(r#"{{"op":"clamp","rect":[[0,0],[100,80,1]],"bounds":{screen}}}"#),
        format!(
            r#"{{"op":"clamp","rect":{{"x":0,"y":0,"width":1,"height":1}},"bounds":{screen}}}"#
        ),
        format!(r#"{{"op":"clamp","rect":[[0,"0"],[100,80]],"bounds":{screen}}}"#),
        format!(r#"{{"op":"clamp","rect":[[2e9,0],[100,80]],"bounds":{screen}}}"#),
        format!(r#"{{"op":"clamp","rect":[[1e999,0],[100,80]],"bounds":{screen}}}"#),
        format!(r#"{{"op":"anchor","frame":{rect},"visible":{screen}}}"#),
        format!(r#"{{"op":"anchor","frame":{rect},"visible":{screen},"displayID":-1}}"#),
        format!(r#"{{"op":"anchor","frame":{rect},"visible":{screen},"displayID":4294967296}}"#),
        format!(r#"{{"op":"anchor","frame":{rect},"visible":{screen},"displayID":1.5}}"#),
        format!(
            r#"{{"op":"frame","anchor":{anchor},"size":[100,80],"visibleFrames":{{"1":{screen}}}}}"#
        ),
        format!(
            r#"{{"op":"frame","anchor":{anchor},"size":[100],"visibleFrames":{{"1":{screen}}},"mainID":1}}"#
        ),
        format!(
            r#"{{"op":"frame","anchor":{anchor},"size":[100,80],"visibleFrames":{{"main":{screen}}},"mainID":1}}"#
        ),
        format!(
            r#"{{"op":"frame","anchor":{anchor},"size":[100,80],"visibleFrames":[{screen}],"mainID":1}}"#
        ),
        format!(
            r#"{{"op":"frame","anchor":{},"size":[100,80],"visibleFrames":{{"1":{screen}}},"mainID":1}}"#,
            anchor.replace("bottomRight", "middle")
        ),
        format!(
            r#"{{"op":"frame","anchor":{},"size":[100,80],"visibleFrames":{{"1":{screen}}},"mainID":1}}"#,
            anchor.replace("[16,16]", "[16]")
        ),
        format!(
            r#"{{"op":"frame","anchor":{},"size":[100,80],"visibleFrames":{{"1":{screen}}},"mainID":1}}"#,
            anchor.replace("[16,16]", "[16,-3e9]")
        ),
        r#"{"op":"targetFrame","size":[100,80],"visibleFrames":{"1":[[0,0],[5e9,1]]}}"#.to_string(),
        format!(
            r#"{{"op":"targetFrame","size":[100,80],"visibleFrames":{{"1":{screen}}},"preferredID":"1"}}"#
        ),
        r#"{"op":"defaultFrame","size":[100,80]}"#.to_string(),
        format!(r#"{{"op":"isFullScreen","appWindowBounds":{rect},"screenFrame":{screen}}}"#),
        format!(
            r#"{{"op":"isFullScreen","appWindowBounds":[{rect},[[0,0]]],"screenFrame":{screen}}}"#
        ),
    ];
    for r in &requests {
        assert!(placement(r).is_none(), "accepted {r}");
    }
    assert!(unsafe { catav_placement(ptr::null()) }.is_null());
    assert!(unsafe { catav_placement(not_utf8.as_ptr()) }.is_null());
    // The same requests, well formed, are answered.
    assert!(
        placement(&format!(
            r#"{{"op":"clamp","rect":{rect},"bounds":{screen}}}"#
        ))
        .is_some()
    );
    assert!(
        placement(&format!(
            r#"{{"op":"frame","anchor":{anchor},"size":[100,80],"visibleFrames":{{"1":{screen}}},"mainID":1}}"#
        ))
        .is_some()
    );
}

fn placement(request: &str) -> Option<Value> {
    take(unsafe { catav_placement(c(request).as_ptr()) })
}

/// A rect as CoreGraphics' `Codable` writes a `CGRect`: `[[x, y], [width, height]]`.
fn rect_json(r: Rect) -> Value {
    json!([[r.origin.x, r.origin.y], [r.size.width, r.size.height]])
}

fn result(request: Value) -> Value {
    let reply = placement(&request.to_string()).unwrap_or_else(|| panic!("refused {request}"));
    reply["result"].clone()
}

#[test]
fn placement_answers_as_the_core() {
    let main = Rect::new(0.0, 0.0, 1440.0, 875.0);
    let left = Rect::new(-1920.0, -200.0, 1920.0, 1055.0);
    let frames = BTreeMap::from([(1, main), (7, left)]);
    let frames_json = json!({ "1": rect_json(main), "7": rect_json(left) });
    let size = Size::new(180.0, 155.0);
    let windows = [
        Rect::new(1200.0, 40.0, 180.0, 155.0),
        Rect::new(20.0, 700.0, 180.0, 155.0),
        Rect::new(-1900.0, 600.0, 240.0, 206.0),
        Rect::new(1400.0, -50.0, 180.0, 155.0),
        Rect::new(-100.0, 900.0, 2000.0, 1000.0),
    ];

    for w in windows {
        for (id, visible) in [(1, main), (7, left)] {
            let a = result(json!({
                "op": "anchor", "frame": rect_json(w), "visible": rect_json(visible), "displayID": id,
            }));
            let expected = Placement::anchor(&w, &visible, id);
            assert_eq!(a, serde_json::to_value(expected).unwrap());
            assert_eq!(serde_json::from_value::<CornerAnchor>(a).unwrap(), expected);
            assert_eq!(
                result(
                    json!({ "op": "clamp", "rect": rect_json(w), "bounds": rect_json(visible) })
                ),
                rect_json(Placement::clamp(&w, &visible))
            );
        }
        assert_eq!(
            result(
                json!({ "op": "defaultFrame", "size": [w.size.width, w.size.height], "mainVisible": rect_json(main) })
            ),
            rect_json(Placement::default_frame(w.size, &main))
        );
    }

    for corner in [
        ScreenCorner::TopLeft,
        ScreenCorner::TopRight,
        ScreenCorner::BottomLeft,
        ScreenCorner::BottomRight,
    ] {
        for display_id in [1, 7, 9] {
            let anchor = CornerAnchor {
                display_id,
                corner,
                offset: Vector::new(16.0, -40.0),
            };
            let anchor_json = serde_json::to_value(anchor).unwrap();
            for main_id in [1, 7] {
                assert_eq!(
                    result(json!({
                        "op": "frame", "anchor": anchor_json, "size": [180, 155],
                        "visibleFrames": frames_json, "mainID": main_id,
                    })),
                    rect_json(Placement::frame(&anchor, size, &frames, main_id))
                );
            }
            assert_eq!(
                result(json!({
                    "op": "targetFrame", "anchor": anchor_json, "size": [180, 155],
                    "visibleFrames": frames_json, "mainID": 9,
                })),
                rect_json(
                    Placement::target_frame(Some(&anchor), size, &frames, Some(9), None).unwrap()
                )
            );
        }
    }
    // No anchor: the preferred display's default corner, else the main one's; no displays: null.
    for (main_id, preferred) in [
        (Some(1), Some(7)),
        (Some(7), None),
        (None, Some(9)),
        (None, None),
    ] {
        let mut request =
            json!({ "op": "targetFrame", "size": [180, 155], "visibleFrames": frames_json });
        if let Some(id) = main_id {
            request["mainID"] = json!(id);
        }
        request["preferredID"] = json!(preferred);
        assert_eq!(
            result(request),
            rect_json(Placement::target_frame(None, size, &frames, main_id, preferred).unwrap())
        );
    }
    assert_eq!(
        result(
            json!({ "op": "targetFrame", "anchor": null, "size": [180, 155], "visibleFrames": {} })
        ),
        Value::Null
    );

    // Full screen: within 1 pt of the screen's frame.
    let screen = Rect::new(0.0, 0.0, 1440.0, 900.0);
    for bounds in [
        vec![],
        vec![Rect::new(0.0, 25.0, 1440.0, 875.0)],
        vec![
            Rect::new(100.0, 100.0, 400.0, 300.0),
            Rect::new(0.5, -1.0, 1439.0, 901.0),
        ],
        vec![Rect::new(1.5, 0.0, 1440.0, 900.0)],
    ] {
        let list: Vec<Value> = bounds.iter().copied().map(rect_json).collect();
        assert_eq!(
            result(
                json!({ "op": "isFullScreen", "appWindowBounds": list, "screenFrame": rect_json(screen) })
            ),
            json!(FullScreen::is_full_screen(&bounds, &screen))
        );
    }
}
