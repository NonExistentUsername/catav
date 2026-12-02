//! `Modules/NewYear/GarlandLights.swift`.

use std::f64::consts::PI;

/// The garland's bulbs: color sets as on real light strings, and the eight functions of a classic
/// light-string controller, each a brightness (0.15 … 1) per bulb from the time.
pub struct GarlandLights;

/// One bulb's colors: the glass, its hot core, and the light it throws.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bulb {
    pub body: u32,
    pub core: u32,
    pub glow: u32,
}

impl GarlandLights {
    const RED: Bulb = Bulb {
        body: 0xE0303A,
        core: 0xFFB8AE,
        glow: 0xFF3A3A,
    };
    const GREEN: Bulb = Bulb {
        body: 0x1FA246,
        core: 0xBDFFC9,
        glow: 0x3EE06C,
    };
    const BLUE: Bulb = Bulb {
        body: 0x2A5FEA,
        core: 0xBCCDFF,
        glow: 0x4F80FF,
    };
    const AMBER: Bulb = Bulb {
        body: 0xF0A012,
        core: 0xFFF0BA,
        glow: 0xFFB52E,
    };
    const PINK: Bulb = Bulb {
        body: 0xD52F95,
        core: 0xFFC6E8,
        glow: 0xFF52B8,
    };

    /// By the Colors option: classic multicolor, warm white, cool white, red & green, blue &
    /// silver, gold.
    pub const SETS: [&'static [Bulb]; 6] = [
        &[Self::RED, Self::GREEN, Self::BLUE, Self::AMBER, Self::PINK],
        &[Bulb {
            body: 0xFFD07E,
            core: 0xFFF7E2,
            glow: 0xFFC35A,
        }],
        &[Bulb {
            body: 0xDCEBFF,
            core: 0xFFFFFF,
            glow: 0xA9CCFF,
        }],
        &[Self::RED, Self::GREEN],
        &[
            Self::BLUE,
            Bulb {
                body: 0xE6EBF2,
                core: 0xFFFFFF,
                glow: 0xC9D6E8,
            },
        ],
        &[Bulb {
            body: 0xF2B632,
            core: 0xFFF1C2,
            glow: 0xFFC245,
        }],
    ];

    pub const DIM: f64 = 0.15;

    /// Bulb `bulb` of `count` at time `t` under `mode`:
    /// 0 Combination (each of the others for 30 s, in turn), 1 Steady, 2 Twinkle, 3 Slow fade,
    /// 4 Chase, 5 In waves, 6 Alternating flash, 7 Random sparkle.
    pub fn brightness(mode: i64, bulb: i64, count: i64, t: f64) -> f64 {
        let dim = Self::DIM;
        match mode {
            1 => 1.0,
            2 => {
                // each bulb dips briefly at its own moments
                let period = 2.6 + 1.8 * Self::unit(bulb, 1);
                let phase = period * Self::unit(bulb, 2);
                let u = (t + phase) % period;
                if u < 0.35 {
                    0.25 + 0.75 * (u / 0.175 - 1.0).abs()
                } else {
                    1.0
                }
            }
            // all breathe together over 4 s
            3 => dim + (1.0 - dim) * (0.5 + 0.5 * (2.0 * PI * t / 4.0).cos()),
            4 => {
                // one in three, stepping every 0.3 s
                let step = (t / 0.3).floor() as i64;
                if ((bulb - step) % 3 + 3) % 3 == 0 {
                    1.0
                } else {
                    dim
                }
            }
            5 => {
                // a soft wave runs along the string every 3 s
                let x = bulb as f64 / count.max(1) as f64;
                dim + (1.0 - dim) * (0.5 + 0.5 * (2.0 * PI * (t / 3.0 - x * 2.0)).sin())
            }
            6 => {
                // odd and even swap every 0.6 s
                if bulb % 2 == ((t / 0.6).floor() as i64) % 2 {
                    1.0
                } else {
                    dim
                }
            }
            7 => {
                // about one in eight flashes bright for 0.12 s, the rest at a gentle glow
                if Self::hash(bulb, (t / 0.12).floor() as i64).is_multiple_of(8) {
                    1.0
                } else {
                    0.55
                }
            }
            _ => {
                // Combination: the seven in turn, 30 s each
                let sub = 1 + ((t / 30.0).floor() as i64).rem_euclid(7);
                Self::brightness(sub, bulb, count, t)
            }
        }
    }

    /// A fixed pseudo-random number for a bulb and a salt.
    fn hash(a: i64, b: i64) -> u64 {
        // Swift: a &* C1 &+ b &* C2 == (a &* C1) &+ (b &* C2)
        let mut z = (a
            .wrapping_mul(0x9E37_79B9)
            .wrapping_add(b.wrapping_mul(0x85EB_CA6B)) as u64)
            .wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(a: i64, b: i64) -> f64 {
        (Self::hash(a, b) % 10_000) as f64 / 10_000.0
    }
}
