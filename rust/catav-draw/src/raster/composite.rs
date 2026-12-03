//! Compositing a layer as tiny-skia does it, to the bit, over just the pixels that can change.
//!
//! - `PixmapMut::draw_pixmap` runs tiny-skia's high-precision pipeline (a `Pattern` shader always
//!   does): each premultiplied channel is read as `c · (1/255)` in `f32`, scaled by the opacity
//!   when it is under 1, blended as `d · (1 − sa) + s`, held to 0 … 1 and stored as `v · 255`
//!   rounded to the nearest, ties to even (NEON's `vcvtnq`, SSE's `cvtps`).
//! - `Pixmap::apply_mask` runs its low-precision `DestinationIn`: `(c · m + 255) >> 8`.
//!
//! Both visit every pixel of the layer. The rasterizer's layers are mostly clear, and a clear
//! source pixel leaves the target exactly as it was, so [`composite`] visits only the region
//! that was drawn and skips what is clear. The tests below hold it to tiny-skia itself.

use super::PixelRect;
use tiny_skia::{PixmapMut, PixmapRef};

/// `load_8888`'s scale.
const FACTOR: f32 = 1.0 / 255.0;

/// `store_8888`: held to 0 … 1, times 255, rounded half to even.
#[inline(always)]
fn store(v: f32) -> u8 {
    let v = if v > 0.0 { v } else { 0.0 };
    let v = if v < 1.0 { v } else { 1.0 };
    // Rounded to the nearest integer, ties to even, by the addition's own rounding (exact for
    // 0 … 2²³).
    const MAGIC: f32 = 8_388_608.0;
    ((v * 255.0 + MAGIC) - MAGIC) as u8
}

/// `DestinationIn` with a mask's coverage `m`.
#[inline(always)]
pub(crate) fn dest_in(c: u8, m: u8) -> u8 {
    ((c as u32 * m as u32 + 255) >> 8) as u8
}

/// The premultiplied pixel `s` over `d` at `opacity` (`Scale1Float` when under 1, then
/// `SourceOverRgba`).
#[inline(always)]
pub(super) fn over(s: [u8; 4], d: &mut [u8], opacity: f32) {
    if s[3] == 255 && opacity == 1.0 {
        // `d · 0 + s`, stored back as it was read.
        d.copy_from_slice(&s);
        return;
    }
    let mut c = [
        s[0] as f32 * FACTOR,
        s[1] as f32 * FACTOR,
        s[2] as f32 * FACTOR,
        s[3] as f32 * FACTOR,
    ];
    if opacity != 1.0 {
        for v in &mut c {
            *v *= opacity;
        }
    }
    let inv = 1.0 - c[3];
    for i in 0..4 {
        d[i] = store(d[i] as f32 * FACTOR * inv + c[i]);
    }
}

/// Composites `src` over `target` with its top-left pixel at `at` in the target, at `opacity`
/// (0 … 1), each pixel first masked by `mask`'s alpha when there is a mask (an image the size
/// of `src`, aligned with it): what `src.apply_mask(..)` and then `target.draw_pixmap(at.0,
/// at.1, src, opacity, ..)` draw. Only target pixels in `within` are visited; the caller
/// guarantees that every pixel of `src` outside it is clear once masked.
pub(crate) fn composite(
    target: &mut PixmapMut,
    src: PixmapRef,
    at: (i32, i32),
    within: PixelRect,
    opacity: f32,
    mask: Option<PixmapRef>,
) {
    let (tw, th) = (target.width() as i32, target.height() as i32);
    let (sw, sh) = (src.width() as i32, src.height() as i32);
    let Some(r) = within
        .clip(0, 0, tw, th)
        .and_then(|r| r.clip(at.0, at.1, at.0 + sw, at.1 + sh))
    else {
        return;
    };
    debug_assert!(mask.is_none_or(|m| m.width() == src.width() && m.height() == src.height()));
    let (sdata, mdata) = (src.data(), mask.map(|m| m.data()));
    let tdata = target.data_mut();
    let width = (r.x1 - r.x0) as usize * 4;
    for y in r.y0..r.y1 {
        let s0 = (((y - at.1) * sw + (r.x0 - at.0)) * 4) as usize;
        let t0 = ((y * tw + r.x0) * 4) as usize;
        let srow = &sdata[s0..s0 + width];
        let trow = &mut tdata[t0..t0 + width];
        match mdata {
            None => {
                for (s, d) in srow.chunks_exact(4).zip(trow.chunks_exact_mut(4)) {
                    if s[3] == 0 && s[0] | s[1] | s[2] == 0 {
                        continue;
                    }
                    over([s[0], s[1], s[2], s[3]], d, opacity);
                }
            }
            Some(m) => {
                let mrow = &m[s0..s0 + width];
                for (i, d) in trow.chunks_exact_mut(4).enumerate() {
                    let m = mrow[i * 4 + 3];
                    let s = &srow[i * 4..i * 4 + 4];
                    if m == 0 || (s[3] == 0 && s[0] | s[1] | s[2] == 0) {
                        continue;
                    }
                    let s = [
                        dest_in(s[0], m),
                        dest_in(s[1], m),
                        dest_in(s[2], m),
                        dest_in(s[3], m),
                    ];
                    over(s, d, opacity);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{
        BlendMode, FilterQuality, MaskType, Pixmap, PixmapPaint, PremultipliedColorU8, Transform,
    };

    /// A deterministic stream of bytes (SplitMix64).
    struct Bytes(u64);

    impl Bytes {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        /// A valid premultiplied pixel: each channel at most its alpha. One in four is clear or
        /// opaque, where the shortcuts are.
        fn pixel(&mut self) -> PremultipliedColorU8 {
            let r = self.next();
            let a = match r % 8 {
                0 => 0,
                1 => 255,
                _ => (r >> 8) as u8,
            };
            let c = |shift: u32| ((r >> shift) % (a as u64 + 1)) as u8;
            PremultipliedColorU8::from_rgba(c(16), c(24), c(32), a).unwrap()
        }
    }

    fn random(w: u32, h: u32, seed: u64) -> Pixmap {
        let mut bytes = Bytes(seed);
        let mut p = Pixmap::new(w, h).unwrap();
        for px in p.pixels_mut() {
            *px = bytes.pixel();
        }
        p
    }

    fn whole(p: &Pixmap) -> PixelRect {
        PixelRect::new(0, 0, p.width() as i32, p.height() as i32)
    }

    /// tiny-skia's own: `apply_mask`, then `draw_pixmap`.
    fn reference(
        target: &mut Pixmap,
        src: &Pixmap,
        at: (i32, i32),
        opacity: f32,
        mask: Option<&Pixmap>,
    ) {
        let mut src = src.clone();
        if let Some(m) = mask {
            src.apply_mask(&tiny_skia::Mask::from_pixmap(m.as_ref(), MaskType::Alpha));
        }
        let paint = PixmapPaint {
            opacity,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };
        target.draw_pixmap(
            at.0,
            at.1,
            src.as_ref(),
            &paint,
            Transform::identity(),
            None,
        );
    }

    #[test]
    fn every_source_and_backdrop_composite_as_tiny_skia_does() {
        // Every premultiplied (value, alpha) pair over every backdrop value, one channel at a
        // time (the channels don't mix but through the source's alpha).
        let pairs: Vec<(u8, u8)> = (0..=255u8)
            .flat_map(|a| (0..=a).map(move |c| (c, a)))
            .collect();
        let width = 256u32;
        let height = pairs.len() as u32;
        let mut src = Pixmap::new(width, height).unwrap();
        let mut dst = Pixmap::new(width, height).unwrap();
        for (y, &(c, a)) in pairs.iter().enumerate() {
            for x in 0..width as usize {
                let i = y * width as usize + x;
                src.pixels_mut()[i] = PremultipliedColorU8::from_rgba(c, 0, c / 2, a).unwrap();
                let d = x as u8;
                dst.pixels_mut()[i] = PremultipliedColorU8::from_rgba(d / 3, d / 2, d, d).unwrap();
            }
        }
        for opacity in [1.0, 0.55, 0.3] {
            let mut expected = dst.clone();
            reference(&mut expected, &src, (0, 0), opacity, None);
            let mut got = dst.clone();
            let within = whole(&got);
            composite(
                &mut got.as_mut(),
                src.as_ref(),
                (0, 0),
                within,
                opacity,
                None,
            );
            assert!(expected.data() == got.data(), "opacity {opacity}");
        }
    }

    #[test]
    fn random_layers_composite_as_tiny_skia_does() {
        let src = random(97, 61, 1);
        let mask = random(97, 61, 2);
        let dst = random(160, 120, 3);
        for (k, opacity) in [1.0, 0.95, 0.45, 0.123, 1e-3].into_iter().enumerate() {
            for at in [(0, 0), (31, 17), (-20, -9), (100, 90)] {
                for m in [None, Some(&mask)] {
                    let mut expected = dst.clone();
                    reference(&mut expected, &src, at, opacity, m);
                    let mut got = dst.clone();
                    let within = PixelRect::new(at.0, at.1, at.0 + 97, at.1 + 61);
                    composite(
                        &mut got.as_mut(),
                        src.as_ref(),
                        at,
                        within,
                        opacity,
                        m.map(Pixmap::as_ref),
                    );
                    assert!(
                        expected.data() == got.data(),
                        "case {k}, at {at:?}, mask {}",
                        m.is_some()
                    );
                }
            }
        }
    }

    #[test]
    fn only_the_region_is_touched() {
        let src = random(40, 40, 4);
        let dst = random(40, 40, 5);
        let mut got = dst.clone();
        composite(
            &mut got.as_mut(),
            src.as_ref(),
            (0, 0),
            PixelRect::new(10, 12, 20, 22),
            1.0,
            None,
        );
        for y in 0..40 {
            for x in 0..40 {
                let inside = (10..20).contains(&x) && (12..22).contains(&y);
                if !inside {
                    assert_eq!(got.pixel(x, y), dst.pixel(x, y));
                }
            }
        }
    }
}
