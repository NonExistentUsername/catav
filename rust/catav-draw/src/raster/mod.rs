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
//!   width's share of the color, butt caps, segment by segment, curves in two halves that
//!   overlap at the split, coverage building up where a segment ends on another), and one at
//!   most 2 px wide has its coverage measured on a 16 × 16 grid instead of tiny-skia's 4 × 4
//!   (`outlines`, `fill_fine`).
//! - **Shadows** (see [`blur`]): a shadowed group's content is drawn offscreen; its shadow is the
//!   content's alpha (or the shadow's `path`, filled, when it has one), blurred, tinted and
//!   offset. The shadow is composited first, then the content, **each** at the group's opacity:
//!   `render(in:)` lets the shadow show through a half-transparent layer. An ancestor's opacity
//!   composites both first, like any subtree. A mask on the shadowed group clips both.
//! - **Text:** the [`Fonts`] lay a run out and outline its glyphs ([`text`]); the glyphs are
//!   filled in the run's color.

pub mod blur;
mod cache;
mod composite;
pub mod text;

pub use cache::Cache;

use crate::color::RGBA;
use crate::display_list::{DisplayList, Mask, Node, Paint, Shadow, Stroke, TextRun};
use catav_core::math;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, MaskType, Path, PathStroker,
    Pixmap, PixmapMut, PixmapPaint, Shader, SpreadMode, StrokeDash, Transform,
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
        clip: None,
    };
    r.node(&list.root, &mut target.as_mut(), base, 1.0);
}

struct Raster<'a> {
    cache: &'a mut Cache,
    fonts: &'a dyn Fonts,
    width: u32,
    height: u32,
    /// The pixels of the layer being drawn that will ever be read (an offscreen's region), or
    /// `None` for all of them. What is drawn outside never shows.
    clip: Option<PixelRect>,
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
                    self.offscreen(target, a, mask.as_ref(), ts, children, |r, layer| {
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
                    let content = std::slice::from_ref(node);
                    self.offscreen(target, alpha, None, ts, content, |r, layer| {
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
            let mut put = |p: &Pixmap, at: (i32, i32)| {
                let (w, h) = (p.width() as i32, p.height() as i32);
                let all = PixelRect::new(at.0, at.1, at.0 + w, at.1 + h);
                composite::composite(into, p.as_ref(), at, all, alpha, None);
            };
            if let Some(c) = &cast {
                put(&c.pixmap, (x + c.x, y + c.y));
            }
            put(&content, (x, y));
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

    /// Runs `f` with the layers it takes (offscreens, masks) `width` × `height`, all of whose
    /// pixels are read.
    fn sized<R>(&mut self, width: u32, height: u32, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = (self.width, self.height, self.clip.take());
        (self.width, self.height) = (width, height);
        let out = f(self);
        (self.width, self.height, self.clip) = saved;
        out
    }

    /// The part of `px` in the layer being drawn that will be read.
    fn visible(&self, px: PixelRect) -> Option<PixelRect> {
        let r = px.clip(0, 0, self.width as i32, self.height as i32)?;
        match self.clip {
            Some(c) => r.clip(c.x0, c.y0, c.x1, c.y1),
            None => Some(r),
        }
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

    /// Draws `content` (`draw` draws it) into a layer, masks it, and composites it at `alpha`.
    ///
    /// Only the region where something can show is worked on: what `content` draws, within the
    /// mask's reach and what is read of the target. The layer keeps the target's size and
    /// origin, so everything is drawn into it exactly as into a whole cleared layer (the same
    /// transforms, the same clipping); the region alone is cleared beforehand and read after,
    /// masked and composited with tiny-skia's arithmetic ([`composite`]). Whatever lands
    /// outside it would have been masked away or was never drawn.
    fn offscreen(
        &mut self,
        target: &mut PixmapMut,
        alpha: f32,
        mask: Option<&Mask>,
        ts: Transform,
        content: &[Node],
        draw: impl FnOnce(&mut Self, &mut PixmapMut),
    ) {
        let mut drawn = self.bounds(content, ts);
        if let Some(Mask::Shapes(nodes)) = mask {
            drawn = Bounds::intersect(drawn, self.bounds(nodes, ts));
        }
        let Some(region) = drawn.and_then(|b| self.visible(b.pixels())) else {
            return;
        };
        let Some(mut layer) = self.cache.take_dirty(self.width, self.height) else {
            return;
        };
        clear(&mut layer, region);
        let outer = self.clip.replace(region);
        draw(self, &mut layer.as_mut());
        let alpha_of = mask.and_then(|Mask::Shapes(nodes)| {
            let mut m = self.cache.take_dirty(self.width, self.height)?;
            clear(&mut m, region);
            for n in nodes {
                self.node(n, &mut m.as_mut(), ts, 1.0);
            }
            Some(m)
        });
        self.clip = outer;
        composite::composite(
            target,
            layer.as_ref(),
            (0, 0),
            region,
            alpha,
            alpha_of.as_ref().map(Pixmap::as_ref),
        );
        self.cache.give(layer);
        if let Some(m) = alpha_of {
            self.cache.give(m);
        }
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
            let mut paint = paint(shader);
            match self.clip.and_then(|clip| clipped_rect(path, ts, clip)) {
                // A rectangle reaching past what is read (a canvas-sized gradient under a mask):
                // just the part that is read, in device space, as `fill_path` would transform it.
                Some(rect) => {
                    if let Some(rect) = rect {
                        paint.shader.transform(ts);
                        target.fill_path(
                            &rect,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );
                    }
                }
                None => target.fill_path(path, &paint, FillRule::Winding, ts, None),
            }
        }
        if let Some(s) = stroke {
            let (pieces, share, fine) = outlines(path, s, ts);
            if fine {
                fill_fine(target, &pieces, share, color(s.color, alpha), ts);
            } else {
                let shader = Shader::SolidColor(color(s.color, alpha * share));
                for piece in &pieces {
                    target.fill_path(
                        &piece.outline,
                        &paint(shader.clone()),
                        FillRule::Winding,
                        ts,
                        None,
                    );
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

    /// Where both are; `None` if either is or they don't meet.
    fn intersect(a: Option<Bounds>, b: Option<Bounds>) -> Option<Bounds> {
        let (a, b) = (a?, b?);
        let r = Bounds {
            x0: if b.x0 > a.x0 { b.x0 } else { a.x0 },
            y0: if b.y0 > a.y0 { b.y0 } else { a.y0 },
            x1: if b.x1 < a.x1 { b.x1 } else { a.x1 },
            y1: if b.y1 < a.y1 { b.y1 } else { a.y1 },
        };
        (r.x0 <= r.x1 && r.y0 <= r.y1).then_some(r)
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

/// Clears `region` of `layer` (in its pixels).
fn clear(layer: &mut Pixmap, region: PixelRect) {
    let w = layer.width() as i32;
    let Some(r) = region.clip(0, 0, w, layer.height() as i32) else {
        return;
    };
    let data = layer.data_mut();
    for y in r.y0..r.y1 {
        data[((y * w + r.x0) * 4) as usize..((y * w + r.x1) * 4) as usize].fill(0);
    }
}

/// For an axis-aligned rectangle under a transform that keeps it so: the part of it within
/// `clip`, in device space (`Some(None)` when none is), or `None` when it is something else or
/// lies within `clip` already. Its edges inside `clip` are the device rectangle's own, so every
/// pixel in `clip` is covered exactly as by the whole rectangle (pixels it fully covers stay
/// fully covered, and its partly covering edges are the same lines).
fn clipped_rect(path: &Path, ts: Transform, clip: PixelRect) -> Option<Option<Path>> {
    use tiny_skia::PathSegment::{Close, LineTo, MoveTo};
    if ts.kx != 0.0 || ts.ky != 0.0 || path.len() != 5 {
        return None;
    }
    let mut segments = path.segments();
    let shape = [(); 5].map(|_| segments.next());
    if segments.next().is_some()
        || !matches!(
            shape,
            [
                Some(MoveTo(_)),
                Some(LineTo(_)),
                Some(LineTo(_)),
                Some(LineTo(_)),
                Some(Close)
            ]
        )
    {
        return None;
    }
    // As `fill_path` maps it.
    let device = path.clone().transform(ts)?;
    let p = device.points();
    let along = |a: tiny_skia::Point, b: tiny_skia::Point| a.x == b.x || a.y == b.y;
    let alternating =
        (p[0].y == p[1].y && p[1].x == p[2].x && p[2].y == p[3].y && p[3].x == p[0].x)
            || (p[0].x == p[1].x && p[1].y == p[2].y && p[2].x == p[3].x && p[3].y == p[0].y);
    if !alternating || !along(p[3], p[0]) {
        return None;
    }
    let b = device.bounds();
    let (cx0, cy0, cx1, cy1) = (
        clip.x0 as f32,
        clip.y0 as f32,
        clip.x1 as f32,
        clip.y1 as f32,
    );
    if b.left() >= cx0 && b.top() >= cy0 && b.right() <= cx1 && b.bottom() <= cy1 {
        return None;
    }
    let x0 = if b.left() < cx0 { cx0 } else { b.left() };
    let y0 = if b.top() < cy0 { cy0 } else { b.top() };
    let x1 = if b.right() > cx1 { cx1 } else { b.right() };
    let y1 = if b.bottom() > cy1 { cy1 } else { b.bottom() };
    Some(tiny_skia::Rect::from_ltrb(x0, y0, x1, y1).map(tiny_skia::PathBuilder::from_rect))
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

/// One outline of a stroke, filled on its own, and where it ends: for a stroke at most 1 device
/// pixel wide, the butt edges at both ends of its segment (each a pair of points across the
/// line, in the path's coordinates); none for a wider stroke's single outline.
struct Piece {
    outline: Path,
    ends: Vec<[tiny_skia::Point; 2]>,
}

/// The stroke's pieces (dashed first, if it is), the share of its color they are filled with,
/// and whether they need fine coverage ([`fill_fine`]).
///
/// A stroke wider than 1 device pixel is one outline at its width, with round caps and joins
/// (`LayerKit`'s). One at most 1 pixel wide is drawn as Core Graphics draws it (oracle cases
/// `stroke_hairline_*` and `stroke_thin_props`):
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
fn outlines(path: &Path, s: &Stroke, ts: Transform) -> (Vec<Piece>, f32, bool) {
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
    if device_width > 1.0 {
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
fn fill_fine(target: &mut PixmapMut, pieces: &[Piece], share: f32, c: Color, ts: Transform) {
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
    // Coverage per pixel of the region, built up piece by piece.
    let mut covered = vec![0.0f32; rw as usize * rh as usize];
    let mut ends: Vec<(i32, i32)> = vec![];
    for piece in pieces {
        let Some(at) = Bounds::of(&piece.outline, ts)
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
        mask.fill_path(&piece.outline, FillRule::Winding, true, local);
        // The pixels its end edges cross.
        ends.clear();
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
                    ends.push((x.floor() as i32, y.floor() as i32));
                }
            }
        }
        let width = pw as usize * f;
        for y in 0..ph as usize {
            for x in 0..pw as usize {
                let mut sum = 0u32;
                for row in mask.data()[y * f * width..].chunks_exact(width).take(f) {
                    sum += row[x * f..x * f + f].iter().map(|&m| m as u32).sum::<u32>();
                }
                if sum == 0 {
                    continue;
                }
                let new = sum as f32 / (255.0 * samples) * share;
                let (gx, gy) = (px + x as i32, py + y as i32);
                let v = &mut covered[(gy - ry) as usize * rw as usize + (gx - rx) as usize];
                *v = if ends.contains(&(gx, gy)) {
                    *v + new
                } else if new > *v {
                    new + *v / 4.0
                } else {
                    *v + new / 4.0
                };
                *v = math::min(*v as f64, 1.0) as f32;
            }
        }
    }
    let Some(mut layer) = Pixmap::new(rw, rh) else {
        return;
    };
    let rgb = [c.red(), c.green(), c.blue()];
    let alpha = c.alpha();
    for (px, &a) in layer.data_mut().chunks_exact_mut(4).zip(&covered) {
        let a = a * alpha;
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
