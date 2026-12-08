//! `RGBA`, the color type of the palette and the display list.

use catav_core::math;

/// sRGB color with alpha.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RGBA {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl RGBA {
    /// From `0xRRGGBB` and an alpha.
    pub fn hex(hex: u32, alpha: f64) -> RGBA {
        RGBA {
            r: ((hex >> 16) & 0xFF) as f64 / 255.0,
            g: ((hex >> 8) & 0xFF) as f64 / 255.0,
            b: (hex & 0xFF) as f64 / 255.0,
            a: alpha,
        }
    }

    /// A gray from `white` and an alpha: the value is used as sRGB as it is.
    pub fn white(white: f64, alpha: f64) -> RGBA {
        RGBA {
            r: white,
            g: white,
            b: white,
            a: alpha,
        }
    }

    /// What `CGColor(gray:alpha:)` is in an sRGB context. Its space is CG's Generic Gray, whose
    /// curve is γ 1.8 (with a linear toe), so the value is linearized with that curve and
    /// encoded with sRGB's: 0.5 becomes 0.5723 (146/255). 0 and 1 stay exact. Pinned against CG
    /// in `tests/primitives.rs`.
    pub fn gray(white: f64, alpha: f64) -> RGBA {
        if white <= 0.0 || white >= 1.0 {
            return RGBA::white(white, alpha);
        }
        let encoded = linear_to_srgb(generic_to_linear(white));
        RGBA::white(math::min(math::max(encoded, 0.0), 1.0), alpha)
    }

    /// `CAGradientLayer`'s blend of two stops at `t` (0 … 1): CA converts the colors to Generic
    /// RGB (Apple's γ 1.8 profile), blends there, and converts back to sRGB. Alpha blends
    /// linearly. Pinned against CA in `tests/primitives.rs` (`gradient_*`).
    pub fn gradient_mix(a: RGBA, b: RGBA, t: f64) -> RGBA {
        let (ga, gb) = (to_generic_rgb(a), to_generic_rgb(b));
        let g = [0, 1, 2].map(|i| ga[i] + (gb[i] - ga[i]) * t);
        let [r, gr, bl] = from_generic_rgb(g);
        RGBA {
            r,
            g: gr,
            b: bl,
            a: a.a + (b.a - a.a) * t,
        }
    }

    /// `a` blended toward `b` by `t` (0 … 1), alpha too.
    pub fn mix(a: RGBA, b: RGBA, t: f64) -> RGBA {
        let u = math::min(math::max(t, 0.0), 1.0);
        let mut out = a;
        out.r += (b.r - a.r) * u;
        out.g += (b.g - a.g) * u;
        out.b += (b.b - a.b) * u;
        out.a += (b.a - a.a) * u;
        out
    }
}

/// sRGB's transfer curve: encoded → linear.
fn srgb_to_linear(v: f64) -> f64 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// sRGB's transfer curve: linear → encoded.
fn linear_to_srgb(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// The Generic Gray and Generic RGB curve (measured from CG): γ 1.8, linear with slope 16
/// below 1/32 encoded (1/512 linear).
fn generic_to_linear(v: f64) -> f64 {
    if v < 1.0 / 32.0 {
        v / 16.0
    } else {
        v.powf(1.8)
    }
}

fn linear_to_generic(v: f64) -> f64 {
    if v < 1.0 / 512.0 {
        v * 16.0
    } else {
        v.powf(1.0 / 1.8)
    }
}

/// Linear sRGB → linear Generic RGB, as CG converts (measured from in-gamut colors).
const SRGB_TO_GENERIC: [[f64; 3]; 3] = [
    [0.975_553_095_3, 0.028_044_879_4, -0.003_598_034_4],
    [-0.021_122_992_0, 1.053_112_149_2, -0.031_989_216_8],
    [0.001_917_481_4, 0.001_974_552_9, 0.996_108_353_1],
];

/// Linear Generic RGB → linear sRGB.
const GENERIC_TO_SRGB: [[f64; 3]; 3] = [
    [1.024_463_176_7, -0.027_287_304_4, 0.002_823_770_0],
    [0.020_487_159_5, 0.948_963_761_3, 0.030_549_317_6],
    [-0.002_012_550_8, -0.001_828_521_5, 1.003_840_863_7],
];

fn unit(v: f64) -> f64 {
    math::min(math::max(v, 0.0), 1.0)
}

fn apply(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

/// An sRGB color in Generic RGB (encoded), clipped to its gamut as CG clips.
fn to_generic_rgb(c: RGBA) -> [f64; 3] {
    let lin = [c.r, c.g, c.b].map(|v| srgb_to_linear(unit(v)));
    apply(&SRGB_TO_GENERIC, lin).map(|v| linear_to_generic(unit(v)))
}

/// A Generic RGB color (encoded) in sRGB, clipped to its gamut.
fn from_generic_rgb(g: [f64; 3]) -> [f64; 3] {
    let lin = g.map(|v| generic_to_linear(unit(v)));
    apply(&GENERIC_TO_SRGB, lin).map(|v| linear_to_srgb(unit(v)))
}
