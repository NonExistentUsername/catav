//! The frame's pixels as each presenter hands them to the OS. The raster draws premultiplied
//! RGBA8 (`tiny_skia::Pixmap`); Windows' layered window takes a premultiplied BGRA DIB
//! (`UpdateLayeredWindowIndirect` with `AC_SRC_ALPHA`), X11's ARGB visual takes premultiplied
//! `0xAARRGGBB` words (softbuffer's buffer, the alpha in the top byte). Only the damaged rects are
//! copied: the OS's buffer keeps the last frame everywhere else.

use catav_draw::raster::{Damage, PixelRect};

/// The rects of a `width` × `height` buffer that `damage` says to bring to the new frame, within
/// it: all of it for `Full`, none for `Empty`.
pub fn damage_rects(damage: &Damage, width: u32, height: u32) -> Vec<PixelRect> {
    let (w, h) = (width as i32, height as i32);
    match damage {
        Damage::Empty => vec![],
        Damage::Full => PixelRect::new(0, 0, w, h)
            .clip(0, 0, w, h)
            .into_iter()
            .collect(),
        Damage::Rects(rects) => rects.iter().filter_map(|r| r.clip(0, 0, w, h)).collect(),
    }
}

/// The smallest rect holding `rects` (Windows takes one dirty rect, `prcDirty`); `None` for
/// none.
pub fn bounds(rects: &[PixelRect]) -> Option<PixelRect> {
    rects.iter().copied().reduce(PixelRect::union)
}

/// Copies `rect` of `src`, premultiplied RGBA8 `width` pixels a row, into `dst`, premultiplied
/// BGRA8 of the same size (a top-down 32-bit DIB). `rect` must lie within both.
pub fn copy_bgra(src: &[u8], dst: &mut [u8], width: u32, rect: PixelRect) {
    for_each_row(width, rect, |start, end| {
        for (d, s) in dst[start * 4..end * 4]
            .chunks_exact_mut(4)
            .zip(src[start * 4..end * 4].chunks_exact(4))
        {
            d.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
        }
    });
}

/// Copies `rect` of `src`, premultiplied RGBA8 `width` pixels a row, into `dst`, one
/// premultiplied `0xAARRGGBB` word a pixel (softbuffer's buffer on an X11 ARGB visual). `rect`
/// must lie within both.
pub fn copy_argb(src: &[u8], dst: &mut [u32], width: u32, rect: PixelRect) {
    for_each_row(width, rect, |start, end| {
        for (d, s) in dst[start..end]
            .iter_mut()
            .zip(src[start * 4..end * 4].chunks_exact(4))
        {
            *d = u32::from_be_bytes([s[3], s[0], s[1], s[2]]);
        }
    });
}

/// Each row of `rect` in a buffer `width` pixels a row, as the range of pixel indices it covers.
fn for_each_row(width: u32, rect: PixelRect, mut f: impl FnMut(usize, usize)) {
    let w = width as usize;
    for y in rect.y0.max(0) as usize..rect.y1.max(0) as usize {
        f(
            y * w + rect.x0.max(0) as usize,
            y * w + rect.x1.max(0) as usize,
        );
    }
}

/// Premultiplied BGRA8 (a DIB's, or an X11 image's bytes in a little-endian server's order)
/// as premultiplied RGBA8.
pub fn bgra_to_rgba(src: &[u8]) -> Vec<u8> {
    src.chunks_exact(4)
        .flat_map(|p| [p[2], p[1], p[0], p[3]])
        .collect()
}
