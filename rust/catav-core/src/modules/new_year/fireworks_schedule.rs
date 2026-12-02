//! `Modules/NewYear/FireworksSchedule.swift`.

use super::new_year_clock::NewYearClock;
use crate::geom::Point;
use crate::random::Random;

/// One firework: when it bursts (seconds from midnight), where, how big, and its colors.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Burst {
    pub time: f64,
    pub center: Point,
    pub radius: f64,
    pub sparks: i64,
    pub palette: i64,
    /// In the sky to the cat's right (else left).
    pub right: bool,
    /// Seeds its sparks' spread.
    pub seed: u64,
}

/// The fireworks of one evening, a pure function of its seed: now and then from 18:00, more often
/// in the last half minute, a finale of 12 bursts in the first 10 s of the year, then now and then
/// until 00:30. Bursts alternate sides of the cat, in the empty sky beside and above it.
pub struct FireworksSchedule;

/// The evening being drawn: its stream, the bursts so far, and the side the next one takes.
struct NightBuilder {
    rng: Random,
    out: Vec<Burst>,
    right: bool,
}

impl NightBuilder {
    fn r(&mut self, low: f64, high: f64) -> f64 {
        self.rng.in_closed(low..=high)
    }

    /// Swift's `add(_:big:)`: draws in argument order (center x and y, radius, sparks, palette,
    /// seed), then the next burst takes the other side.
    fn add(&mut self, t: f64, big: bool) {
        let center = if self.right {
            let x = self.r(148.0, 184.0);
            let y = self.r(14.0, 44.0);
            Point::new(x, y)
        } else {
            let x = self.r(18.0, 52.0);
            let y = self.r(16.0, 48.0);
            Point::new(x, y)
        };
        let radius = if big {
            self.r(15.0, 22.0)
        } else {
            self.r(12.0, 21.0)
        };
        let sparks = self.r(20.0, 30.0) as i64;
        let palette = self.r(0.0, 6.999) as i64;
        let right = self.right;
        let seed = self.r(1.0, 1e9) as u64;
        self.out.push(Burst {
            time: t,
            center,
            radius,
            sparks,
            palette,
            right,
            seed,
        });
        self.right = !self.right;
    }
}

impl FireworksSchedule {
    /// A burst blooms, droops and fades over this long.
    pub const LIFE: f64 = 2.2;

    /// Trail, head, tip colors: gold, teal, magenta, red, blue, green, silver.
    pub const PALETTES: [(u32, u32, u32); 7] = [
        (0xFFC23D, 0xFFF4CF, 0xFF5FA8),
        (0x3ED9C8, 0xE6FFFB, 0x8E7CFF),
        (0xFF4FB2, 0xFFE3F3, 0xFFD23F),
        (0xFF4A3D, 0xFFE0D6, 0xFFC94A),
        (0x5B8CFF, 0xE4ECFF, 0x7CF0FF),
        (0x4DE07A, 0xE8FFEE, 0xFFF07A),
        (0xDDE6F2, 0xFFFFFF, 0xA9C6FF),
    ];

    pub fn night(seed: u64) -> Vec<Burst> {
        // Swift: seed &* C &+ 2026 == (seed &* C) &+ 2026
        let mut n = NightBuilder {
            rng: Random::new(seed.wrapping_mul(0x2545_F491_4F6C_DD1D).wrapping_add(2026)),
            out: vec![],
            right: false,
        };
        n.right = n.r(0.0, 1.0) < 0.5;
        let mut t = NewYearClock::EVENING_START + n.r(10.0, 40.0);
        while t < -30.0 {
            n.add(t, false);
            t += n.r(45.0, 90.0);
        }
        t = -30.0 + n.r(0.0, 4.0);
        while t < -1.0 {
            n.add(t, false);
            t += n.r(8.0, 12.0);
        }
        for k in 0..12 {
            let at = k as f64 * 10.0 / 12.0 + n.r(0.0, 0.4);
            n.add(at, true);
        }
        t = 12.0 + n.r(48.0, 108.0);
        while t <= NewYearClock::EVENING_END {
            n.add(t, false);
            t += n.r(60.0, 120.0);
        }
        let mut out = n.out;
        out.sort_by(|a, b| {
            a.time
                .partial_cmp(&b.time)
                .expect("burst times are numbers")
        });
        out
    }

    /// Index of the first burst after `s` in a sorted night.
    pub(crate) fn first_after(s: f64, night: &[Burst]) -> usize {
        let mut lo = 0;
        let mut hi = night.len();
        while lo < hi {
            let mid = (lo + hi) / 2;
            if night[mid].time <= s {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }
}
