//! The bounds on numbers the shells hand the core (moved from `catav-ffi`'s `cat.rs` and
//! `json.rs`): a non-finite or huge number is refused, so the f32s of the op stream and the
//! brain's integers cannot overflow. The desktop sees OS values and a hand-editable settings
//! file, so it needs them as much as the Mac's bridge does.

/// The most steps one `advance` takes: more is refused rather than run (a portrait is 18).
pub const MAX_ADVANCE_STEPS: f64 = 10_000.0;
/// Times beyond ±this many seconds are refused like non-finite ones: they would overflow the f32s
/// of the op stream, which the Mac's reader refuses whole.
pub const MAX_SECONDS: f64 = 1e9;
/// A pointer beyond ±this many canvas units (the canvas is 200 x 172) is sent as none.
pub const MAX_POINTER: f64 = 1e6;
/// The widest view, in points, a driver accepts.
pub const MAX_WIDTH: f64 = 1e6;
/// The largest backing scale a driver accepts: beyond any display's (Windows goes to 5).
pub const MAX_SCALE: f64 = 16.0;
/// The largest number taken from JSON or a settings file. No setting comes near it (they are
/// seconds, minutes, degrees and levels), nor a screen's points or a day's typing counts, and
/// the brain turns some settings into integers, so a bigger one is refused.
pub const MAX_NUMBER: f64 = 1e9;

/// Whether `now` is a time the core takes: finite, within ±[`MAX_SECONDS`].
pub fn time_ok(now: f64) -> bool {
    now.is_finite() && now.abs() <= MAX_SECONDS
}

/// `n` if it is finite and within ±[`MAX_NUMBER`] (settings, placement's points, stats' counts).
pub fn bounded(n: f64) -> Option<f64> {
    (n.is_finite() && n.abs() <= MAX_NUMBER).then_some(n)
}

/// Whether `pt` is a view width a driver takes: positive, finite, at most [`MAX_WIDTH`].
pub fn width_ok(pt: f64) -> bool {
    pt.is_finite() && pt > 0.0 && pt <= MAX_WIDTH
}

/// Whether `scale` is a backing scale a driver takes: positive, finite, at most [`MAX_SCALE`].
pub fn scale_ok(scale: f64) -> bool {
    scale.is_finite() && scale > 0.0 && scale <= MAX_SCALE
}
