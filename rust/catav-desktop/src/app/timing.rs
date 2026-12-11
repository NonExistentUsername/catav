//! Where the frames' time goes, for the probe's report.

use std::time::Duration;

/// The frames' time in each part: the pointer poll, the step (with the damage), the raster,
/// the present.
#[derive(Default)]
pub(super) struct Timing {
    frames: u32,
    parts: [Duration; 4],
}

impl Timing {
    pub(super) fn add(&mut self, parts: [Duration; 4]) {
        self.frames += 1;
        for (sum, part) in self.parts.iter_mut().zip(parts) {
            *sum += part;
        }
    }

    /// Each part's mean, in µs.
    pub(super) fn per_frame(&self) -> [f64; 4] {
        let n = f64::from(self.frames.max(1));
        self.parts.map(|d| d.as_secs_f64() * 1e6 / n)
    }

    /// The raster's summed time since the last reset.
    pub(super) fn raster(&self) -> Duration {
        self.parts[2]
    }
}
