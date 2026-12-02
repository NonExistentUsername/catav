//! Swift's free `min`/`max`, exactly. They differ from `f64::min/max` on signed zeros and NaN.

/// Swift: `y < x ? y : x`. Keeps `x` on a tie; a NaN `x` stays NaN, a NaN `y` loses.
#[inline]
pub fn min(x: f64, y: f64) -> f64 {
    if y < x { y } else { x }
}

/// Swift: `y >= x ? y : x`. Takes `y` on a tie; a NaN `x` stays NaN, a NaN `y` loses.
#[inline]
pub fn max(x: f64, y: f64) -> f64 {
    if y >= x { y } else { x }
}
