//! Fine coverage for strokes wider than [`super::stroke`]'s thin ones.
//!
//! tiny-skia anti-aliases on a 4 × 4 grid: an edge lands on a quarter pixel, so a pixel it
//! crosses can be off by up to an eighth of full coverage (32 levels where an opaque stroke meets
//! the clear). Core Graphics measures each pixel's covered area. Where a wide stroke's edge runs
//! almost along a pixel row or column, tiny-skia's error stays on one side for many pixels and
//! a 2 × 2 block shows it (the headphones' band at 180 pt, a confetti streamer at 320 pt; oracle
//! case `stroke_wide_edges`).
//!
//! So a wide stroke's outline is filled here on [`ROWS`] lines per pixel row, each measured
//! exactly along the row: the edges' crossings of the line (curves flattened to within
//! [`TOLERANCE`]) give the spans the non-zero rule fills, and each span covers the pixels it
//! reaches by the length it runs in them. An edge lands within a 32nd of a pixel across the
//! rows, exactly along them, and where the outline overlaps itself (a sharp turn, round caps
//! meeting) it is filled once, as tiny-skia fills it.

use super::{Bounds, composite};
use tiny_skia::{Color, Path, PathSegment, PixmapMut, Point, Transform};

/// Sample lines per pixel row.
const ROWS: usize = 16;

/// How far, in device pixels, a flattened curve may stray from the curve.
const TOLERANCE: f32 = 0.02;

/// What [`fill_fine`] reuses from call to call.
#[derive(Default)]
pub(crate) struct Scratch {
    edges: Vec<Edge>,
    active: Vec<usize>,
    crossings: Vec<(f32, i32)>,
    /// One pixel row's coverage steps (all zero between rows).
    row: Vec<f32>,
}

/// An edge going down from `y0` to `y1` (device pixels), `dir` +1 if the path runs down it.
#[derive(Clone, Copy)]
struct Edge {
    x0: f32,
    y0: f32,
    y1: f32,
    dxdy: f32,
    dir: i32,
}

/// Fills `path` (non-zero) through `ts` in `c` over `target`, finely (see the module).
pub(crate) fn fill_fine(
    target: &mut PixmapMut,
    path: &Path,
    c: Color,
    ts: Transform,
    scratch: &mut Scratch,
) {
    let (tw, th) = (target.width() as i32, target.height() as i32);
    let Some(region) = Bounds::of(path, ts).and_then(|b| b.pixels().clip(0, 0, tw, th)) else {
        return;
    };
    let (rx, ry, rw, rh) = region.xywh();
    let Scratch {
        edges,
        active,
        crossings,
        row,
    } = scratch;
    edges.clear();
    flatten(path, ts, &mut |a, b| {
        if a.y == b.y || !(a.y.is_finite() && b.y.is_finite() && a.x.is_finite() && b.x.is_finite())
        {
            return;
        }
        let (dir, a, b) = if a.y < b.y { (1, a, b) } else { (-1, b, a) };
        edges.push(Edge {
            x0: a.x,
            y0: a.y,
            y1: b.y,
            dxdy: (b.x - a.x) / (b.y - a.y),
            dir,
        });
    });
    edges.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    // One cell more than the row: a span's end steps down past its last pixel.
    let w = rw as usize + 1;
    if row.len() < w {
        row.resize(w, 0.0);
    }
    let (left, right) = (rx as f32, (rx + rw as i32) as f32);
    let step = 1.0 / ROWS as f32;
    let rgb = [c.red(), c.green(), c.blue()];
    let alpha = c.alpha();
    let data = target.data_mut();
    active.clear();
    let mut next = 0;
    for y in ry..ry + rh as i32 {
        let mut any = false;
        for k in 0..ROWS {
            let sy = y as f32 + (k as f32 + 0.5) * step;
            while next < edges.len() && edges[next].y0 <= sy {
                active.push(next);
                next += 1;
            }
            active.retain(|&i| edges[i].y1 > sy);
            crossings.clear();
            for &i in active.iter() {
                let e = &edges[i];
                crossings.push((e.x0 + (sy - e.y0) * e.dxdy, e.dir));
            }
            if crossings.is_empty() {
                continue;
            }
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut winding = 0;
            let mut from = 0.0;
            for &(x, dir) in crossings.iter() {
                let was = winding;
                winding += dir;
                if was == 0 && winding != 0 {
                    from = x;
                } else if was != 0 && winding == 0 {
                    // The span from `from` to `x`, held to the region.
                    let a = if from > left { from } else { left };
                    let b = if x < right { x } else { right };
                    if b > a {
                        step_at(row, a - left, step);
                        step_at(row, b - left, -step);
                        any = true;
                    }
                }
            }
        }
        if !any {
            continue;
        }
        let mut cover = 0.0f32;
        for (i, cell) in row[..w].iter_mut().enumerate() {
            cover += *cell;
            *cell = 0.0;
            if i == w - 1 {
                break;
            }
            let v = if cover < 1.0 { cover } else { 1.0 };
            let a = v * alpha;
            if a <= 0.0 {
                continue;
            }
            let level = |x: f32| (x * a * 255.0).round() as u8;
            let at = (y * tw + rx + i as i32) as usize * 4;
            let px = [level(rgb[0]), level(rgb[1]), level(rgb[2]), level(1.0)];
            composite::over(px, &mut data[at..at + 4], 1.0);
        }
    }
}

/// A step of `by` in coverage starting at `x` (pixels from the row's left): the pixel `x` lies
/// in takes the part of it right of `x`, the next the rest.
fn step_at(row: &mut [f32], x: f32, by: f32) {
    let i = x.floor();
    let f = x - i;
    let i = i as usize;
    row[i] += by * (1.0 - f);
    if f > 0.0 {
        row[i + 1] += by * f;
    }
}

/// `path` through `ts` as lines (`line(from, to)`, device pixels), its curves flattened and
/// every contour closed.
fn flatten(path: &Path, ts: Transform, line: &mut dyn FnMut(Point, Point)) {
    let map = |p: Point| {
        let mut q = [p];
        ts.map_points(&mut q);
        q[0]
    };
    let (mut start, mut last) = (Point::zero(), Point::zero());
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                line(last, start);
                (start, last) = (map(p), map(p));
            }
            PathSegment::LineTo(p) => {
                let p = map(p);
                line(last, p);
                last = p;
            }
            PathSegment::QuadTo(q, p) => {
                let (a, q, p) = (last, map(q), map(p));
                let n = pieces(len(a.x - 2.0 * q.x + p.x, a.y - 2.0 * q.y + p.y) / 4.0);
                for i in 1..=n {
                    let t = i as f32 / n as f32;
                    let u = 1.0 - t;
                    let next = Point::from_xy(
                        u * u * a.x + 2.0 * u * t * q.x + t * t * p.x,
                        u * u * a.y + 2.0 * u * t * q.y + t * t * p.y,
                    );
                    line(last, next);
                    last = next;
                }
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let (a, c1, c2, p) = (last, map(c1), map(c2), map(p));
                let d1 = len(a.x - 2.0 * c1.x + c2.x, a.y - 2.0 * c1.y + c2.y);
                let d2 = len(c1.x - 2.0 * c2.x + p.x, c1.y - 2.0 * c2.y + p.y);
                let n = pieces(if d1 > d2 { d1 } else { d2 } * 3.0 / 4.0);
                for i in 1..=n {
                    let t = i as f32 / n as f32;
                    let u = 1.0 - t;
                    let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    let next = Point::from_xy(
                        b0 * a.x + b1 * c1.x + b2 * c2.x + b3 * p.x,
                        b0 * a.y + b1 * c1.y + b2 * c2.y + b3 * p.y,
                    );
                    line(last, next);
                    last = next;
                }
            }
            PathSegment::Close => {
                line(last, start);
                last = start;
            }
        }
    }
    line(last, start);
}

fn len(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// How many lines a curve whose chord strays by up to `err` pixels is flattened into: the error
/// falls with the square of their number.
fn pieces(err: f32) -> usize {
    let n = (err / TOLERANCE).sqrt().ceil();
    if n.is_finite() && n >= 1.0 {
        if n < 1000.0 { n as usize } else { 1000 }
    } else {
        1
    }
}
