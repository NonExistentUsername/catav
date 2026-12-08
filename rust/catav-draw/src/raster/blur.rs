//! The shadow blur, as `CALayer.render(in:)` draws it (through `CGContextSetShadowWithColor`).
//!
//! Fitted on `tests/data/cg/shadow/edge_r*_k*.png` (`tests/shadows.rs`,
//! `sigma_for_is_fitted_on_the_edge_profiles`): a shadow's alpha is its source's coverage
//! convolved with a Gaussian **sampled at whole pixels**, cut at ±2σ and normalized, run along
//! the rows and then the columns, with σ = ⌈2·radius·k⌉ / 2 px. Every edge profile at radii 1.4,
//! 1.5, 2, 2.2, 2.4, 3.2 and 6, at k = 0.7 and 1.2, fits best at that σ (half-pixel steps from 0.5
//! to 10) and lies within a level of it everywhere. So the kernel is reproduced exactly rather
//! than approximated with three box blurs: it costs 4σ + 1 taps a pass (23 at most for the
//! shadows `render(in:)` shows: the eye glow, r 3.2, on the 320 pt Settings stage).
//!
//! Core Graphics takes the blur and the offset in the context's base space (device pixels), and
//! Core Animation hands them over in root-layer points: the canvas scale `k` reaches them, the
//! snapshot's ×2 doesn't. Probes at 2 and 4 px per point gave the same pixels. The offset is
//! rounded to whole pixels (a 24.25 pt offset moves 24 px, 24.5 pt moves 25).

use catav_core::geom::Vector;
use tiny_skia::{Pixmap, Transform};

/// The reference raster's context scale (a `snapshot(scale: 2)`): the context's own scale, which a
/// shadow's parameters never see. Device pixels per canvas unit are `CONTEXT_SCALE · k`.
pub const CONTEXT_SCALE: f32 = 2.0;

/// The blur's σ in device pixels for a `shadowRadius` drawn at `device_scale` pixels per canvas
/// unit (`2k` in the reference raster): the radius in base space, `radius · k`, rounded up to half
/// a pixel.
pub fn sigma_for(radius: f32, device_scale: f32) -> f32 {
    let base = radius * device_scale / CONTEXT_SCALE;
    if base.is_nan() || base <= 0.0 {
        return 0.0;
    }
    (2.0 * base).ceil() / 2.0
}

/// How many pixels the blur reaches on each side: 2σ, rounded up; 0 for σ = 0.
pub fn reach(sigma: f32) -> u32 {
    if sigma.is_nan() || sigma <= 0.0 {
        return 0;
    }
    (2.0 * sigma).ceil() as u32
}

/// The normalized taps from −2σ to +2σ (rounded up to whole pixels); one tap for σ = 0.
pub fn kernel(sigma: f32) -> Vec<f32> {
    if sigma.is_nan() || sigma <= 0.0 {
        return vec![1.0];
    }
    let reach = reach(sigma) as i32;
    let taps: Vec<f32> = (-reach..=reach)
        .map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f32 = taps.iter().sum();
    taps.into_iter().map(|t| t / sum).collect()
}

/// The shadow offset in device pixels: `offset` through `ts`'s linear part, back in base space,
/// rounded (half away from zero).
pub(crate) fn offset_px(offset: Vector, ts: Transform) -> (i32, i32) {
    let (dx, dy) = (offset.dx as f32, offset.dy as f32);
    let x = (ts.sx * dx + ts.kx * dy) / CONTEXT_SCALE;
    let y = (ts.ky * dx + ts.sy * dy) / CONTEXT_SCALE;
    (x.round() as i32, y.round() as i32)
}

/// Device pixels per canvas unit under `ts` (√|det|).
pub(crate) fn device_scale(ts: Transform) -> f32 {
    (ts.sx * ts.sy - ts.kx * ts.ky).abs().sqrt()
}

/// A shadow ready to composite: `pixmap` goes at (`x`, `y`) in the target.
pub(crate) struct Cast {
    pub pixmap: Pixmap,
    pub x: i32,
    pub y: i32,
}

/// The shadow of a coverage image `width` pixels wide whose pixel `i` covers `data[i · step +
/// step − 1]` (a mask: step 1; a premultiplied RGBA layer's alpha: step 4): blurred with σ
/// `sigma`, tinted with the premultiplied `rgba` (components 0 … 1), moved by `offset` pixels,
/// at a position relative to the coverage's origin. `None` when nothing is covered.
pub(crate) fn cast(
    data: &[u8],
    step: usize,
    width: u32,
    sigma: f32,
    rgba: [f32; 4],
    offset: (i32, i32),
) -> Option<Cast> {
    let w = width as usize;
    let h = data.len() / (w * step).max(1);
    let coverage = |x: usize, y: usize| data[(y * w + x) * step + step - 1];
    // The covered pixels' bounds.
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        if let Some(first) = (0..w).find(|&x| coverage(x, y) > 0) {
            let last = (first..w)
                .rev()
                .find(|&x| coverage(x, y) > 0)
                .unwrap_or(first);
            x0 = x0.min(first);
            x1 = x1.max(last + 1);
            y0 = y0.min(y);
            y1 = y1.max(y + 1);
        }
    }
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let taps = kernel(sigma);
    let reach = taps.len() / 2;
    // The blurred region: the bounds grown by the kernel's reach.
    let (rw, rh) = (x1 - x0 + 2 * reach, y1 - y0 + 2 * reach);
    let mut a = vec![0.0f32; rw * rh];
    for y in y0..y1 {
        for x in x0..x1 {
            a[(y - y0 + reach) * rw + (x - x0 + reach)] = coverage(x, y) as f32 / 255.0;
        }
    }
    let mut b = vec![0.0f32; rw * rh];
    // Rows, then columns; outside the region is zero. Each sum takes its taps in order, from the
    // first that lands in the region to the last.
    let taps_over = |at: usize, len: usize| {
        let first = reach.saturating_sub(at);
        let last = (len + reach - at).min(taps.len());
        first..last
    };
    for y in 0..rh {
        let row = &a[y * rw..(y + 1) * rw];
        for x in 0..rw {
            let mut s = 0.0;
            for i in taps_over(x, rw) {
                s += taps[i] * row[x + i - reach];
            }
            b[y * rw + x] = s;
        }
    }
    // A row of sums at a time, each tap's row added in order.
    for y in 0..rh {
        let out = &mut a[y * rw..(y + 1) * rw];
        out.fill(0.0);
        for i in taps_over(y, rh) {
            let t = taps[i];
            let from = &b[(y + i - reach) * rw..(y + i - reach + 1) * rw];
            for (o, v) in out.iter_mut().zip(from) {
                *o += t * v;
            }
        }
    }
    let mut pixmap = Pixmap::new(rw as u32, rh as u32)?;
    // `as u8` saturates: rounding noise past 0 or 255 stays in range.
    let level = |v: f32| (v * 255.0).round() as u8;
    for (px, &v) in pixmap.data_mut().chunks_exact_mut(4).zip(&a) {
        let alpha = level(rgba[3] * v);
        for c in 0..3 {
            px[c] = level(rgba[c] * v).min(alpha);
        }
        px[3] = alpha;
    }
    Some(Cast {
        pixmap,
        x: x0 as i32 - reach as i32 + offset.0,
        y: y0 as i32 - reach as i32 + offset.1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kernel_is_normalized_and_symmetric() {
        for sigma in [0.5, 1.0, 1.5, 2.5, 7.5] {
            let k = kernel(sigma);
            assert_eq!(k.len(), 2 * (2.0 * sigma).ceil() as usize + 1);
            assert_eq!(k.len(), 2 * reach(sigma) as usize + 1);
            assert!((k.iter().sum::<f32>() - 1.0).abs() < 1e-5);
            for i in 0..k.len() / 2 {
                assert_eq!(k[i], k[k.len() - 1 - i]);
            }
        }
        assert_eq!(kernel(0.0), vec![1.0]);
        assert_eq!(reach(0.0), 0);
        assert_eq!(kernel(f32::NAN), vec![1.0]);
    }

    #[test]
    fn offsets_are_in_base_space_and_rounded() {
        // k = 1.2 at scale 2: (0, 1) canvas units is 1.2 px, so 1 px down.
        let ts = Transform::from_scale(2.4, 2.4);
        assert_eq!(offset_px(Vector::new(0.0, 1.0), ts), (0, 1));
        assert_eq!(
            offset_px(Vector::new(1.5, -2.5), Transform::from_scale(2.0, 2.0)),
            (2, -3)
        );
        // The canvas flip turns the offset with it.
        assert_eq!(
            offset_px(Vector::new(0.0, 3.0), Transform::from_scale(2.0, -2.0)),
            (0, -3)
        );
    }

    #[test]
    fn a_single_covered_pixel_spreads_into_the_kernel() {
        let mut coverage = vec![0u8; 5 * 5];
        coverage[2 * 5 + 2] = 255;
        let c = cast(&coverage, 1, 5, 1.0, [1.0, 1.0, 1.0, 1.0], (3, -1)).unwrap();
        // 1 px grown by a reach of 2 on each side (starting at 2 − 2 = 0), moved by the offset.
        assert_eq!((c.pixmap.width(), c.pixmap.height()), (5, 5));
        assert_eq!((c.x, c.y), (3, -1));
        let k = kernel(1.0);
        let center = c.pixmap.pixel(2, 2).unwrap().alpha();
        assert_eq!(center, (k[2] * k[2] * 255.0).round() as u8);
        assert!(cast(&[0u8; 9], 1, 3, 1.0, [1.0; 4], (0, 0)).is_none());
        // An RGBA layer's alpha, every fourth byte, gives the same shadow.
        let rgba: Vec<u8> = coverage.iter().flat_map(|&a| [0, 0, 0, a]).collect();
        let d = cast(&rgba, 4, 5, 1.0, [1.0, 1.0, 1.0, 1.0], (3, -1)).unwrap();
        assert_eq!((d.x, d.y), (c.x, c.y));
        assert_eq!(d.pixmap.data(), c.pixmap.data());
    }
}
