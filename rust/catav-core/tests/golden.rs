//! The golden harness: the 20 behavior traces in `tests/fixtures/golden` (recorded by Swift,
//! `BehaviorGoldenTests.swift`) against Rust's. The comparisons are the phase 1 gate:
//! byte-identical on macOS.
//!
//! Recording (overwrites the fixtures; only on a known-good baseline):
//! `CATAV_RECORD_GOLDEN=1 cargo test -p catav-core --test golden`. `CATAV_GOLDEN_OUT=<dir>`
//! records somewhere else.

mod support;

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use std::collections::BTreeSet;
use std::io::{Read, Write};
#[cfg(target_os = "macos")]
use std::path::PathBuf;
use support::scenarios::GoldenScenario;
use support::trace::{num, trace};

#[test]
fn num_matches_c_printf() {
    // Expected strings come from `/usr/bin/printf '%.17g\n' <value>`.
    let cases: [(f64, &str); 10] = [
        (2.0 / 3.0, "0.66666666666666663"),
        (1.38, "1.3799999999999999"),
        (0.05, "0.050000000000000003"),
        (4.0, "4"),
        (-3.0, "-3"),
        (0.0, "0"),
        (-0.0, "-0"),
        (1e-5, "1.0000000000000001e-05"),
        (0.0001, "0.0001"),
        (1e17, "1e+17"),
    ];
    for (v, expected) in cases {
        assert_eq!(num(v), expected, "num({v:?})");
    }
}

#[test]
fn trace_is_deterministic() {
    let s = GoldenScenario::by_name("typing");
    assert_eq!(trace(&s), trace(&s));
}

#[test]
fn every_fixture_has_a_scenario() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/golden");
    let stems: BTreeSet<String> = std::fs::read_dir(dir)
        .expect("fixtures directory")
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|n| n.strip_suffix(".trace.zlib").map(str::to_string))
        .collect();
    assert_eq!(stems.len(), 20);
    let names: BTreeSet<String> = GoldenScenario::names()
        .iter()
        .map(|n| n.to_string())
        .collect();
    assert_eq!(stems, names);
}

/// The Swift harness's rule: tokens are equal, or both parse as numbers within 1e-9.
fn same(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => (x - y).abs() <= 1e-9,
        _ => false,
    }
}

fn fixtures_dir() -> std::path::PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/golden").into()
}

fn inflate(name: &str, packed: &[u8]) -> String {
    let mut text = String::new();
    DeflateDecoder::new(packed)
        .read_to_string(&mut text)
        .unwrap_or_else(|e| panic!("{name}: cannot inflate fixture ({e})"));
    text
}

/// Writes `<name>.trace.zlib` (raw deflate, as the fixtures are) into `dir`.
fn record(name: &str, dir: &std::path::Path) {
    std::fs::create_dir_all(dir).unwrap();
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(trace(&GoldenScenario::by_name(name)).as_bytes())
        .unwrap();
    std::fs::write(
        dir.join(format!("{name}.trace.zlib")),
        enc.finish().unwrap(),
    )
    .unwrap();
}

fn recording_dir() -> Option<std::path::PathBuf> {
    if std::env::var("CATAV_RECORD_GOLDEN").as_deref() != Ok("1") {
        return None;
    }
    Some(
        std::env::var_os("CATAV_GOLDEN_OUT")
            .map(Into::into)
            .unwrap_or_else(fixtures_dir),
    )
}

/// The recorder writes what `check` compares: each scenario's trace, inflated, equals the
/// committed fixture's (the compressed bytes may differ between deflate implementations).
#[test]
#[cfg(target_os = "macos")]
fn the_recorder_reproduces_every_fixture() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("golden-recorded");
    let _ = std::fs::remove_dir_all(&dir);
    for name in GoldenScenario::names() {
        record(name, &dir);
        let file = format!("{name}.trace.zlib");
        let recorded = inflate(name, &std::fs::read(dir.join(&file)).unwrap());
        let committed = inflate(name, &std::fs::read(fixtures_dir().join(&file)).unwrap());
        assert!(recorded == committed, "{name}: recorded trace differs");
    }
}

fn check(name: &str, path: &str) {
    if let Some(dir) = recording_dir() {
        record(name, &dir);
        return;
    }
    let packed = std::fs::read(path).unwrap_or_else(|e| panic!("{name}: no fixture ({e})"));
    let recorded = inflate(name, &packed);
    let now = trace(&GoldenScenario::by_name(name));
    if cfg!(target_os = "macos") && recorded == now {
        return;
    }
    let a: Vec<&str> = recorded.split('\n').collect();
    let b: Vec<&str> = now.split('\n').collect();
    assert_eq!(
        a.len(),
        b.len(),
        "{name}: {} recorded ticks, now {}",
        a.len(),
        b.len()
    );
    for (n, (ra, rb)) in a.iter().zip(&b).enumerate() {
        if ra == rb {
            continue;
        }
        let ta: Vec<&str> = ra.split(' ').collect();
        let tb: Vec<&str> = rb.split(' ').collect();
        let i = ta
            .iter()
            .zip(&tb)
            .position(|(x, y)| !same(x, y))
            .unwrap_or(ta.len().min(tb.len()));
        let exact = cfg!(target_os = "macos");
        if !exact && i == ta.len().min(tb.len()) && ta.len() == tb.len() {
            continue; // only sub-1e-9 differences
        }
        if i == ta.len().min(tb.len()) && ta.len() == tb.len() {
            // Every token is within 1e-9, so find the first one that differs at all.
            let j = ta.iter().zip(&tb).position(|(x, y)| x != y).unwrap_or(0);
            panic!(
                "{name} tick {n} token {j}: recorded {}, now {} (differs by less than 1e-9; \
                 byte-identical output is required on macOS)",
                ta[j], tb[j]
            );
        }
        let tok = |t: &[&str]| t.get(i).map_or("∅".to_string(), |s| s.to_string());
        panic!(
            "{name} tick {n} token {i}: recorded {}, now {}",
            tok(&ta),
            tok(&tb)
        );
    }
}

macro_rules! golden {
    ($($test:ident => $name:literal),+ $(,)?) => {$(
        #[test]
        fn $test() {
            check(
                $name,
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/tests/fixtures/golden/",
                    $name,
                    ".trace.zlib"
                ),
            );
        }
    )+};
}

golden! {
    golden_typing => "typing",
    golden_zone => "zone",
    golden_delete_and_return => "deleteAndReturn",
    golden_shortcut_hold => "shortcutHold",
    golden_sleep_and_key_wake => "sleepAndKeyWake",
    golden_sleep_and_pointer_wake => "sleepAndPointerWake",
    golden_nap_now => "napNow",
    golden_petting => "petting",
    golden_secure_input => "secureInput",
    golden_break_reminder => "breakReminder",
    golden_drag => "drag",
    golden_forced_wave => "forcedWave",
    golden_forced_while_asleep => "forcedWhileAsleep",
    golden_bedtime_idle => "bedtimeIdle",
    golden_drowsy_actions => "drowsyActions",
    golden_reactions_off_paused => "reactionsOffPaused",
    golden_interruptions => "interruptions",
    golden_toggles_mid_state => "togglesMidState",
    golden_idle_long => "idleLong",
    golden_reset_transient => "resetTransient",
}
