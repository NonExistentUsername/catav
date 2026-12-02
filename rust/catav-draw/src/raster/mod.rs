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
//! - **Shadows and text** are drawn from Task 4; until then they are skipped.

mod cache;

pub use cache::Cache;

use crate::color::RGBA;
use crate::display_list::{DisplayList, Mask, Node, Paint, Stroke, TextRun};
use catav_core::math;
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient,
    MaskType, Path, PathStroker, Pixmap, PixmapMut, PixmapPaint, Shader, SpreadMode, StrokeDash,
    Transform,
};

/// Glyph outlines for text runs. The implementation comes in Task 4.
pub trait Fonts {
    /// The run's glyphs as filled paths, in the run's canvas coordinates.
    fn glyph_paths(&self, run: &TextRun) -> Vec<Path>;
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
        _fonts: fonts,
        width: target.width(),
        height: target.height(),
    };
    r.node(&list.root, &mut target.as_mut(), base, 1.0);
}

struct Raster<'a> {
    cache: &'a mut Cache,
    _fonts: &'a dyn Fonts,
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
                children,
                ..
            } => {
                let a = alpha * unit(*opacity);
                if a <= 0.0 {
                    return;
                }
                let ts = ts.pre_concat(*transform);
                if mask.is_some() || (*opacity < 1.0 && primitives(children) > 1) {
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
            Node::Text(_) => {}
        }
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
        if let Some(s) = stroke
            && let Some(outline) = outline(path, s, ts)
        {
            let shader = Shader::SolidColor(color(s.color, alpha));
            target.fill_path(&outline, &paint(shader), FillRule::Winding, ts, None);
        }
    }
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
                    primitives(children) + shadow.is_some() as usize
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

fn paint(shader: Shader<'static>) -> tiny_skia::Paint<'static> {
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

fn color(c: RGBA, alpha: f32) -> Color {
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

/// The stroke's outline (dashed first, if it is), with round caps and joins, except that CG
/// draws a dashed stroke at most 1 device pixel wide with butt caps (measured: 1.000 px has
/// none, 1.001 px has them). Device width is the line width times the transform's scale
/// (√|det|).
fn outline(path: &Path, s: &Stroke, ts: Transform) -> Option<Path> {
    if s.width.is_nan() || s.width <= 0.0 {
        return None;
    }
    let res = PathStroker::compute_resolution_scale(&ts);
    let dashed = s.dash.as_ref().and_then(|d| {
        // CG repeats an odd-length pattern to make it even.
        let mut d = d.clone();
        if d.len() % 2 == 1 {
            d.extend_from_within(..);
        }
        StrokeDash::new(d, 0.0).and_then(|dash| path.dash(&dash, res))
    });
    let device_width = s.width * (ts.sx * ts.sy - ts.kx * ts.ky).abs().sqrt();
    let line_cap = if dashed.is_some() && device_width <= 1.0 {
        LineCap::Butt
    } else {
        LineCap::Round
    };
    let stroke = tiny_skia::Stroke {
        width: s.width,
        line_cap,
        line_join: LineJoin::Round,
        ..tiny_skia::Stroke::default()
    };
    dashed.as_ref().unwrap_or(path).stroke(&stroke, res)
}
