//! `RGBA` from `CatKit/Render/CatTheme.swift`.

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
    /// Swift's `RGBA(0xRRGGBB, alpha)`.
    pub fn hex(hex: u32, alpha: f64) -> RGBA {
        RGBA {
            r: ((hex >> 16) & 0xFF) as f64 / 255.0,
            g: ((hex >> 8) & 0xFF) as f64 / 255.0,
            b: (hex & 0xFF) as f64 / 255.0,
            a: alpha,
        }
    }

    /// Swift's `RGBA(white:, alpha)`: the value is used as sRGB as it is.
    pub fn white(white: f64, alpha: f64) -> RGBA {
        RGBA {
            r: white,
            g: white,
            b: white,
            a: alpha,
        }
    }

    /// What `CGColor(gray:alpha:)` is in an sRGB context: CG's generic gray has gamma 2.2, so the
    /// value is linearized with 2.2 and encoded with the sRGB curve. 0 and 1 stay exact.
    pub fn gray(white: f64, alpha: f64) -> RGBA {
        if white <= 0.0 || white >= 1.0 {
            return RGBA::white(white, alpha);
        }
        let linear = white.powf(2.2);
        let encoded = if linear <= 0.003_130_8 {
            12.92 * linear
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        RGBA::white(math::min(math::max(encoded, 0.0), 1.0), alpha)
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
