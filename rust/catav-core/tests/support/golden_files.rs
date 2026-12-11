//! How a recorded trace is stored and compared: raw deflate files, and the comparison rule
//! the golden traces are held to.

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use std::io::{Read, Write};

/// The comparison rule: tokens are equal, or both parse as numbers within 1e-9.
pub fn same(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => (x - y).abs() <= 1e-9,
        _ => false,
    }
}

/// A trace as the fixtures store it: raw deflate.
pub fn deflate(text: &str) -> Vec<u8> {
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(text.as_bytes()).unwrap();
    enc.finish().unwrap()
}

pub fn inflate(name: &str, packed: &[u8]) -> String {
    let mut text = String::new();
    DeflateDecoder::new(packed)
        .read_to_string(&mut text)
        .unwrap_or_else(|e| panic!("{name}: cannot inflate fixture ({e})"));
    text
}

/// Panics unless `now` matches `recorded`: byte-identical on macOS, within 1e-9 a token elsewhere.
pub fn assert_same_trace(name: &str, recorded: &str, now: &str) {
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
