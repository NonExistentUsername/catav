//! RA, the Mac's answers: each file in `tests/fixtures/answers/` is a log of the calls
//! MacShellTests' answer tests made to the core, recorded by `scripts/baseline/mac/record-answers.sh`
//! and replayed here through the C functions the Mac calls, so moving code between crates can't
//! touch what the Mac was told.
//!
//! A log is raw-deflated text, one JSON object a line: `{"args":[...],"call":"<C function>",
//! "result":...}`, keys sorted. Strings are verbatim (NULL is `null`), doubles that aren't finite
//! are `"nan"`, `"inf"` or `"-inf"`, a key is `{"code","flags_down","is_repeat","kind","modifiers"}`,
//! and a key's characters are recorded only as their kind (`none`, `control`, `function`, `text`),
//! never the text.
//!
//! The seven call logs can't be recorded again once the answer tests are gone, so a mismatch is
//! a regression to find, never a reason to re-record. The two files `catalog_mac.json` and
//! `desktop_form.txt` are different: the core recorded them, and they are re-recorded on purpose
//! (`CATAV_RECORD_ANSWERS=1 cargo test -p catav-ffi --test answers the_`) when a change is meant
//! to alter the catalog or the form. A catalog a log holds is therefore held to `catalog_mac.json`.

use catav_core::behavior::module_settings::ModuleSettings;
use catav_ffi::*;
use catav_shell::app::Desktop;
use flate2::read::DeflateDecoder;
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char};
use std::io::Read;
use std::ptr;

struct Call {
    name: String,
    args: Vec<Value>,
    result: Value,
}

/// `tests/fixtures/answers/<file>`, inflated, one call a line.
fn calls(file: &str) -> Vec<Call> {
    let path = format!(
        "{}/tests/fixtures/answers/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let packed = std::fs::read(&path).unwrap_or_else(|e| panic!("{file}: can't read {path}: {e}"));
    let mut text = String::new();
    DeflateDecoder::new(&packed[..])
        .read_to_string(&mut text)
        .unwrap_or_else(|e| panic!("{file}: can't inflate: {e}"));
    text.lines()
        .enumerate()
        .map(|(i, line)| {
            let mut v: Value = serde_json::from_str(line)
                .unwrap_or_else(|e| panic!("{file} line {}: not JSON: {e}", i + 1));
            let name = v["call"]
                .as_str()
                .unwrap_or_else(|| panic!("{file} line {}: no call", i + 1));
            Call {
                name: name.to_string(),
                args: v["args"].as_array().cloned().unwrap_or_default(),
                result: v["result"].take(),
            }
        })
        .collect()
}

/// What a call returned, in the log's own terms.
enum Answer {
    Text(Option<String>),
    Bool(bool),
    Int(i64),
    Double(f64),
    /// A call that returns nothing.
    Nothing,
    /// A book's ordinal, or `None` for NULL.
    Book(Option<usize>),
}

fn double_arg(v: &Value) -> f64 {
    match v {
        Value::String(s) => match s.as_str() {
            "nan" => f64::NAN,
            "inf" => f64::INFINITY,
            "-inf" => f64::NEG_INFINITY,
            other => panic!("not a double: {other}"),
        },
        _ => v.as_f64().expect("a double"),
    }
}

fn int_arg(v: &Value) -> i64 {
    v.as_i64().expect("an int")
}

/// The string argument as a C string, or NULL.
fn text_arg(v: &Value) -> Option<CString> {
    v.as_str()
        .map(|s| CString::new(s).expect("no NUL in a recorded string"))
}

fn ptr_of(c: &Option<CString>) -> *const c_char {
    c.as_ref().map_or(ptr::null(), |c| c.as_ptr())
}

/// A returned string, freed; `None` for NULL.
fn take(p: *mut c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(p) }
        .to_str()
        .expect("UTF-8")
        .to_string();
    unsafe { catav_string_free(p) };
    Some(text)
}

/// The live book an argument names, by ordinal; panics when there is none.
fn book(books: &[*mut CatavStats], what: &str, i: usize, call: &Call) -> *mut CatavStats {
    let k = call.args[0].as_u64().map(|k| k as usize);
    match k.and_then(|k| books.get(k)) {
        Some(b) if !b.is_null() => *b,
        _ => panic!(
            "{what} call {i} ({}): no live book {}",
            call.name, call.args[0]
        ),
    }
}

/// The key a recorded one describes.
fn key_arg(v: &Value) -> CatavKeyEvent {
    CatavKeyEvent {
        kind: v["kind"].as_u64().expect("a kind") as u8,
        flags_down: v["flags_down"].as_bool().expect("a bool"),
        code: v["code"].as_u64().expect("a code") as u16,
        is_repeat: v["is_repeat"].as_bool().expect("a bool"),
        modifiers: v["modifiers"].as_u64().expect("modifiers") as u8,
    }
}

/// A string of the recorded characters' kind; only the kind decides what the core does.
fn characters_arg(v: &Value) -> CString {
    CString::new(match v.as_str().expect("a characters kind") {
        "none" => "",
        "control" => "\u{1}",
        "function" => "\u{F700}",
        "text" => "a",
        other => panic!("not a characters kind: {other}"),
    })
    .expect("no NUL")
}

/// Makes one call through the C ABI; `None` when the call isn't known.
fn make(what: &str, i: usize, call: &Call, books: &mut Vec<*mut CatavStats>) -> Option<Answer> {
    let a = &call.args;
    let text = |i: usize| text_arg(&a[i]);
    Some(match call.name.as_str() {
        "catav_catalog_json" => Answer::Text(take(catav_catalog_json())),
        "catav_theme_options_json" => Answer::Text(take(catav_theme_options_json())),
        "catav_theme_palette_json" => {
            Answer::Text(take(unsafe { catav_theme_palette_json(ptr_of(&text(0))) }))
        }
        "catav_settings_load" => {
            Answer::Text(take(unsafe { catav_settings_load(ptr_of(&text(0))) }))
        }
        "catav_settings_save" => {
            Answer::Text(take(unsafe { catav_settings_save(ptr_of(&text(0))) }))
        }
        "catav_senses_wanted" => {
            Answer::Text(take(unsafe { catav_senses_wanted(ptr_of(&text(0))) }))
        }
        "catav_placement" => Answer::Text(take(unsafe { catav_placement(ptr_of(&text(0))) })),
        "catav_is_bedtime" => {
            Answer::Bool(unsafe { catav_is_bedtime(ptr_of(&text(0)), int_arg(&a[1]) as i32) })
        }
        "catav_demo_key_code" => Answer::Int(i64::from(catav_demo_key_code(int_arg(&a[0]) as u32))),
        "catav_keyboard_json" => Answer::Text(take(catav_keyboard_json(int_arg(&a[0]) as u8))),
        "catav_backlight_should_report" => Answer::Bool(catav_backlight_should_report(
            int_arg(&a[0]) as u8,
            double_arg(&a[1]),
            a[2].as_bool().expect("a bool"),
            double_arg(&a[3]),
        )),
        "catav_audio_classify" => Answer::Text(take(unsafe {
            catav_audio_classify(ptr_of(&text(0)), ptr_of(&text(1)))
        })),
        "catav_stats_new" => {
            let stats = unsafe { catav_stats_new(ptr_of(&text(0))) };
            if stats.is_null() {
                Answer::Book(None)
            } else {
                books.push(stats);
                Answer::Book(Some(books.len() - 1))
            }
        }
        "catav_stats_free" => {
            let stats = book(books, what, i, call);
            unsafe { catav_stats_free(stats) };
            books[a[0].as_u64().unwrap() as usize] = ptr::null_mut();
            Answer::Nothing
        }
        "catav_stats_reset" => {
            unsafe { catav_stats_reset(book(books, what, i, call)) };
            Answer::Nothing
        }
        "catav_stats_record_key" => {
            let characters = characters_arg(&a[2]);
            unsafe {
                catav_stats_record_key(
                    book(books, what, i, call),
                    key_arg(&a[1]),
                    characters.as_ptr(),
                    int_arg(&a[3]) as i32,
                    int_arg(&a[4]) as i32,
                    int_arg(&a[5]) as i32,
                    double_arg(&a[6]),
                )
            };
            Answer::Nothing
        }
        "catav_stats_record_wpm" => {
            unsafe {
                catav_stats_record_wpm(
                    book(books, what, i, call),
                    double_arg(&a[1]),
                    int_arg(&a[2]) as i32,
                    int_arg(&a[3]) as i32,
                    int_arg(&a[4]) as i32,
                )
            };
            Answer::Nothing
        }
        "catav_stats_wpm" => Answer::Double(unsafe {
            catav_stats_wpm(book(books, what, i, call), double_arg(&a[1]))
        }),
        "catav_stats_report" => Answer::Text(take(unsafe {
            catav_stats_report(
                book(books, what, i, call),
                int_arg(&a[1]) as i32,
                int_arg(&a[2]) as i32,
                int_arg(&a[3]) as i32,
            )
        })),
        "catav_stats_to_json" => Answer::Text(take(unsafe {
            catav_stats_to_json(book(books, what, i, call))
        })),
        _ => return None,
    })
}

impl std::fmt::Display for Answer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Answer::Text(Some(t)) => write!(f, "{t:?}"),
            Answer::Text(None) => write!(f, "null"),
            Answer::Bool(b) => write!(f, "{b:?}"),
            Answer::Int(i) => write!(f, "{i:?}"),
            Answer::Double(d) => write!(f, "{d:?}"),
            Answer::Nothing => write!(f, "null"),
            Answer::Book(Some(k)) => write!(f, "{k}"),
            Answer::Book(None) => write!(f, "null"),
        }
    }
}

/// Whether the call's answer is the recorded one, exactly: strings byte for byte, doubles bit for
/// bit (NaN with NaN).
fn same(recorded: &Value, now: &Answer) -> bool {
    match now {
        Answer::Text(t) => match (recorded, t) {
            (Value::Null, None) => true,
            (Value::String(r), Some(t)) => r == t,
            _ => false,
        },
        Answer::Bool(b) => recorded.as_bool() == Some(*b),
        Answer::Int(i) => recorded.as_i64() == Some(*i),
        Answer::Double(d) => {
            let r = double_arg(recorded);
            (r.is_nan() && d.is_nan()) || r.to_bits() == d.to_bits()
        }
        Answer::Nothing => recorded.is_null(),
        Answer::Book(k) => {
            recorded.as_u64().map(|r| r as usize) == *k && (k.is_some() != recorded.is_null())
        }
    }
}

/// How the recorded result reads in a mismatch message.
fn recorded_text(recorded: &Value) -> String {
    match recorded {
        Value::String(s) if matches!(s.as_str(), "nan" | "inf" | "-inf") => {
            format!("{:?}", double_arg(recorded))
        }
        Value::String(s) => format!("{s:?}"),
        Value::Number(n) if n.is_f64() => format!("{:?}", n.as_f64().unwrap()),
        other => other.to_string(),
    }
}

/// The result a call is held to. A logged catalog is held to `catalog_mac.json`, not the log's
/// copy: that file is re-recorded on purpose when the catalog changes, and the log never is.
fn recorded_result(call: &Call) -> Value {
    if call.name == "catav_catalog_json" {
        let file = "catalog_mac.json";
        let path = fixture(file);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{file}: can't read {path}: {e}"));
        return Value::String(text);
    }
    call.result.clone()
}

/// Makes each call through the C ABI, in order, and asserts its result; returns the count of each
/// call by name.
fn replay_calls(what: &str, calls: &[Call]) -> BTreeMap<String, usize> {
    assert!(!calls.is_empty(), "{what}: no calls");
    let mut counts = BTreeMap::new();
    let mut books: Vec<*mut CatavStats> = Vec::new();
    for (i, call) in calls.iter().enumerate() {
        let Some(now) = make(what, i, call, &mut books) else {
            panic!("{what} call {i}: unknown call {}", call.name);
        };
        let recorded = recorded_result(call);
        assert!(
            same(&recorded, &now),
            "{what} call {i} ({}): recorded {}, now {now}",
            call.name,
            recorded_text(&recorded),
        );
        *counts.entry(call.name.clone()).or_insert(0) += 1;
    }
    for stats in books.into_iter().filter(|b| !b.is_null()) {
        unsafe { catav_stats_free(stats) };
    }
    counts
}

fn replay(file: &str) -> BTreeMap<String, usize> {
    replay_calls(file, &calls(file))
}

#[test]
fn bedtime_and_senses_answer_as_recorded() {
    let n = replay("bedtime_senses.calls.zlib");
    assert_eq!(n["catav_catalog_json"], 1);
    assert_eq!(n["catav_is_bedtime"], 7560);
    assert_eq!(n["catav_senses_wanted"], 324);
    assert_eq!(n["catav_backlight_should_report"], 30);
    assert_eq!(n["catav_audio_classify"], 15);
}

/// A logged catalog is checked against `catalog_mac.json`: a log whose own copy differs passes,
/// and the held-to text is the file's.
#[test]
fn a_logged_catalog_is_held_to_the_catalog_file() {
    let call = Call {
        name: "catav_catalog_json".into(),
        args: vec![],
        result: Value::String("an older catalog".into()),
    };
    let n = replay_calls("one catalog", std::slice::from_ref(&call));
    assert_eq!(n["catav_catalog_json"], 1);
    let file = std::fs::read_to_string(fixture("catalog_mac.json")).expect("the catalog file");
    assert_eq!(recorded_result(&call), Value::String(file));
}

#[test]
#[should_panic(expected = "call 0 (catav_is_bedtime): recorded true, now false")]
fn a_wrong_answer_fails_the_replay() {
    // Default settings at 06:09 (minute 369): not bedtime.
    let wrong = Call {
        name: "catav_is_bedtime".into(),
        args: vec![Value::String("{}".into()), Value::from(369)],
        result: Value::Bool(true),
    };
    replay_calls("wrong", &[wrong]);
}

#[test]
#[should_panic(expected = "unknown call catav_nothing")]
fn an_unknown_call_fails_the_replay() {
    let unknown = Call {
        name: "catav_nothing".into(),
        args: vec![],
        result: Value::Null,
    };
    replay_calls("unknown", &[unknown]);
}

#[test]
#[should_panic(expected = "no calls")]
fn an_empty_log_fails_the_replay() {
    replay_calls("empty", &[]);
}

#[test]
fn placement_answers_as_recorded() {
    let n = replay("placement.calls.zlib");
    assert_eq!(n["catav_placement"], 14_743);
}

#[test]
fn full_screen_answers_as_recorded() {
    let n = replay("full_screen.calls.zlib");
    assert_eq!(n["catav_placement"], 244);
}

#[test]
fn keyboards_answer_as_recorded() {
    let n = replay("keyboard.calls.zlib");
    assert_eq!(n["catav_keyboard_json"], 3);
}

#[test]
fn us_labels_answer_as_recorded() {
    let n = replay("us_labels.calls.zlib");
    assert_eq!(n["catav_keyboard_json"], 1);
}

#[test]
fn typing_speed_answers_as_recorded() {
    let n = replay("wpm.calls.zlib");
    assert_eq!(n["catav_stats_new"], 1);
    assert_eq!(n["catav_stats_record_key"], 6000);
    assert_eq!(n["catav_stats_wpm"], 30_000);
    assert_eq!(n["catav_stats_free"], 1);
}

#[test]
fn character_stand_ins_type_as_their_kind() {
    use catav_core::input::key_event::{KeyEvent, KeyEventKind};
    use catav_core::keyboard::key_code::KeyCode;
    for (kind, types) in [
        ("none", false),
        ("control", false),
        ("function", false),
        ("text", true),
    ] {
        let mut event = KeyEvent::new(KeyEventKind::Down, KeyCode(0), 0.0);
        event.characters = characters_arg(&Value::from(kind))
            .into_string()
            .expect("UTF-8");
        assert_eq!(event.produces_character(), types, "{kind}");
    }
}

#[test]
#[should_panic(expected = "recorded 42.0, now NaN")]
fn a_nan_answer_matches_only_nan() {
    // An empty book has no typing speed to report.
    let log = [
        Call {
            name: "catav_stats_new".into(),
            args: vec![Value::Null],
            result: Value::from(0),
        },
        Call {
            name: "catav_stats_wpm".into(),
            args: vec![Value::from(0), Value::from(0.0)],
            result: Value::from(42.0),
        },
    ];
    replay_calls("nan", &log);
}

#[test]
#[should_panic(expected = "call 0 (catav_stats_reset): no live book 3")]
fn a_call_on_a_book_that_isnt_live_fails_the_replay() {
    let log = [Call {
        name: "catav_stats_reset".into(),
        args: vec![Value::from(3)],
        result: Value::Null,
    }];
    replay_calls("books", &log);
}

#[test]
fn recorded_days_answer_as_recorded() {
    let n = replay("days.calls.zlib");
    assert_eq!(n["catav_stats_new"], 1);
    assert_eq!(n["catav_stats_record_key"], 8001);
    assert_eq!(n["catav_stats_record_wpm"], 263);
    assert_eq!(n["catav_stats_report"], 518);
    assert_eq!(n["catav_stats_to_json"], 4);
    assert_eq!(n["catav_stats_reset"], 1);
    assert_eq!(n["catav_stats_free"], 1);
}

/// `tests/fixtures/answers/<file>`'s path.
fn fixture(file: &str) -> String {
    format!(
        "{}/tests/fixtures/answers/{file}",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// Holds `now` to the text recorded in `file`; `CATAV_RECORD_ANSWERS=1` writes it instead.
fn as_recorded(file: &str, now: &str) {
    let path = fixture(file);
    if std::env::var("CATAV_RECORD_ANSWERS").as_deref() == Ok("1") {
        std::fs::write(&path, now).unwrap_or_else(|e| panic!("{file}: can't write {path}: {e}"));
        return;
    }
    let recorded =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{file}: can't read {path}: {e}"));
    assert!(
        recorded == now,
        "{file} differs from what the core answers now. Recorded from the Mac's catalog and the \
         desktop's form before the code moved; find what changed (CATAV_RECORD_ANSWERS=1 writes \
         it again, only for a change meant to alter the answer)."
    );
}

/// The Mac's catalog, byte for byte: `catalog_mac.json` is the string `catav_catalog_json()`
/// returns, with no newline after it.
#[test]
fn the_catalog_is_as_recorded() {
    let now = take(catav_catalog_json()).expect("a catalog");
    as_recorded("catalog_mac.json", &now);
}

/// The desktop's Settings form (its sections with the shipping availability) as `{:#?}` prints it.
#[test]
fn the_desktop_form_is_as_recorded() {
    let now = format!(
        "{:#?}\n",
        Desktop::new().sections(&ModuleSettings::default())
    );
    as_recorded("desktop_form.txt", &now);
}
