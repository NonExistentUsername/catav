//! The person's typing statistics and speed (the contract's "Stats"): a `StatsBook` and the
//! `TypingMetrics` behind one handle, fed each key as CatKit's `AppModel.handle` fed its store and
//! metrics. The shell keeps the file, the lock and the calendar; it hands over local days and
//! seconds and reads JSON back. Days are Gregorian; the file says so with its version
//! ([`STATS_FILE_VERSION`]).
//!
//! Counts only: a key's characters decide whether it typed a character, inside
//! [`catav_stats_record_key`], and are dropped there; neither the book nor the metrics hold them.

use crate::json;
use crate::{CatavKeyEvent, owned_c_string, utf8};
use catav_core::behavior::senses::stimulus::KeyInput;
use catav_core::behavior::typing_metrics::TypingMetrics;
use catav_core::input::key_event::KeyEventKind;
use catav_core::stats::{DayStats, LocalDay, StatsBook};
use serde_json::json;
use std::ffi::c_char;
use std::ptr;

/// A stats book and the typing speed. Not thread-safe: the shell's lock serializes the calls.
pub struct CatavStats {
    book: StatsBook,
    metrics: TypingMetrics,
}

/// # Safety
///
/// `stats` is NULL or a live handle, not used elsewhere during the call.
unsafe fn handle<'a>(stats: *mut CatavStats) -> Option<&'a mut CatavStats> {
    // SAFETY: the caller's contract.
    unsafe { stats.as_mut() }
}

/// # Safety
///
/// `stats` is NULL or a live handle.
unsafe fn shared<'a>(stats: *const CatavStats) -> Option<&'a CatavStats> {
    // SAFETY: the caller's contract.
    unsafe { stats.as_ref() }
}

/// The local day `year-month-day`, if it is a day of the Gregorian calendar in years 1…9999 (the
/// file's `"%04d-%02d-%02d"` keys).
fn local_day(year: i32, month: i32, day: i32) -> Option<LocalDay> {
    let d = LocalDay {
        year,
        month: u32::try_from(month).ok().filter(|m| (1..=12).contains(m))?,
        day: u32::try_from(day).ok().filter(|d| (1..=31).contains(d))?,
    };
    ((1..=9999).contains(&year) && LocalDay::from_epoch_days(d.to_epoch_days()) == d).then_some(d)
}

/// A stats file's book, if every day's numbers are within the bounds JSON numbers have
/// (`json::bounded`): a file 1.0.0 wrote never comes near them, and sums of bigger ones overflow.
fn book(json: &str) -> Option<StatsBook> {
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
        .all(|n| json::bounded(n).is_some())
    };
    book.all_days().iter().all(fits).then_some(book)
}

/// A book from a stats file (`StatsStore`'s JSON, as CatKit's store or [`catav_stats_to_json`]
/// wrote it), or an empty one for NULL, with no typing yet. NULL if the text isn't a stats file
/// or a number in it is beyond ±1e9. Free it with [`catav_stats_free`].
///
/// # Safety
///
/// `json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_stats_new(json: *const c_char) -> *mut CatavStats {
    let book = if json.is_null() {
        StatsBook::new()
    } else {
        // SAFETY: the caller's contract.
        match unsafe { utf8(json) }.and_then(book) {
            Some(book) => book,
            None => return ptr::null_mut(),
        }
    };
    Box::into_raw(Box::new(CatavStats {
        book,
        metrics: TypingMetrics::new(),
    }))
}

/// Frees a book. NULL is a no-op.
///
/// # Safety
///
/// `stats` is NULL or a handle from [`catav_stats_new`], not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_stats_free(stats: *mut CatavStats) {
    if !stats.is_null() {
        // SAFETY: made by `Box::into_raw` in `catav_stats_new`, freed once.
        drop(unsafe { Box::from_raw(stats) });
    }
}

/// A key at `at` (seconds, the clock [`catav_stats_wpm`] is asked on) on the local day
/// `year-month-day`. A press that isn't an auto-repeat counts toward the day's keys and active
/// time, and, if it types a character (`KeyEvent::produces_character`, from `characters`), toward
/// the typing speed; other events are ignored, as CatKit's `AppModel` did. `characters` are read
/// here and dropped (NULL or not UTF-8: none). Ignored for a kind that isn't one, a non-finite
/// `at` or a day that isn't one.
///
/// # Safety
///
/// `stats` is NULL or a live handle; `characters` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_stats_record_key(
    stats: *mut CatavStats,
    event: CatavKeyEvent,
    characters: *const c_char,
    year: i32,
    month: i32,
    day: i32,
    at: f64,
) {
    // SAFETY: the caller's contract.
    let Some(stats) = (unsafe { handle(stats) }) else {
        return;
    };
    let Some(day) = local_day(year, month, day).filter(|_| at.is_finite()) else {
        return;
    };
    if event.is_repeat || event.event_kind() != Some(KeyEventKind::Down) {
        return;
    }
    // The characters live only in this event, dropped at the end of the statement.
    // SAFETY: the caller's contract.
    let Some(key) = (unsafe { event.key_event(characters, at) }).map(|e| KeyInput::from_event(&e))
    else {
        return;
    };
    stats.book.record_key(day, at, key.types_text);
    stats.metrics.record(&key, at);
}

/// A typing-speed sample for the day `year-month-day` (`StatsBook::record_wpm`). Ignored unless
/// `wpm` is positive and at most 1e9 and the day is one.
///
/// # Safety
///
/// `stats` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_stats_record_wpm(
    stats: *mut CatavStats,
    wpm: f64,
    year: i32,
    month: i32,
    day: i32,
) {
    // SAFETY: the caller's contract.
    let Some(stats) = (unsafe { handle(stats) }) else {
        return;
    };
    if let (Some(day), Some(wpm)) = (local_day(year, month, day), json::bounded(wpm)) {
        stats.book.record_wpm(wpm, day);
    }
}

/// The typing speed at `now` (`TypingMetrics::wpm`: words per minute over the last minute of
/// active typing), on the keys' clock. NaN when there is none yet (fewer than 10 characters in
/// the minute), for a non-finite `now` or a NULL handle.
///
/// # Safety
///
/// `stats` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_stats_wpm(stats: *const CatavStats, now: f64) -> f64 {
    // SAFETY: the caller's contract.
    match unsafe { shared(stats) } {
        Some(stats) if now.is_finite() => stats.metrics.wpm(now).unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

/// What the menu shows on the local day `year-month-day`:
/// `{"today":Day,"week":[Day×7],"streak":n,"recap":Recap|null}`, where `Day` is the file's
/// `{"day","keys","activeSeconds","wpmSum","wpmCount","peakWPM"}` (zero-filled), `week` ends on
/// the day (oldest first), and `Recap` (Mondays, after a week with keys) is
/// `{"keys","previousWeekKeys","bestDay","averageWPM"}`, `averageWPM` null without samples.
/// NULL for a day that isn't one or a NULL handle. The caller frees it.
///
/// # Safety
///
/// `stats` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_stats_report(
    stats: *const CatavStats,
    year: i32,
    month: i32,
    day: i32,
) -> *mut c_char {
    // SAFETY: the caller's contract.
    let (Some(stats), Some(day)) = (unsafe { shared(stats) }, local_day(year, month, day)) else {
        return ptr::null_mut();
    };
    let book = &stats.book;
    let recap = book.recap(day).map(|r| {
        json!({
            "keys": r.keys,
            "previousWeekKeys": r.previous_week_keys,
            "bestDay": r.best_day,
            "averageWPM": r.average_wpm,
        })
    });
    let report = json!({
        "today": book.today(day),
        "week": book.week(day),
        "streak": book.streak(day),
        "recap": recap,
    });
    owned_c_string(&report.to_string())
}

/// The stats file version the bridge writes: the days are Gregorian dates (`LocalDay`). CatKit's
/// 1.0.0 wrote 1, its days named in the person's calendar, which the shell re-keys to Gregorian on
/// loading when that calendar isn't Gregorian. Both load here and in CatKit (neither reads it).
pub const STATS_FILE_VERSION: i64 = 2;

/// The book as a stats file, `{"days":[Day…],"version":2}` oldest first, keys sorted as CatKit
/// wrote them; CatKit's store loads it too. NULL for a NULL handle. The caller frees it.
///
/// # Safety
///
/// `stats` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_stats_to_json(stats: *const CatavStats) -> *mut c_char {
    // SAFETY: the caller's contract.
    match unsafe { shared(stats) } {
        Some(stats) => {
            let file = json!({ "version": STATS_FILE_VERSION, "days": stats.book.all_days() });
            owned_c_string(&file.to_string())
        }
        None => ptr::null_mut(),
    }
}

/// Empties the book (`StatsBook::reset`). The typing speed is the last minute's, kept, as
/// CatKit's reset left the metrics alone.
///
/// # Safety
///
/// `stats` is NULL or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_stats_reset(stats: *mut CatavStats) {
    // SAFETY: the caller's contract.
    if let Some(stats) = unsafe { handle(stats) } {
        stats.book.reset();
    }
}
