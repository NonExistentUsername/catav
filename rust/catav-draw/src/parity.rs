//! The parity metric: when a Rust render counts as the Swift one (spec "small pixel tolerance (a
//! perceptual diff)"). Fixed by the phase-2 plan; used by this crate's tests and by
//! `catav-snap compare`. Never loosened to make a render pass.
//!
//! 1. Compare premultiplied RGBA8.
//! 2. Ignore every pixel inside a text rect grown by 1 px.
//! 3. Average each image over 2×2 blocks (perceptual smoothing).
//! 4. The images match when (a) every block's largest channel difference is ≤ 32/255 and
//!    (b) the mean absolute channel difference over all non-text pixels, at full resolution,
//!    is ≤ 1.5/255.

use catav_core::geom::Rect;
use tiny_skia::Pixmap;

/// (a): the largest channel difference a 2×2 block may show, in levels of 255.
pub const BLOCK_LIMIT: f64 = 32.0;
/// (b): the largest mean absolute channel difference, in levels of 255.
pub const MEAN_LIMIT: f64 = 1.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ParityResult {
    pub passes: bool,
    /// The largest channel difference of any 2×2 block's averages, in levels of 255.
    pub worst_block: f64,
    /// That block's top-left pixel.
    pub worst_at: (u32, u32),
    /// The mean absolute channel difference over the compared pixels, in levels of 255.
    pub mean: f64,
}

/// Compares two premultiplied images. `text_rects` are in pixels; a pixel is ignored when its
/// square overlaps a text rect grown by 1 px on every side. Images of different sizes never
/// match.
pub fn compare(a: &Pixmap, b: &Pixmap, text_rects: &[Rect]) -> ParityResult {
    if a.width() != b.width() || a.height() != b.height() {
        return ParityResult {
            passes: false,
            worst_block: 255.0,
            worst_at: (0, 0),
            mean: 255.0,
        };
    }
    let (w, h) = (a.width(), a.height());
    let grown: Vec<Rect> = text_rects
        .iter()
        .map(|r| {
            let r = r.standardized();
            Rect::new(
                r.min_x() - 1.0,
                r.min_y() - 1.0,
                r.width() + 2.0,
                r.height() + 2.0,
            )
        })
        .collect();
    let compared = |x: u32, y: u32| {
        let (x, y) = (x as f64, y as f64);
        !grown
            .iter()
            .any(|r| x + 1.0 > r.min_x() && x < r.max_x() && y + 1.0 > r.min_y() && y < r.max_y())
    };
    let (da, db) = (a.data(), b.data());
    let px = |x: u32, y: u32| (y * w + x) as usize * 4;

    let mut total = 0u64;
    let mut pixels = 0u64;
    let mut worst_block = 0.0;
    let mut worst_at = (0, 0);
    for by in (0..h).step_by(2) {
        for bx in (0..w).step_by(2) {
            let mut sum = [0i64; 4];
            let mut n = 0i64;
            for y in by..(by + 2).min(h) {
                for x in bx..(bx + 2).min(w) {
                    if !compared(x, y) {
                        continue;
                    }
                    let i = px(x, y);
                    for c in 0..4 {
                        let d = da[i + c] as i64 - db[i + c] as i64;
                        sum[c] += d;
                        total += d.unsigned_abs();
                    }
                    n += 1;
                }
            }
            if n == 0 {
                continue;
            }
            pixels += n as u64;
            let block = sum.iter().map(|s| s.abs()).max().unwrap_or(0) as f64 / n as f64;
            if block > worst_block {
                worst_block = block;
                worst_at = (bx, by);
            }
        }
    }
    let mean = if pixels == 0 {
        0.0
    } else {
        total as f64 / (pixels * 4) as f64
    };
    ParityResult {
        passes: worst_block <= BLOCK_LIMIT && mean <= MEAN_LIMIT,
        worst_block,
        worst_at,
        mean,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gray(w: u32, h: u32, v: u8) -> Pixmap {
        let mut p = Pixmap::new(w, h).unwrap();
        for px in p.data_mut().chunks_mut(4) {
            px.copy_from_slice(&[v, v, v, 255]);
        }
        p
    }

    fn dot(p: &mut Pixmap, x0: u32, y0: u32, size: u32) {
        let w = p.width();
        for y in y0..y0 + size {
            for x in x0..x0 + size {
                let i = (y * w + x) as usize * 4;
                p.data_mut()[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
    }

    #[test]
    fn identical_images_match_exactly() {
        let r = compare(&gray(9, 7, 128), &gray(9, 7, 128), &[]);
        assert!(r.passes);
        assert_eq!((r.worst_block, r.mean), (0.0, 0.0));
    }

    #[test]
    fn one_level_of_noise_passes_and_a_missing_dot_fails() {
        let a = gray(64, 64, 128);
        let r = compare(&a, &gray(64, 64, 129), &[]);
        assert!(r.passes, "{r:?}");
        // RGB differ by 1, alpha by 0.
        assert!((r.mean - 0.75).abs() < 1e-12, "{r:?}");
        let mut b = a.clone();
        dot(&mut b, 9, 9, 3);
        let r = compare(&a, &b, &[]);
        assert!(!r.passes, "{r:?}");
        assert_eq!((r.worst_block, r.worst_at), (128.0, (10, 10)));
        assert!(r.mean <= MEAN_LIMIT, "(a) alone fails it: {r:?}");
    }

    #[test]
    fn a_small_shift_everywhere_fails_on_the_mean() {
        let r = compare(&gray(16, 16, 100), &gray(16, 16, 103), &[]);
        assert!(r.worst_block <= BLOCK_LIMIT);
        assert!(!r.passes, "{r:?}");
    }

    #[test]
    fn text_rects_grown_by_a_pixel_are_ignored() {
        let a = gray(64, 64, 128);
        let mut b = a.clone();
        dot(&mut b, 9, 9, 3);
        // The dot covers pixels 9…11; a rect over 10…11 grown by 1 px covers 9…12.
        let r = compare(&a, &b, &[Rect::new(10.0, 10.0, 2.0, 2.0)]);
        assert!(r.passes, "{r:?}");
        assert_eq!((r.worst_block, r.mean), (0.0, 0.0));
        // One pixel further right, grown it covers 10…13: column 9 of the dot shows.
        let r = compare(&a, &b, &[Rect::new(11.0, 10.0, 2.0, 2.0)]);
        assert!(!r.passes, "{r:?}");
        assert_eq!(r.worst_at, (8, 10));
    }

    #[test]
    fn images_of_different_sizes_never_match() {
        assert!(!compare(&gray(4, 4, 0), &gray(4, 5, 0), &[]).passes);
    }
}
