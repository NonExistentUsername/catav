//! Strokes: their outlines, and the fine coverage of thin ones (see the module's header in
//! `raster`, "Shapes").

use super::{Bounds, composite};
use crate::display_list::Stroke;
use catav_core::math;
use tiny_skia::{
    Color, FillRule, IntSize, LineCap, LineJoin, Path, PathBuilder, PathSegment, PathStroker,
    PixmapMut, StrokeDash, Transform,
};

/// Strokes at most this many device pixels wide have their coverage measured on [`fill_fine`]'s
/// grid; wider ones along rows (`coverage`).
const FINE_STROKE: f32 = 2.0;

/// How much finer than tiny-skia's default a stroke's outline follows its curves. At the
/// default, the offset of a tight curve (a confetti streamer's S) strays by a third of a pixel
/// where Core Graphics' doesn't.
const STROKE_PRECISION: f32 = 4.0;

/// The fewest straight segments a polyline is stroked in runs from ([`runs`]).
const RUNS_FROM: usize = 256;

/// The straight segments in each run but the last.
const RUN: usize = 127;

/// The runs Core Graphics strokes `path` in, or `None` when it strokes the path whole.
///
/// A path that is one subpath of straight segments only (closed or not) and has at least 256 of
/// them is stroked 127 segments at a time: points 0…127, 127…254 and so on, a closing line
/// being the last run's last segment. Each run is a stroke of its own, with its own caps and
/// its dash pattern from the start, composited on its own, so a translucent line is darker where
/// two runs meet (oracle case `stroke_long_polylines`; the garland's shadow at points 127 and
/// 254). A curve, or a second subpath, anywhere in the path and it is stroked whole.
pub(super) fn runs(path: &Path) -> Option<Vec<Path>> {
    let mut it = path.segments();
    let Some(PathSegment::MoveTo(start)) = it.next() else {
        return None;
    };
    let mut points = vec![start];
    let mut closed = false;
    for segment in it {
        match segment {
            PathSegment::LineTo(p) if !closed => points.push(p),
            PathSegment::Close if !closed => closed = true,
            _ => return None,
        }
    }
    if closed {
        points.push(start);
    }
    let segments = points.len() - 1;
    if segments < RUNS_FROM {
        return None;
    }
    let runs = (0..segments)
        .step_by(RUN)
        .filter_map(|start| {
            let end = std::cmp::min(start + RUN, segments);
            let mut pb = PathBuilder::new();
            pb.move_to(points[start].x, points[start].y);
            for p in &points[start + 1..=end] {
                pb.line_to(p.x, p.y);
            }
            pb.finish()
        })
        .collect();
    Some(runs)
}

/// One outline of a stroke, filled on its own, and where it ends: for a stroke at most 1 device
/// pixel wide, the butt edges at both ends of its segment (each a pair of points across the
/// line, in the path's coordinates); none for a wider stroke's single outline.
pub(super) struct Piece {
    pub(super) outline: Path,
    ends: Vec<[tiny_skia::Point; 2]>,
}

/// The stroke's pieces (dashed first, if it is), the share of its color they are filled with,
/// and whether they need fine coverage ([`fill_fine`]).
///
/// A stroke wider than 1 device pixel is one outline at its width, with round caps and joins
/// (`LayerKit`'s), and so is a thinner one under a transform that doesn't scale x and y alike
/// (oracle case `stroke_thin_nonuniform`: the holiday scarf, scaled with the cat's breath). One
/// at most 1 pixel wide under one that does is drawn as Core Graphics draws its thin lines
/// (oracle cases `stroke_hairline_*` and `stroke_thin_props`):
/// - 1 pixel wide, at its width's share of the color (a 0.72-px line is a 1-px line at 72 %),
///   so it covers what the thin line covers along its length, spread over the pixels a 1-px
///   line touches;
/// - segment by segment, each with butt caps whatever `lineCap` says and no joins; where
///   segments meet or cross their coverage builds up ([`fill_fine`]);
/// - a curve in two halves split at t = ½, each reaching half the line's width (square) past
///   the split, so they overlap there: a long arc is brighter at its middle, a tight corner
///   (a keycap's, the paper clip's) saturates (oracle case `stroke_thin_props`; tiny corners
///   still come out dimmer than Core Graphics draws them);
/// - except a path that is one straight segment lying along a pixel row or column, which is
///   drawn at its true width with square caps (a round or square `lineCap` adds half the width
///   at each end; a butt one, which `LayerKit` never sets, wouldn't).
///
/// Measured at 0.28 to 2.16 px, solid and dashed: 1.000 px is thin, 1.001 px isn't. Device
/// width is the line width times the transform's scale (√|det|).
pub(super) fn outlines(path: &Path, s: &Stroke, ts: Transform) -> (Vec<Piece>, f32, bool) {
    let scale = (ts.sx * ts.sy - ts.kx * ts.ky).abs().sqrt();
    let device_width = s.width * scale;
    // No width, or a collapsed transform: nothing is drawn.
    let drawn = device_width > 0.0 && device_width.is_finite();
    if !drawn {
        return (vec![], 0.0, false);
    }
    let res = PathStroker::compute_resolution_scale(&ts) * STROKE_PRECISION;
    let dashed = s.dash.as_ref().and_then(|d| {
        // CG repeats an odd-length pattern to make it even.
        let mut d = d.clone();
        if d.len() % 2 == 1 {
            d.extend_from_within(..);
        }
        StrokeDash::new(d, 0.0).and_then(|dash| path.dash(&dash, res))
    });
    let source = dashed.as_ref().unwrap_or(path);
    let fine = device_width <= FINE_STROKE;
    let whole = |cap| {
        let stroke = tiny_skia::Stroke {
            width: s.width,
            line_cap: cap,
            line_join: LineJoin::Round,
            ..tiny_skia::Stroke::default()
        };
        source
            .stroke(&stroke, res)
            .into_iter()
            .map(|outline| Piece {
                outline,
                ends: vec![],
            })
            .collect()
    };
    if device_width > 1.0 || !scales_alike(ts) {
        return (whole(LineCap::Round), 1.0, fine);
    }
    if dashed.is_none() && lies_along_pixels(source, ts) {
        return (whole(LineCap::Square), 1.0, fine);
    }
    let half = s.width / device_width / 2.0;
    let stroke = tiny_skia::Stroke {
        width: 2.0 * half,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Round,
        ..tiny_skia::Stroke::default()
    };
    let pieces = segments(source)
        .into_iter()
        .filter_map(|(segment, from, to, split)| {
            let mut pb = tiny_skia::PathBuilder::new();
            pb.push_path(&segment.stroke(&stroke, res)?);
            // A curve's half reaches half the line's width past the split.
            for (k, (at, d)) in [from, to].into_iter().enumerate() {
                if !split[k] {
                    continue;
                }
                let len = (d.x * d.x + d.y * d.y).sqrt();
                if len == 0.0 {
                    continue;
                }
                let sign = if k == 0 { -1.0 } else { 1.0 };
                let (ux, uy) = (d.x / len * half * sign, d.y / len * half * sign);
                let (nx, ny) = (-uy, ux);
                pb.move_to(at.x + nx, at.y + ny);
                pb.line_to(at.x + nx + ux, at.y + ny + uy);
                pb.line_to(at.x - nx + ux, at.y - ny + uy);
                pb.line_to(at.x - nx, at.y - ny);
                pb.close();
            }
            let outline = pb.finish()?;
            let across = |at: tiny_skia::Point, d: tiny_skia::Point| {
                let len = (d.x * d.x + d.y * d.y).sqrt();
                let n = if len > 0.0 {
                    tiny_skia::Point::from_xy(-d.y / len * half, d.x / len * half)
                } else {
                    tiny_skia::Point::zero()
                };
                [
                    tiny_skia::Point::from_xy(at.x + n.x, at.y + n.y),
                    tiny_skia::Point::from_xy(at.x - n.x, at.y - n.y),
                ]
            };
            let ends = [(from, split[0]), (to, split[1])]
                .into_iter()
                .filter(|(_, s)| !s)
                .map(|(e, _)| across(e.0, e.1))
                .collect();
            Some(Piece { outline, ends })
        })
        .collect();
    (pieces, device_width, fine)
}

/// Whether `ts` scales x and y alike (rotated or not): its columns are as long as each other and
/// at right angles. Core Graphics measures this in doubles, where any difference counts (a
/// 1e-8 one doesn't, 5e-8 does); the transform here is in `f32`, so differences within a few of
/// its ulps are rounding.
fn scales_alike(ts: Transform) -> bool {
    let (a, b) = (ts.sx * ts.sx + ts.ky * ts.ky, ts.kx * ts.kx + ts.sy * ts.sy);
    let dot = ts.sx * ts.kx + ts.ky * ts.sy;
    let tolerance = 1e-6 * (a + b);
    (a - b).abs() <= tolerance && dot.abs() <= tolerance
}

/// Whether `path` is a single straight segment along a pixel row or column under `ts`.
fn lies_along_pixels(path: &Path, ts: Transform) -> bool {
    let mut it = path.segments();
    let (Some(tiny_skia::PathSegment::MoveTo(a)), Some(tiny_skia::PathSegment::LineTo(b))) =
        (it.next(), it.next())
    else {
        return false;
    };
    if it.next().is_some() {
        return false;
    }
    let mut p = [a, b];
    ts.map_points(&mut p);
    let (dx, dy) = ((p[1].x - p[0].x).abs(), (p[1].y - p[0].y).abs());
    (dx < 1e-4) != (dy < 1e-4)
}

/// Subpixels per pixel side for [`fill_fine`].
const FINE: u32 = 4;

/// Fills `pieces` in `c`, their coverage measured on a grid `FINE` times finer than the
/// target's (and anti-aliased within it) and averaged per pixel. tiny-skia's anti-aliasing puts
/// edges on a quarter-pixel grid (4 × 4 samples) where Core Graphics measures exact areas: on a
/// line a pixel or two wide, a quarter pixel is an eighth to a quarter of the line. Here an edge
/// lands within a sixteenth of a pixel.
///
/// Each piece covers a pixel by its area there times `share`. Pieces build up as Core Graphics'
/// thin lines do (measured on T-junctions both ways round, crossings, lines drawn two and three
/// times, polyline corners and the tea mug's snowflake): where a piece ends in a pixel (one of
/// its end edges crosses it) its coverage adds to what is there; where it runs through, the
/// larger of the two plus a quarter of the smaller. Either way at most full. Then `c` (the
/// stroke's color at the layer's opacity) is painted through that coverage.
///
/// The buffers come from `scratch` and only the pixels a piece covers are visited, so scattered
/// thin paths (far snowflakes) cost what they cover, not their bounding box.
pub(super) fn fill_fine(
    target: &mut PixmapMut,
    pieces: &[Piece],
    share: f32,
    c: Color,
    ts: Transform,
    scratch: &mut FineScratch,
) {
    let (tw, th) = (target.width() as i32, target.height() as i32);
    let region = pieces
        .iter()
        .fold(None, |b, p| Bounds::union(b, Bounds::of(&p.outline, ts)));
    let Some(region) = region.and_then(|b| b.pixels().clip(0, 0, tw, th)) else {
        return;
    };
    let (rx, ry, rw, rh) = region.xywh();
    let f = FINE as usize;
    let samples = (FINE * FINE) as f32;
    // Coverage per pixel of the region, built up piece by piece: zero but where `touched` says.
    let area = rw as usize * rh as usize;
    if scratch.covered.len() < area {
        scratch.covered.resize(area, 0.0);
    }
    let FineScratch {
        covered,
        touched,
        mask: mask_data,
        ends,
    } = scratch;
    for piece in pieces {
        let Some(at) = Bounds::of(&piece.outline, ts)
            .and_then(|b| b.pixels().clip(rx, ry, rx + rw as i32, ry + rh as i32))
        else {
            continue;
        };
        let (px, py, pw, ph) = at.xywh();
        let mut data = std::mem::take(mask_data);
        data.clear();
        data.resize((pw * FINE) as usize * (ph * FINE) as usize, 0);
        let Some(mut mask) = IntSize::from_wh(pw * FINE, ph * FINE)
            .and_then(|size| tiny_skia::Mask::from_vec(data, size))
        else {
            continue;
        };
        let local = ts
            .post_translate(-px as f32, -py as f32)
            .post_scale(FINE as f32, FINE as f32);
        mask.fill_path(&piece.outline, FillRule::Winding, true, local);
        // The pixels of the piece's rect its end edges cross.
        ends.clear();
        ends.resize(pw as usize * ph as usize, false);
        for edge in &piece.ends {
            let mut e = *edge;
            ts.map_points(&mut e);
            for i in 0..=32 {
                let t = i as f32 / 32.0;
                let (x, y) = (
                    e[0].x + (e[1].x - e[0].x) * t,
                    e[0].y + (e[1].y - e[0].y) * t,
                );
                if x.is_finite() && y.is_finite() {
                    let (ex, ey) = (x.floor() as i32 - px, y.floor() as i32 - py);
                    if (0..pw as i32).contains(&ex) && (0..ph as i32).contains(&ey) {
                        ends[ey as usize * pw as usize + ex as usize] = true;
                    }
                }
            }
        }
        let width = pw as usize * f;
        for y in 0..ph as usize {
            let rows = &mask.data()[y * f * width..(y + 1) * f * width];
            for x in 0..pw as usize {
                let mut sum = 0u32;
                for row in rows.chunks_exact(width) {
                    sum += row[x * f..x * f + f].iter().map(|&m| m as u32).sum::<u32>();
                }
                if sum == 0 {
                    continue;
                }
                let new = sum as f32 / (255.0 * samples) * share;
                let (gx, gy) = (px + x as i32, py + y as i32);
                let i = (gy - ry) as usize * rw as usize + (gx - rx) as usize;
                let v = &mut covered[i];
                if *v == 0.0 {
                    touched.push(i as u32);
                }
                *v = if ends[y * pw as usize + x] {
                    *v + new
                } else if new > *v {
                    new + *v / 4.0
                } else {
                    *v + new / 4.0
                };
                *v = math::min(*v as f64, 1.0) as f32;
            }
        }
        *mask_data = mask.take();
    }
    // `c` through the coverage, over the target as `draw_pixmap` puts a layer of it there.
    let rgb = [c.red(), c.green(), c.blue()];
    let alpha = c.alpha();
    let data = target.data_mut();
    for &i in touched.iter() {
        let v = &mut covered[i as usize];
        let a = *v * alpha;
        *v = 0.0;
        if a <= 0.0 {
            continue;
        }
        let level = |x: f32| (x * a * 255.0).round() as u8;
        let (x, y) = (rx + (i % rw) as i32, ry + (i / rw) as i32);
        let at = (y * tw + x) as usize * 4;
        let px = [level(rgb[0]), level(rgb[1]), level(rgb[2]), level(1.0)];
        composite::over(px, &mut data[at..at + 4], 1.0);
    }
    touched.clear();
}

/// What [`fill_fine`] reuses from call to call: coverage per pixel (all zero between calls), the
/// pixels a call covered, a piece's fine mask and its end pixels.
#[derive(Default)]
pub(crate) struct FineScratch {
    covered: Vec<f32>,
    touched: Vec<u32>,
    mask: Vec<u8>,
    ends: Vec<bool>,
}

/// `path`'s segments (lines and curves, closing lines included), each a path of its own, with
/// where it starts and ends and its direction there (`(point, direction)`).
#[allow(clippy::type_complexity)]
fn segments(
    path: &Path,
) -> Vec<(
    Path,
    (tiny_skia::Point, tiny_skia::Point),
    (tiny_skia::Point, tiny_skia::Point),
    [bool; 2],
)> {
    use tiny_skia::Point as P;
    let mut out = vec![];
    let (mut start, mut last) = (P::zero(), P::zero());
    let piece = |from: P, f: &dyn Fn(&mut tiny_skia::PathBuilder)| {
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(from.x, from.y);
        f(&mut pb);
        pb.finish()
    };
    let towards = |a: P, b: P| P::from_xy(b.x - a.x, b.y - a.y);
    let mid = |a: P, b: P| P::from_xy((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    // The first of `ds` that has a length (a curve's control points can sit on its ends).
    let first = |ds: &[P]| {
        ds.iter()
            .copied()
            .find(|d| d.x != 0.0 || d.y != 0.0)
            .unwrap_or(P::zero())
    };
    for seg in path.segments() {
        let made = match seg {
            tiny_skia::PathSegment::MoveTo(p) => {
                (start, last) = (p, p);
                continue;
            }
            tiny_skia::PathSegment::LineTo(p) => {
                let d = towards(last, p);
                let made = piece(last, &|pb| pb.line_to(p.x, p.y))
                    .map(|m| (m, (last, d), (p, d), [false, false]));
                last = p;
                made
            }
            tiny_skia::PathSegment::QuadTo(c, p) => {
                // Halved at t = ½, as Core Graphics draws a thin curve.
                let (a, b) = (mid(last, c), mid(c, p));
                let m = mid(a, b);
                let d0 = first(&[towards(last, c), towards(last, p)]);
                let dm = first(&[towards(a, b), towards(last, p)]);
                let d1 = first(&[towards(c, p), towards(last, p)]);
                out.extend(
                    piece(last, &|pb| pb.quad_to(a.x, a.y, m.x, m.y))
                        .map(|q| (q, (last, d0), (m, dm), [false, true])),
                );
                let made = piece(m, &|pb| pb.quad_to(b.x, b.y, p.x, p.y))
                    .map(|q| (q, (m, dm), (p, d1), [true, false]));
                last = p;
                made
            }
            tiny_skia::PathSegment::CubicTo(c1, c2, p) => {
                let (a, b, e) = (mid(last, c1), mid(c1, c2), mid(c2, p));
                let (f, g) = (mid(a, b), mid(b, e));
                let m = mid(f, g);
                let d0 = first(&[towards(last, c1), towards(last, c2), towards(last, p)]);
                let dm = first(&[towards(f, g), towards(last, p)]);
                let d1 = first(&[towards(c2, p), towards(c1, p), towards(last, p)]);
                out.extend(
                    piece(last, &|pb| pb.cubic_to(a.x, a.y, f.x, f.y, m.x, m.y))
                        .map(|q| (q, (last, d0), (m, dm), [false, true])),
                );
                let made = piece(m, &|pb| pb.cubic_to(g.x, g.y, e.x, e.y, p.x, p.y))
                    .map(|q| (q, (m, dm), (p, d1), [true, false]));
                last = p;
                made
            }
            tiny_skia::PathSegment::Close => {
                let d = towards(last, start);
                let made = (last != start)
                    .then(|| piece(last, &|pb| pb.line_to(start.x, start.y)))
                    .flatten()
                    .map(|m| (m, (last, d), (start, d), [false, false]));
                last = start;
                made
            }
        };
        out.extend(made);
    }
    out
}
