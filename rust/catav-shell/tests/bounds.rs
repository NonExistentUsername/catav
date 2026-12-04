//! The input bounds both shells apply (`catav-ffi`'s, moved): non-finite or huge numbers are
//! refused so f32 op streams and the brain's integers cannot overflow.

use catav_shell::bounds::{
    MAX_ADVANCE_STEPS, MAX_NUMBER, MAX_POINTER, MAX_SCALE, MAX_SECONDS, MAX_WIDTH, bounded,
    scale_ok, time_ok, width_ok,
};

#[test]
fn bounds_are_the_ffis() {
    assert_eq!(MAX_WIDTH, 1e6);
    assert_eq!(MAX_SECONDS, 1e9);
    assert_eq!(MAX_POINTER, 1e6);
    assert_eq!(MAX_ADVANCE_STEPS, 10_000.0);
    assert_eq!(MAX_NUMBER, 1e9);
    assert!(time_ok(0.0) && time_ok(-1e9) && time_ok(1e9));
    assert!(!time_ok(f64::NAN) && !time_ok(f64::INFINITY) && !time_ok(1e9 + 1.0));
    assert_eq!(bounded(1e9), Some(1e9));
    assert_eq!(bounded(-1e9 - 1.0), None);
    assert_eq!(bounded(f64::NEG_INFINITY), None);
}

#[test]
fn widths_and_scales() {
    assert!(width_ok(240.0) && width_ok(MAX_WIDTH) && !width_ok(MAX_WIDTH * 1.5));
    assert!(!width_ok(0.0) && !width_ok(-1.0) && !width_ok(f64::NAN));
    assert!(scale_ok(1.0) && scale_ok(1.25) && scale_ok(MAX_SCALE));
    assert!(!scale_ok(0.0) && !scale_ok(MAX_SCALE * 2.0) && !scale_ok(f64::INFINITY));
}
