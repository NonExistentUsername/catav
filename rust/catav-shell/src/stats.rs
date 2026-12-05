//! The person's typing statistics and speed (moved from `catav-ffi`'s `stats.rs`): a `StatsBook`
//! and the `TypingMetrics` together, fed each key as CatKit's `AppModel.handle` fed its store and
//! metrics. The shell keeps the file, the lock and the calendar; it hands over local days and
//! seconds. Days are Gregorian; the file says so with its version (`StatsBook::FILE_VERSION`).
//! The Mac's re-keying of CatKit 1.0.0 files written in another calendar stays in the Mac shell.
//!
//! Counts only: a key's characters decide whether it typed a character inside
//! [`StatsTracker::record_key`], and are not kept; neither the book nor the metrics hold them.

use crate::bounds::bounded;
use catav_core::behavior::senses::stimulus::KeyInput;
use catav_core::behavior::typing_metrics::TypingMetrics;
use catav_core::input::key_event::{KeyEvent, KeyEventKind};
use catav_core::platform::Platform;
use catav_core::stats::{DayStats, LocalDay, StatsBook, WeeklyRecap};

/// The local day `year-month-day`, if it is a day of the Gregorian calendar in years 1…9999 (the
/// file's `"%04d-%02d-%02d"` keys).
pub fn local_day(year: i32, month: i32, day: i32) -> Option<LocalDay> {
    let d = LocalDay {
        year,
        month: u32::try_from(month).ok()?,
        day: u32::try_from(day).ok()?,
    };
    is_day(d).then_some(d)
}

/// Whether `d` is a day of the Gregorian calendar in years 1…9999.
pub fn is_day(d: LocalDay) -> bool {
    (1..=12).contains(&d.month)
        && (1..=31).contains(&d.day)
        && (1..=9999).contains(&d.year)
        && LocalDay::from_epoch_days(d.to_epoch_days()) == d
}

/// What the menu shows on a day.
#[derive(Clone, PartialEq, Debug)]
pub struct Report {
    /// The day's counts (zero-filled).
    pub today: DayStats,
    /// The seven days ending on the day, oldest first.
    pub week: Vec<DayStats>,
    pub streak: i64,
    /// Mondays, after a week with keys.
    pub recap: Option<WeeklyRecap>,
}

/// One bar of the menu's "This Week" chart.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bar {
    /// The weekday, short ("Tue").
    pub label: &'static str,
    /// The day's keys, never below 0.
    pub keys: i64,
    /// The last bar, the day itself.
    pub today: bool,
}

impl Report {
    /// The week's seven bars, oldest first, the last the day itself (the Mac's `WeekChart`); a
    /// day's keys below 0 (a file's) drawn as 0.
    pub fn bars(&self) -> [Bar; 7] {
        std::array::from_fn(|i| {
            let day = self.week.get(i);
            Bar {
                label: day.and_then(|d| weekday_short(&d.day)).unwrap_or(""),
                keys: day.map_or(0, |d| d.keys.max(0)),
                today: i == 6,
            }
        })
    }
}

/// The weekday of a stats day key ("2026-12-04"), short: "Fri"; `None` if the text isn't a
/// day of the Gregorian calendar (the Mac's `Format.weekday`).
pub fn weekday_short(day: &str) -> Option<&'static str> {
    let mut parts = day.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    let day = local_day(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)?;
    ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
        .get(day.weekday() as usize - 1)
        .copied()
}

/// A count with its thousands grouped by commas: 8020 → "8,020" (the Mac's `Format.count`).
pub fn format_count(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A typing speed, rounded; "—" when there is none or it isn't above 0 (`Format.wpm`).
pub fn format_wpm(wpm: Option<f64>) -> String {
    match wpm {
        Some(v) if v.is_finite() && v > 0.0 => format!("{}", v.round() as i64),
        _ => "—".to_string(),
    }
}

/// The Monday recap's line: "8,020 keys · +12% · 41 wpm"; the change only with a week before
/// it, the speed only with samples (the Mac's `RecapCard`).
pub fn recap_line(r: &WeeklyRecap) -> String {
    let mut line = format!("{} keys", format_count(r.keys));
    if r.previous_week_keys > 0 {
        let change = (r.keys - r.previous_week_keys) as f64 / r.previous_week_keys as f64;
        let sign = if change >= 0.0 { "+" } else { "−" };
        line.push_str(&format!(" · {sign}{:.0}%", (change * 100.0).abs()));
    }
    if let Some(wpm) = r.average_wpm {
        line.push_str(&format!(" · {} wpm", wpm.round() as i64));
    }
    line
}

/// A stats book and the typing speed. Not thread-safe: the shell's lock serializes the calls.
#[derive(Debug, Default)]
pub struct StatsTracker {
    book: StatsBook,
    metrics: TypingMetrics,
    /// Whose rule says a key typed a character (`KeyEvent::produces_character_on`): on Windows
    /// and Linux, AltGr text counts.
    platform: Platform,
}

impl StatsTracker {
    /// An empty book, with no typing yet, on the Mac.
    pub fn new() -> StatsTracker {
        StatsTracker::default()
    }

    /// Keys from now on read on `platform` (the Mac unless set).
    pub fn set_platform(&mut self, platform: Platform) {
        self.platform = platform;
    }

    /// A book from a stats file (`StatsBook::to_json`, or CatKit's), with no typing yet; `None`
    /// if the text isn't a stats file or a day's number is beyond ±1e9 (a file 1.0.0 wrote never
    /// comes near it, and sums of bigger ones overflow).
    pub fn from_json(json: &str) -> Option<StatsTracker> {
        let book = StatsBook::from_json(json).ok()?;
        let fits = |d: &DayStats| {
            [
                d.keys as f64,
                d.active_seconds,
                d.wpm_sum,
                d.wpm_count as f64,
                d.peak_wpm,
            ]
            .into_iter()
            .all(|n| bounded(n).is_some())
        };
        book.all_days().iter().all(fits).then(|| StatsTracker {
            book,
            ..StatsTracker::default()
        })
    }

    /// The book as a stats file (`StatsBook::to_json`), `{"days":[Day…],"version":2}`.
    pub fn to_json(&self) -> String {
        self.book.to_json()
    }

    /// A key at `at` (seconds, the clock [`StatsTracker::wpm`] is asked on) on the local day
    /// `day`. A press that isn't an auto-repeat counts toward the day's keys and active time,
    /// and, if it types a character (`KeyEvent::produces_character_on` the tracker's platform),
    /// toward the typing speed;
    /// other events are ignored, as CatKit's `AppModel` did, and so are a time that isn't finite
    /// and a day that isn't one. The characters are read here and not kept.
    pub fn record_key(&mut self, e: &KeyEvent, day: LocalDay, at: f64) {
        if !at.is_finite() || !is_day(day) || e.is_repeat || e.kind != KeyEventKind::Down {
            return;
        }
        let key = KeyInput::from_event_on(e, self.platform);
        self.book.record_key(day, at, key.types_text);
        self.metrics.record(&key, at);
    }

    /// A typing-speed sample for `day` (`StatsBook::record_wpm`). Ignored unless `wpm` is
    /// finite and within ±1e9 and the day is one.
    pub fn record_wpm(&mut self, wpm: f64, day: LocalDay) {
        if let (true, Some(wpm)) = (is_day(day), bounded(wpm)) {
            self.book.record_wpm(wpm, day);
        }
    }

    /// The typing speed at `now` (`TypingMetrics::wpm`: words per minute over the last minute of
    /// active typing), on the keys' clock; `None` when there is none yet (fewer than 10
    /// characters in the minute) or `now` isn't finite.
    pub fn wpm(&self, now: f64) -> Option<f64> {
        if now.is_finite() {
            self.metrics.wpm(now)
        } else {
            None
        }
    }

    /// What the menu shows on `day`; `None` for a day that isn't one.
    pub fn report(&self, day: LocalDay) -> Option<Report> {
        if !is_day(day) {
            return None;
        }
        Some(Report {
            today: self.book.today(day),
            week: self.book.week(day),
            streak: self.book.streak(day),
            recap: self.book.recap(day),
        })
    }

    /// Empties the book (`StatsBook::reset`). The typing speed is the last minute's, kept, as
    /// CatKit's reset left the metrics alone.
    pub fn reset(&mut self) {
        self.book.reset();
    }

    pub fn book(&self) -> &StatsBook {
        &self.book
    }
}
