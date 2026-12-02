//! `CATextLayer`'s layout of a single line, and drawing a run's glyphs.
//!
//! Measured with `CALayer.render(in:)` (`tests/text.rs`, references in `tests/data/cg/text/`):
//! the layer draws its line with the first baseline `ascent` below the top of its bounds (the
//! font's ascent; SF's leading is 0), and aligns the line's typographic width (tracking and
//! kerning included) inside the bounds. Its text is drawn as if the layer were `round(h·s)`
//! device pixels tall instead of `h·s` (`s` its contents scale): sweeping the frame's height
//! moves the text down by `round(h·s) − h·s` px, jumping a whole pixel where `h·s` crosses a
//! half ([`backing_shift`]). On top of that the ink wobbles by up to ±0.2 px with the frame's
//! sub-pixel position, which isn't modelled.
//!
//! The layer's own space is y-up with its bounds' origin at the bottom-left. `LayerKit.upright`
//! flips it about the frame's center, so the text reads upright in the y-down canvas; without
//! the flip it reads upside down, as it would in the app.

use super::{color, paint};
use crate::display_list::{Align, TextRun};
use tiny_skia::{FillRule, Path, PathBuilder, PixmapMut, Shader, Transform};

/// Maps a laid-out line into the run's canvas coordinates: line space has the pen's start at
/// the origin, on the baseline, y up, in canvas units (points); `width` is the line's
/// typographic width and `ascent` its font's ascent.
pub fn line_transform(run: &TextRun, width: f32, ascent: f32) -> Transform {
    let f = run.frame.standardized();
    let (fw, fh) = (f.width() as f32, f.height() as f32);
    let x = f.min_x() as f32
        + match run.align {
            Align::Left => 0.0,
            Align::Center => (fw - width) / 2.0,
            Align::Right => fw - width,
        };
    if run.upright {
        // Layer (lx, ly) ↦ canvas (minX + lx, minY + h − ly); the baseline sits at ly = h − ascent.
        Transform::from_row(1.0, 0.0, 0.0, -1.0, x, f.min_y() as f32 + ascent)
    } else {
        Transform::from_row(1.0, 0.0, 0.0, 1.0, x, f.min_y() as f32 + fh - ascent)
    }
}

/// How far (canvas units) `CATextLayer` moves its text toward the bottom of its own y-up space
/// when its frame is `height` units tall at `scale` device pixels per unit: the layer draws as if
/// it were `round(height · scale)` pixels tall. The pop-up's frames land on exact halves
/// (22.5 px), where Core Animation's doubles round up and an `f32` scale falls just short, so
/// ties go up.
pub fn backing_shift(height: f32, scale: f32) -> f32 {
    if scale.is_nan() || scale <= 0.0 || !height.is_finite() {
        return 0.0;
    }
    let px = height as f64 * scale as f64;
    (((px + 1e-3).round() - px) / scale as f64) as f32
}

/// Fills a run's glyph paths (canvas coordinates) in its color, as one path so that overlapping
/// glyphs don't darken each other under `alpha`, moved by the layer's [`backing_shift`].
pub(crate) fn draw(
    target: &mut PixmapMut,
    run: &TextRun,
    glyphs: &[Path],
    ts: Transform,
    alpha: f32,
) {
    let mut all = PathBuilder::new();
    for g in glyphs {
        all.push_path(g);
    }
    let Some(path) = all.finish() else {
        return;
    };
    let shift = backing_shift(
        run.frame.height().abs() as f32,
        super::blur::device_scale(ts),
    );
    // Down in the layer is down on the canvas once `upright` flips it, up otherwise.
    let ts = ts.pre_translate(0.0, if run.upright { shift } else { -shift });
    let shader = Shader::SolidColor(color(run.color, alpha));
    target.fill_path(&path, &paint(shader), FillRule::Winding, ts, None);
}
