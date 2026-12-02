//! `CatKitTests/StrokeDetectorTests.swift`.

use catav_core::behavior::stroke_detector::StrokeDetector;
use catav_core::geom::Point;

#[test]
fn three_reversals_in_window_is_stroke() {
    let mut s = StrokeDetector::new();
    let xs = [0.0, 10.0, 0.0, 10.0, 0.0];
    let mut result = false;
    for (i, x) in xs.iter().enumerate() {
        result = s.add(Point::new(100.0 + x, 60.0), true, i as f64 * 0.2);
    }
    assert!(result);
}

#[test]
fn slow_wiggle_is_not_stroke() {
    let mut s = StrokeDetector::new();
    let xs = [0.0, 10.0, 0.0, 10.0, 0.0, 10.0];
    let mut any = false;
    for (i, x) in xs.iter().enumerate() {
        any = any || s.add(Point::new(100.0 + x, 60.0), true, i as f64 * 1.0);
    }
    assert!(!any);
}

#[test]
fn pointer_off_cat_is_not_stroke() {
    let mut s = StrokeDetector::new();
    let xs = [0.0, 10.0, 0.0, 10.0, 0.0];
    let mut any = false;
    for (i, x) in xs.iter().enumerate() {
        any = any || s.add(Point::new(100.0 + x, 60.0), false, i as f64 * 0.2);
    }
    assert!(!any);
}

#[test]
fn tiny_jitter_is_not_stroke() {
    let mut s = StrokeDetector::new();
    let mut any = false;
    for i in 0..20 {
        let x = if i % 2 == 0 { 0.0 } else { 0.8 };
        any = any || s.add(Point::new(100.0 + x, 60.0), true, f64::from(i) * 0.05);
    }
    assert!(!any);
}
