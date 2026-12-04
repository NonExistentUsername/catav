//! Where the cat's window takes the pointer: the cat's head (petting) and back (Alt-drag), the
//! rects `CatLayout` gives in canvas units, in the window's pixels. Clicks anywhere else pass
//! through to the windows below: on Linux the window's SHAPE input region is these rects; on
//! Windows the window turns click-through (`WS_EX_TRANSPARENT`) whenever the pointer is outside
//! them.
//!
//! Window pixels and canvas units are related by the [`Viewport`]'s base transform (the canvas
//! scaled to the window's width, bottom-aligned), the same one the frames are drawn with.

use catav_core::geom::{Point, Rect};
use catav_core::layout::CatLayout;
use catav_draw::raster::PixelRect;
use catav_shell::driver::Viewport;

/// The cat's head and back, in the window's pixels: each canvas rect under the viewport's
/// transform, rounded out to whole pixels and held to the window.
pub fn hit_region(v: &Viewport) -> [PixelRect; 2] {
    let layout = CatLayout::standard();
    [layout.head_hit_rect, layout.back_hit_rect].map(|r| to_pixels(v, r))
}

/// `r` (canvas units) in the window's pixels, rounded out, held to the window.
fn to_pixels(v: &Viewport, r: Rect) -> PixelRect {
    let t = v.base;
    let (sx, sy, tx, ty) = (
        f64::from(t.sx),
        f64::from(t.sy),
        f64::from(t.tx),
        f64::from(t.ty),
    );
    let x0 = (r.min_x() * sx + tx).floor() as i32;
    let y0 = (r.min_y() * sy + ty).floor() as i32;
    let x1 = (r.max_x() * sx + tx).ceil() as i32;
    let y1 = (r.max_y() * sy + ty).ceil() as i32;
    let (w, h) = (v.width as i32, v.height as i32);
    PixelRect::new(
        x0.clamp(0, w),
        y0.clamp(0, h),
        x1.clamp(0, w),
        y1.clamp(0, h),
    )
}

/// Whether the window pixel (`x`, `y`) (the pointer, relative to the window) is in one of
/// `rects`.
pub fn takes_pointer(rects: &[PixelRect], x: f64, y: f64) -> bool {
    rects.iter().any(|r| {
        x >= f64::from(r.x0) && x < f64::from(r.x1) && y >= f64::from(r.y0) && y < f64::from(r.y1)
    })
}

/// The canvas point (units, y down) at the window pixel (`x`, `y`): the viewport's transform
/// undone, for the cat to look at the pointer.
pub fn canvas_point(v: &Viewport, x: f64, y: f64) -> Point {
    let t = v.base;
    Point::new(
        (x - f64::from(t.tx)) / f64::from(t.sx),
        (y - f64::from(t.ty)) / f64::from(t.sy),
    )
}
