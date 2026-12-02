use catav_core::math::{max, min};

#[test]
fn min_keeps_first_on_tie() {
    assert_eq!(min(-0.0, 0.0).to_bits(), (-0.0f64).to_bits());
    assert_eq!(min(0.0, -0.0).to_bits(), 0.0f64.to_bits());
}

#[test]
fn max_takes_second_on_tie() {
    assert_eq!(max(-0.0, 0.0).to_bits(), 0.0f64.to_bits());
    assert_eq!(max(0.0, -0.0).to_bits(), (-0.0f64).to_bits());
}

#[test]
fn nan_handling_matches_swift() {
    assert!(min(f64::NAN, 1.0).is_nan());
    assert!(max(f64::NAN, 1.0).is_nan());
    assert_eq!(min(1.0, f64::NAN), 1.0);
    assert_eq!(max(1.0, f64::NAN), 1.0);
}
