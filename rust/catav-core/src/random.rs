//! Swift-identical randomness: SplitMix64 plus the standard library's
//! `Double.random(in:using:)` and `Bool.random(using:)` algorithms.

use std::ops::{Range, RangeInclusive};

/// SplitMix64 (from `CatKit/Behavior/ActivityPicker.swift`) with Swift's draw algorithms.
#[derive(Clone, Debug)]
pub struct Random {
    state: u64,
}

/// `Double.ulpOfOne / 2`, i.e. 2^-53.
const HALF_ULP: f64 = f64::EPSILON / 2.0;

impl Random {
    pub fn new(seed: u64) -> Random {
        Random { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Swift's `RandomNumberGenerator.next(upperBound:)` (Lemire's multiply-shift).
    fn next_below(&mut self, upper_bound: u64) -> u64 {
        let mut m = u128::from(self.next_u64()) * u128::from(upper_bound);
        if (m as u64) < upper_bound {
            let t = upper_bound.wrapping_neg() % upper_bound;
            while (m as u64) < t {
                m = u128::from(self.next_u64()) * u128::from(upper_bound);
            }
        }
        (m >> 64) as u64
    }

    /// Swift `Double.random(in: a...b, using:)`.
    pub fn in_closed(&mut self, r: RangeInclusive<f64>) -> f64 {
        let (lower, upper) = (*r.start(), *r.end());
        let delta = upper - lower;
        let rand = self.next_below((1u64 << 53) + 1);
        let unit = (rand as f64) * HALF_ULP;
        delta * unit + lower
    }

    /// Swift `Double.random(in: a..<b, using:)`.
    pub fn in_half_open(&mut self, r: Range<f64>) -> f64 {
        let delta = r.end - r.start;
        let rand = self.next_u64() & ((1u64 << 53) - 1);
        let unit = (rand as f64) * HALF_ULP;
        delta * unit + r.start
    }

    /// Swift `Bool.random(using:)`: one `next()` per draw, true when bit 17 is clear
    /// (the bit the toolchain's stdlib uses; pinned by the oracle, not by memory).
    pub fn bool(&mut self) -> bool {
        ((self.next_u64() >> 17) & 1) == 0
    }
}

/// The body of `BrainFacts.random(seed:_:draw:in:)`: one stream per (seed, module, draw).
pub fn module_draw(seed: u64, module: &str, draw: u64, r: RangeInclusive<f64>) -> f64 {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for byte in module.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    // Swift: seed ^ hash &+ draw &* C  ==  (seed ^ hash) &+ (draw &* C)
    let stream = (seed ^ hash).wrapping_add(draw.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    Random::new(stream).in_closed(r)
}
