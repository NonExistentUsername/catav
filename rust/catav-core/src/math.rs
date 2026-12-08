//! `min`/`max` with fixed tie and NaN behavior, unlike `f64::min/max` on signed zeros and NaN:
//! deterministic; the golden traces pin it.

/// `y < x ? y : x`. Keeps `x` on a tie; a NaN `x` stays NaN, a NaN `y` loses.
#[inline]
pub fn min(x: f64, y: f64) -> f64 {
    if y < x { y } else { x }
}

/// `y >= x ? y : x`. Takes `y` on a tie; a NaN `x` stays NaN, a NaN `y` loses.
#[inline]
pub fn max(x: f64, y: f64) -> f64 {
    if y >= x { y } else { x }
}
