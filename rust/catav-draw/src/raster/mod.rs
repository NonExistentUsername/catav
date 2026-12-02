//! The rasterizer: paints a [`DisplayList`] into a premultiplied RGBA `tiny_skia::Pixmap` the way
//! `CALayer.render(in:)` paints the layer tree (sRGB values blended as they are, 8 bits).
//!
//! - **Order:** children in list order; `zPosition` doesn't exist here, as `render(in:)` ignores it.
//! - **Transforms:** a group's transform maps its children into its parent's space.
//! - **Opacity:** a group (or a shape with both fill and stroke) whose subtree holds more than
//!   one primitive is drawn offscreen and composited once at its opacity; a single primitive
//!   takes the opacity into its paint, which is the same picture.
//! - **Masks:** the masked group is drawn offscreen, multiplied by the mask's rendered alpha
//!   (nested masks nest offscreens), then composited.
//! - **Shapes:** non-zero fill, then the stroke on top. Strokes are always turned into outlines
//!   and filled, so thin lines get true coverage instead of tiny-skia's alpha-scaled hairlines.
//!   A stroke at most 1 device pixel wide is drawn as Core Graphics draws one (1 px wide at its
//!   width's share of the color, butt caps, segment by segment), and one at most 2 px wide has
//!   its coverage measured on a 16 × 16 grid instead of tiny-skia's 4 × 4 (`outlines`).
//! - **Shadows** (see [`blur`]): a shadowed group's content is drawn offscreen; its shadow is the
//!   content's alpha (or the shadow's `path`, filled, when it has one), blurred, tinted and
//!   offset. The shadow is composited first, then the content, **each** at the group's opacity:
//!   `render(in:)` lets the shadow show through a half-transparent layer. An ancestor's opacity
//!   composites both first, like any subtree. A mask on the shadowed group clips both.
//! - **Text:** the [`Fonts`] lay a run out and outline its glyphs ([`text`]); the glyphs are
//!   filled in the run's color.

pub mod blur;
mod cache;
pub mod text;

pub use cache::Cache;

use crate::color::RGBA;
use crate::display_list::{DisplayList, Mask, Node, Paint, Shadow, Stroke, TextRun};
use catav_core::math;
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient,
    MaskType, Path, PathStroker, Pixmap, PixmapMut, PixmapPaint, Shader, SpreadMode, StrokeDash,
    Transform,
};

/// Glyph outlines for text runs: the platform's fonts (`fonts::MacFonts` on the Mac), laying a
/// run out as `CATextLayer` does ([`text::line_transform`]).
pub trait Fonts {
    /// The run's glyphs as filled paths, in the run's canvas coordinates.
    fn glyph_paths(&self, run: &TextRun) -> Vec<Path>;

    /// The run's line width in canvas units, as `NSString.size(withAttributes:)` measures it
    /// (the pop-up sizes its bubble with it).
    fn line_width(&self, run: &TextRun) -> f32;
}

/// Paints `list` over `target`. `base` maps canvas units to the target's pixels (for catsnap
/// parity: `scale(2k)` and up by `frac(2H)` rows, map §2.8).
pub fn render(
    list: &DisplayList,
    target: &mut Pixmap,
    base: Transform,
    fonts: &dyn Fonts,
    cache: &mut Cache,
) {
    let mut r = Raster {
        cache,
        fonts,
        width: target.width(),
        height: target.height(),
    };
    r.node(&list.root, &mut target.as_mut(), base, 1.0);
}

struct Raster<'a> {
    cache: &'a mut Cache,
    fonts: &'a dyn Fonts,
    width: u32,
    height: u32,
}

impl Raster<'_> {
    /// Draws `node` at `ts`, with `alpha` from enclosing single-primitive groups.
    fn node(&mut self, node: &Node, target: &mut PixmapMut, ts: Transform, alpha: f32) {
        match node {
            Node::Group {
                transform,
                opacity,
                mask,
                shadow,
                children,
                ..
            } => {
                let a = alpha * unit(*opacity);
                if a <= 0.0 {
                    return;
                }
                let ts = ts.pre_concat(*transform);
                if let Some(s) = shadow.as_ref().filter(|s| casts(s)) {
                    self.shadowed(target, s, a, mask.as_ref(), ts, children);
                } else if mask.is_some() || (*opacity < 1.0 && primitives(children) > 1) {
                    self.offscreen(target, a, mask.as_ref(), ts, |r, layer| {
                        for c in children {
                            r.node(c, layer, ts, 1.0);
                        }
                    });
                } else {
                    for c in children {
                        self.node(c, target, ts, a);
                    }
                }
            }
            Node::Shape {
                path, fill, stroke, ..
            } => {
                if alpha < 1.0 && fill.is_some() && stroke.is_some() {
                    self.offscreen(target, alpha, None, ts, |r, layer| {
                        r.shape(layer, path, fill.as_ref(), stroke.as_ref(), ts, 1.0);
                    });
                } else {
                    self.shape(target, path, fill.as_ref(), stroke.as_ref(), ts, alpha);
                }
            }
            Node::Text(run) => {
                if !run.text.is_empty() {
                    text::draw(target, run, &self.fonts.glyph_paths(run), ts, alpha);
                }
            }
        }
    }

    /// A group with a shadow: its content offscreen, the shadow of that content's alpha (or of
    /// the shadow's path), then shadow and content composited one after the other at `alpha`,
    /// through the group's mask if it has one.
    ///
    /// Every pass works on the subtree's own device bounds, not the target's: the content is
    /// drawn into a layer just that size, under `ts` moved to its corner. Core Graphics casts
    /// shadows from content past the bitmap's edges too, so those bounds are clipped to the
    /// target grown by the blur's reach and the offset, not to the target.
    fn shadowed(
        &mut self,
        target: &mut PixmapMut,
        s: &Shadow,
        alpha: f32,
        mask: Option<&Mask>,
        ts: Transform,
        children: &[Node],
    ) {
        if s.path.is_none() && primitives(children) == 0 {
            // Nothing drawn, nothing cast: the ground shadows under `render(in:)`.
            return;
        }
        let sigma = blur::sigma_for(s.radius, blur::device_scale(ts));
        let offset = blur::offset_px(s.offset, ts);
        let margin =
            (blur::reach(sigma) + offset.0.unsigned_abs().max(offset.1.unsigned_abs())) as i32;
        let mut drawn = self.bounds(children, ts);
        if let Some(path) = &s.path {
            drawn = Bounds::union(drawn, Bounds::of(path, ts));
        }
        let (tw, th) = (self.width as i32, self.height as i32);
        let Some(region) =
            drawn.and_then(|b| b.pixels().clip(-margin, -margin, tw + margin, th + margin))
        else {
            return;
        };
        let (rx, ry, rw, rh) = region.xywh();
        let local = ts.post_translate(-rx as f32, -ry as f32);
        let content = self.sized(rw, rh, |r| {
            let mut layer = r.cache.take(rw, rh)?;
            for c in children {
                r.node(c, &mut layer.as_mut(), local, 1.0);
            }
            Some(layer)
        });
        let Some(content) = content else {
            return;
        };
        let rgba = {
            let p = color(s.color, s.opacity).premultiply();
            [p.red(), p.green(), p.blue(), p.alpha()]
        };
        // Positions relative to the region's corner.
        let cast = match &s.path {
            Some(path) => tiny_skia::Mask::new(rw, rh).and_then(|mut m| {
                m.fill_path(path, FillRule::Winding, true, local);
                blur::cast(m.data(), 1, rw, sigma, rgba, offset)
            }),
            None => blur::cast(content.data(), 4, rw, sigma, rgba, offset),
        };
        // The shadow, then the content, each at `alpha`, with the region's corner at (x, y).
        let composite = |into: &mut PixmapMut, x: i32, y: i32| {
            let paint = PixmapPaint {
                opacity: alpha,
                blend_mode: BlendMode::SourceOver,
                quality: FilterQuality::Nearest,
            };
            if let Some(c) = &cast {
                let at = (x + c.x, y + c.y);
                into.draw_pixmap(
                    at.0,
                    at.1,
                    c.pixmap.as_ref(),
                    &paint,
                    Transform::identity(),
                    None,
                );
            }
            into.draw_pixmap(x, y, content.as_ref(), &paint, Transform::identity(), None);
        };
        match mask {
            None => composite(target, rx, ry),
            Some(mk) => {
                // Shadow and content together, masked, over what they cover of the target.
                let mut covered = region;
                if let Some(c) = &cast {
                    let (w, h) = (c.pixmap.width() as i32, c.pixmap.height() as i32);
                    covered = covered.union(PixelRect::new(
                        rx + c.x,
                        ry + c.y,
                        rx + c.x + w,
                        ry + c.y + h,
                    ));
                }
                if let Some(covered) = covered.clip(0, 0, tw, th) {
                    let (ux, uy, uw, uh) = covered.xywh();
                    let at = ts.post_translate(-ux as f32, -uy as f32);
                    let alpha_of = self.sized(uw, uh, |r| r.mask(mk, at));
                    if let (Some(mut layer), Some(m)) = (self.cache.take(uw, uh), alpha_of) {
                        composite(&mut layer.as_mut(), rx - ux, ry - uy);
                        layer.apply_mask(&m);
                        let paint = PixmapPaint::default();
                        target.draw_pixmap(
                            ux,
                            uy,
                            layer.as_ref(),
                            &paint,
                            Transform::identity(),
                            None,
                        );
                        self.cache.give(layer);
                    }
                }
            }
        }
        self.cache.give(content);
    }

    /// Runs `f` with the layers it takes (offscreens, masks) `width` × `height`.
    fn sized<R>(&mut self, width: u32, height: u32, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = (self.width, self.height);
        (self.width, self.height) = (width, height);
        let out = f(self);
        (self.width, self.height) = saved;
        out
    }

    /// An outer bound, in device pixels, of what `nodes` draw under `ts`: paths' boxes through
    /// the transform, grown by half a stroke; glyphs; nested shadows grown by their reach and
    /// offset. Masks only take away, so they are left out. `None` when nothing draws.
    fn bounds(&self, nodes: &[Node], ts: Transform) -> Option<Bounds> {
        let mut out = None;
        for node in nodes {
            let b = match node {
                Node::Shape {
                    path, fill, stroke, ..
                } => {
                    let width = stroke.as_ref().map_or(0.0, |s| s.width);
                    let stroked = width > 0.0;
                    if fill.is_none() && !stroked {
                        None
                    } else {
                        let half = if stroked {
                            width / 2.0 * stretch(ts)
                        } else {
                            0.0
                        };
                        Bounds::of(path, ts).map(|b| b.grown(half))
                    }
                }
                Node::Group {
                    transform,
                    opacity,
                    shadow,
                    children,
                    ..
                } => {
                    if unit(*opacity).is_nan() || unit(*opacity) <= 0.0 {
                        None
                    } else {
                        let ts = ts.pre_concat(*transform);
                        let mut b = self.bounds(children, ts);
                        if let Some(s) = shadow.as_ref().filter(|s| casts(s)) {
                            if let Some(path) = &s.path {
                                b = Bounds::union(b, Bounds::of(path, ts));
                            }
                            let sigma = blur::sigma_for(s.radius, blur::device_scale(ts));
                            let (dx, dy) = blur::offset_px(s.offset, ts);
                            let spread =
                                blur::reach(sigma) + dx.unsigned_abs().max(dy.unsigned_abs());
                            b = b.map(|b| b.grown(spread as f32));
                        }
                        b
                    }
                }
                Node::Text(run) => {
                    if run.text.is_empty() {
                        None
                    } else {
                        // A pixel more: `CATextLayer` moves its text by under one.
                        let glyphs = self.fonts.glyph_paths(run);
                        let b = glyphs
                            .iter()
                            .fold(None, |b, g| Bounds::union(b, Bounds::of(g, ts)));
                        b.map(|b| b.grown(1.0))
                    }
                }
            };
            out = Bounds::union(out, b);
        }
        out
    }

    /// Draws into a cleared layer the size of the target, masks it, and composites it at `alpha`.
    fn offscreen(
        &mut self,
        target: &mut PixmapMut,
        alpha: f32,
        mask: Option<&Mask>,
        ts: Transform,
        draw: impl FnOnce(&mut Self, &mut PixmapMut),
    ) {
        let Some(mut layer) = self.cache.take(self.width, self.height) else {
            return;
        };
        draw(self, &mut layer.as_mut());
        if let Some(m) = mask.and_then(|m| self.mask(m, ts)) {
            layer.apply_mask(&m);
        }
        let paint = PixmapPaint {
            opacity: alpha,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };
        target.draw_pixmap(0, 0, layer.as_ref(), &paint, Transform::identity(), None);
        self.cache.give(layer);
    }

    /// A mask's alpha at `ts`: its nodes rendered.
    fn mask(&mut self, mask: &Mask, ts: Transform) -> Option<tiny_skia::Mask> {
        let Mask::Shapes(nodes) = mask;
        let mut layer = self.cache.take(self.width, self.height)?;
        for n in nodes {
            self.node(n, &mut layer.as_mut(), ts, 1.0);
        }
        let m = tiny_skia::Mask::from_pixmap(layer.as_ref(), MaskType::Alpha);
        self.cache.give(layer);
        Some(m)
    }

    fn shape(
        &mut self,
        target: &mut PixmapMut,
        path: &Path,
        fill: Option<&Paint>,
        stroke: Option<&Stroke>,
        ts: Transform,
        alpha: f32,
    ) {
        if let Some(shader) = fill.and_then(|f| shader(f, alpha)) {
            target.fill_path(path, &paint(shader), FillRule::Winding, ts, None);
        }
        if let Some(s) = stroke {
            let (outlines, coverage, fine) = outlines(path, s, ts);
            let c = color(s.color, alpha * coverage);
            if fine {
                fill_fine(target, &outlines, c, ts);
            } else {
                let shader = Shader::SolidColor(c);
                for outline in &outlines {
                    target.fill_path(outline, &paint(shader.clone()), FillRule::Winding, ts, None);
                }
            }
        }
    }
}

/// A box in device pixels (floating), for the shadow's working region.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Bounds {
    /// `path`'s box through `ts` (its four corners mapped), or `None` if not finite.
    fn of(path: &Path, ts: Transform) -> Option<Bounds> {
        let r = path.bounds();
        let mut corners = [
            tiny_skia::Point::from_xy(r.left(), r.top()),
            tiny_skia::Point::from_xy(r.right(), r.top()),
            tiny_skia::Point::from_xy(r.left(), r.bottom()),
            tiny_skia::Point::from_xy(r.right(), r.bottom()),
        ];
        ts.map_points(&mut corners);
        let mut b = Bounds {
            x0: f32::INFINITY,
            y0: f32::INFINITY,
            x1: f32::NEG_INFINITY,
            y1: f32::NEG_INFINITY,
        };
        for p in corners {
            if !p.x.is_finite() || !p.y.is_finite() {
                return None;
            }
            b.x0 = if p.x < b.x0 { p.x } else { b.x0 };
            b.y0 = if p.y < b.y0 { p.y } else { b.y0 };
            b.x1 = if p.x > b.x1 { p.x } else { b.x1 };
            b.y1 = if p.y > b.y1 { p.y } else { b.y1 };
        }
        Some(b)
    }

    fn union(a: Option<Bounds>, b: Option<Bounds>) -> Option<Bounds> {
        match (a, b) {
            (Some(a), Some(b)) => Some(Bounds {
                x0: if b.x0 < a.x0 { b.x0 } else { a.x0 },
                y0: if b.y0 < a.y0 { b.y0 } else { a.y0 },
                x1: if b.x1 > a.x1 { b.x1 } else { a.x1 },
                y1: if b.y1 > a.y1 { b.y1 } else { a.y1 },
            }),
            (a, None) => a,
            (None, b) => b,
        }
    }

    fn grown(self, d: f32) -> Bounds {
        Bounds {
            x0: self.x0 - d,
            y0: self.y0 - d,
            x1: self.x1 + d,
            y1: self.y1 + d,
        }
    }

    /// The pixels it touches, and one more on every side for anti-aliasing. Saturates far out.
    fn pixels(self) -> PixelRect {
        PixelRect::new(
            (self.x0.floor() as i32).saturating_sub(1),
            (self.y0.floor() as i32).saturating_sub(1),
            (self.x1.ceil() as i32).saturating_add(1),
            (self.y1.ceil() as i32).saturating_add(1),
        )
    }
}

/// A rect of whole pixels, from (x0, y0) up to (x1, y1) exclusive.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct PixelRect {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl PixelRect {
    fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> PixelRect {
        PixelRect { x0, y0, x1, y1 }
    }

    /// Within (x0, y0)–(x1, y1); `None` if nothing is left.
    fn clip(self, x0: i32, y0: i32, x1: i32, y1: i32) -> Option<PixelRect> {
        let r = PixelRect::new(
            self.x0.max(x0),
            self.y0.max(y0),
            self.x1.min(x1),
            self.y1.min(y1),
        );
        (r.x0 < r.x1 && r.y0 < r.y1).then_some(r)
    }

    fn union(self, o: PixelRect) -> PixelRect {
        PixelRect::new(
            self.x0.min(o.x0),
            self.y0.min(o.y0),
            self.x1.max(o.x1),
            self.y1.max(o.y1),
        )
    }

    /// (x, y, width, height).
    fn xywh(self) -> (i32, i32, u32, u32) {
        (
            self.x0,
            self.y0,
            (self.x1 - self.x0) as u32,
            (self.y1 - self.y0) as u32,
        )
    }
}

/// An upper bound on how far `ts` stretches a unit length (its Frobenius norm): a stroke's half
/// width reaches no further than that many device pixels per unit.
fn stretch(ts: Transform) -> f32 {
    (ts.sx * ts.sx + ts.kx * ts.kx + ts.ky * ts.ky + ts.sy * ts.sy).sqrt()
}

/// Whether a shadow draws anything: some opacity, a color that isn't clear.
fn casts(s: &Shadow) -> bool {
    unit(s.opacity) > 0.0 && unit(s.color.a as f32) > 0.0
}

/// How many primitives a subtree draws, counted up to 2 (all an opacity decision needs).
fn primitives(nodes: &[Node]) -> usize {
    let mut n = 0;
    for node in nodes {
        n += match node {
            Node::Shape { fill, stroke, .. } => fill.is_some() as usize + stroke.is_some() as usize,
            Node::Group {
                opacity,
                shadow,
                children,
                ..
            } => {
                if *opacity <= 0.0 {
                    0
                } else {
                    primitives(children) + shadow.as_ref().is_some_and(casts) as usize
                }
            }
            Node::Text(_) => 1,
        };
        if n > 1 {
            return n;
        }
    }
    n
}

pub(crate) fn paint(shader: Shader<'static>) -> tiny_skia::Paint<'static> {
    tiny_skia::Paint {
        shader,
        anti_alias: true,
        ..tiny_skia::Paint::default()
    }
}

/// `v` held to 0 … 1 (NaN stays NaN, and the color it makes is dropped).
fn unit(v: f32) -> f32 {
    math::min(math::max(v as f64, 0.0), 1.0) as f32
}

pub(crate) fn color(c: RGBA, alpha: f32) -> Color {
    let ch = |v: f64| unit(v as f32);
    Color::from_rgba(ch(c.r), ch(c.g), ch(c.b), ch(c.a) * unit(alpha)).unwrap_or(Color::TRANSPARENT)
}

fn shader(p: &Paint, alpha: f32) -> Option<Shader<'static>> {
    match p {
        Paint::Solid(c) => Some(Shader::SolidColor(color(*c, alpha))),
        Paint::Linear {
            start,
            end,
            stops,
            unit_frame,
        } => {
            let f = unit_frame.standardized();
            if f.is_empty() {
                return None;
            }
            let stops = gradient_stops(stops, alpha);
            // Unit space onto the frame: CA evaluates the gradient there, not on the canvas.
            let unit = Transform::from_row(
                f.width() as f32,
                0.0,
                0.0,
                f.height() as f32,
                f.min_x() as f32,
                f.min_y() as f32,
            );
            let pt = |p: catav_core::geom::Point| tiny_skia::Point::from_xy(p.x as f32, p.y as f32);
            LinearGradient::new(pt(*start), pt(*end), stops, SpreadMode::Pad, unit)
        }
    }
}

/// Between two stops of different colors, CA blends in Generic RGB, not sRGB (see
/// `RGBA::gradient_mix`). tiny-skia blends linearly in sRGB, so each span gets this many
/// pieces, short enough that the difference stays under half a level.
const GRADIENT_PIECES: usize = 8;

fn gradient_stops(stops: &[(f32, RGBA)], alpha: f32) -> Vec<GradientStop> {
    let mut out = Vec::new();
    for (i, &(at, c)) in stops.iter().enumerate() {
        if i > 0 {
            let (at0, c0) = stops[i - 1];
            if (c0.r, c0.g, c0.b) != (c.r, c.g, c.b) {
                for j in 1..GRADIENT_PIECES {
                    let t = j as f64 / GRADIENT_PIECES as f64;
                    let mid = RGBA::gradient_mix(c0, c, t);
                    out.push(GradientStop::new(
                        at0 + (at - at0) * t as f32,
                        color(mid, alpha),
                    ));
                }
            }
        }
        // Every color makes the round trip through Generic RGB, clipped to its gamut as CA's is.
        out.push(GradientStop::new(
            at,
            color(RGBA::gradient_mix(c, c, 0.0), alpha),
        ));
    }
    out
}

/// Strokes at most this many device pixels wide have their coverage measured finely
/// ([`fill_fine`]).
const FINE_STROKE: f32 = 2.0;

/// How much finer than tiny-skia's default a stroke's outline follows its curves. At the
/// default, the offset of a tight curve (a confetti streamer's S) strays by a third of a pixel
/// where Core Graphics' doesn't.
const STROKE_PRECISION: f32 = 4.0;

/// The stroke's outlines (dashed first, if it is), each composited on its own, the share of its
/// color they are filled with, and whether they need fine coverage ([`fill_fine`]).
///
/// A stroke wider than 1 device pixel is one outline at its width, with round caps and joins
/// (`LayerKit`'s). One at most 1 pixel wide is drawn as Core Graphics draws it:
/// - 1 pixel wide, at its width's share of the color (a 0.72-px line is a 1-px line at 72 %),
///   so it covers what the thin line covers along its length, spread over the pixels a 1-px
///   line touches;
/// - segment by segment, each with butt caps whatever `lineCap` says and no joins, each
///   composited on its own: where segments cross or meet their color builds up (the middle of
///   a six-armed snowflake is nearly opaque; a line drawn there and back is darker).
///
/// Measured at 0.28 to 2.16 px, solid and dashed: 1.000 px is thin, 1.001 px isn't. Device
/// width is the line width times the transform's scale (√|det|).
fn outlines(path: &Path, s: &Stroke, ts: Transform) -> (Vec<Path>, f32, bool) {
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
    if device_width > 1.0 {
        let stroke = tiny_skia::Stroke {
            width: s.width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..tiny_skia::Stroke::default()
        };
        return (source.stroke(&stroke, res).into_iter().collect(), 1.0, fine);
    }
    let stroke = tiny_skia::Stroke {
        width: s.width / device_width,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Round,
        ..tiny_skia::Stroke::default()
    };
    let pieces = segments(source)
        .iter()
        .filter_map(|p| p.stroke(&stroke, res))
        .collect();
    (pieces, device_width, fine)
}

/// Subpixels per pixel side for [`fill_fine`].
const FINE: u32 = 4;

/// Fills `pieces` in `c`, each composited over the ones before, with their coverage measured on
/// a grid `FINE` times finer than the target's and averaged per pixel. tiny-skia's
/// anti-aliasing puts edges on a quarter-pixel grid (4 × 4 samples) where Core Graphics measures
/// exact areas: on a line a pixel or two wide, a quarter pixel is an eighth to a quarter of the
/// line. Here an edge lands within a sixteenth of a pixel.
fn fill_fine(target: &mut PixmapMut, pieces: &[Path], c: Color, ts: Transform) {
    let (tw, th) = (target.width() as i32, target.height() as i32);
    let region = pieces
        .iter()
        .fold(None, |b, p| Bounds::union(b, Bounds::of(p, ts)));
    let Some(region) = region.and_then(|b| b.pixels().clip(0, 0, tw, th)) else {
        return;
    };
    let (rx, ry, rw, rh) = region.xywh();
    let f = FINE as usize;
    // What each sample lets through of what is under it: where pieces overlap, each composites
    // over the others there.
    let stride = rw as usize * f;
    let mut through = vec![1.0f32; stride * rh as usize * f];
    let opacity = c.alpha();
    for piece in pieces {
        let Some(at) = Bounds::of(piece, ts)
            .and_then(|b| b.pixels().clip(rx, ry, rx + rw as i32, ry + rh as i32))
        else {
            continue;
        };
        let (px, py, pw, ph) = at.xywh();
        let Some(mut mask) = tiny_skia::Mask::new(pw * FINE, ph * FINE) else {
            continue;
        };
        let local = ts
            .post_translate(-px as f32, -py as f32)
            .post_scale(FINE as f32, FINE as f32);
        mask.fill_path(piece, FillRule::Winding, true, local);
        let (ox, oy) = ((px - rx) as usize * f, (py - ry) as usize * f);
        let width = pw as usize * f;
        for (y, row) in mask.data().chunks_exact(width).enumerate() {
            let line = &mut through[(oy + y) * stride + ox..][..width];
            for (t, &m) in line.iter_mut().zip(row) {
                if m > 0 {
                    *t *= 1.0 - opacity * (m as f32 / 255.0);
                }
            }
        }
    }
    // Each pixel: the mean of its samples.
    let samples = (FINE * FINE) as f32;
    let alpha_at = |x: usize, y: usize| {
        let mut sum = 0.0;
        for dy in 0..f {
            let row = &through[(y * f + dy) * stride + x * f..][..f];
            sum += row.iter().map(|t| 1.0 - t).sum::<f32>();
        }
        sum / samples
    };
    let Some(mut layer) = Pixmap::new(rw, rh) else {
        return;
    };
    let rgb = [c.red(), c.green(), c.blue()];
    for (i, px) in layer.data_mut().chunks_exact_mut(4).enumerate() {
        let a = alpha_at(i % rw as usize, i / rw as usize);
        if a <= 0.0 {
            continue;
        }
        let v = |x: f32| (x * a * 255.0).round() as u8;
        px.copy_from_slice(&[v(rgb[0]), v(rgb[1]), v(rgb[2]), v(1.0)]);
    }
    target.draw_pixmap(
        rx,
        ry,
        layer.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

/// `path`'s segments (lines and curves, closing lines included), each a path of its own.
fn segments(path: &Path) -> Vec<Path> {
    let mut out = vec![];
    let (mut start, mut last) = (tiny_skia::Point::zero(), tiny_skia::Point::zero());
    let piece = |from: tiny_skia::Point, f: &dyn Fn(&mut tiny_skia::PathBuilder)| {
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(from.x, from.y);
        f(&mut pb);
        pb.finish()
    };
    for seg in path.segments() {
        let made = match seg {
            tiny_skia::PathSegment::MoveTo(p) => {
                (start, last) = (p, p);
                continue;
            }
            tiny_skia::PathSegment::LineTo(p) => {
                let made = piece(last, &|pb| pb.line_to(p.x, p.y));
                last = p;
                made
            }
            tiny_skia::PathSegment::QuadTo(c, p) => {
                let made = piece(last, &|pb| pb.quad_to(c.x, c.y, p.x, p.y));
                last = p;
                made
            }
            tiny_skia::PathSegment::CubicTo(c1, c2, p) => {
                let made = piece(last, &|pb| pb.cubic_to(c1.x, c1.y, c2.x, c2.y, p.x, p.y));
                last = p;
                made
            }
            tiny_skia::PathSegment::Close => {
                let made = (last != start)
                    .then(|| piece(last, &|pb| pb.line_to(start.x, start.y)))
                    .flatten();
                last = start;
                made
            }
        };
        out.extend(made);
    }
    out
}
