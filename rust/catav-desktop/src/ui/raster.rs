//! egui's triangles painted on the CPU (spike §1 (c) and §8), as `egui_glow`'s shader and blend
//! paint them: no GL, no driver, no threads. GL and this raster's pixels differ by at most 1/255
//! a channel (spike §1).
//!
//! - **Fill:** every mesh triangle inside its clip rectangle (in pixels, rounded, as GL's
//!   scissor), pixel centres sampled, with a top-left fill rule so shared edges are drawn once.
//! - **Colour:** the vertex colour times the texel, both premultiplied in gamma space, then
//!   `src + dst·(1 − src.a)` (GL's `ONE, ONE_MINUS_SRC_ALPHA`), rounded into the 8-bit frame as a
//!   GL framebuffer stores it.
//! - **Textures** ([`Textures`]) are kept from egui's deltas as 8-bit texels and sampled as the
//!   texture's options say (linear or nearest; clamped, repeated or mirrored).
//! - **The frame** ([`Frame`]) is premultiplied RGBA8 (spike §8: a quarter of the f32 frame's
//!   memory traffic). A cat pane's pixels go straight into it ([`blit`]), not through a texture.
//!
//! Deterministic, with no OS in it: the golden tests (`tests/ui_raster.rs`) run everywhere.

use catav_draw::raster::PixelRect;
use egui::epaint::{ImageData, ImageDelta, Primitive, Vertex};
use egui::{
    ClippedPrimitive, Color32, TextureFilter, TextureId, TextureOptions, TextureWrapMode,
    TexturesDelta,
};
use std::collections::HashMap;
use tiny_skia::Pixmap;

/// A window's pixels: premultiplied RGBA8, `width` pixels a row, the top row first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Frame {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Frame {
    /// A transparent frame of `width` × `height` pixels.
    pub fn new(width: u32, height: u32) -> Frame {
        Frame {
            width,
            height,
            data: vec![0; width as usize * height as usize * 4],
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, RGBA a pixel, premultiplied.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// The frame at `size` (its pixels then undefined until painted).
    fn resize(&mut self, size: [u32; 2]) {
        if [self.width, self.height] != size {
            self.width = size[0];
            self.height = size[1];
            self.data.resize(size[0] as usize * size[1] as usize * 4, 0);
        }
    }
}

/// egui's textures (the font atlas, images), as its deltas left them.
#[derive(Default)]
pub struct Textures {
    textures: HashMap<TextureId, Texture>,
}

/// A texture's texels (premultiplied RGBA8) and how it is sampled.
struct Texture {
    width: usize,
    height: usize,
    texels: Vec<[u8; 4]>,
    options: TextureOptions,
}

impl Textures {
    pub fn new() -> Textures {
        Textures::default()
    }

    /// The delta's new and changed textures: before painting the frame it came with.
    pub fn set(&mut self, delta: &TexturesDelta) {
        for (id, image) in &delta.set {
            self.set_one(*id, image);
        }
    }

    /// The delta's freed textures: after painting the frame it came with.
    pub fn free(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    fn set_one(&mut self, id: TextureId, delta: &ImageDelta) {
        let ImageData::Color(image) = &delta.image;
        let [width, height] = image.size;
        let texels = image.pixels.iter().map(|c| c.to_array());
        match delta.pos {
            None => {
                self.textures.insert(
                    id,
                    Texture {
                        width,
                        height,
                        texels: texels.collect(),
                        options: delta.options,
                    },
                );
            }
            Some([x, y]) => {
                let Some(t) = self.textures.get_mut(&id) else {
                    return;
                };
                t.options = delta.options;
                for (i, texel) in texels.enumerate() {
                    let (tx, ty) = (x + i % width.max(1), y + i / width.max(1));
                    if tx < t.width && ty < t.height {
                        t.texels[ty * t.width + tx] = texel;
                    }
                }
            }
        }
    }
}

/// Paints `prims` (egui's tessellated shapes, in points) into `frame` at `size` pixels and
/// `ppp` pixels a point, over `clear`, with `textures` (set from the frame's delta first).
pub fn paint(
    frame: &mut Frame,
    size: [u32; 2],
    ppp: f32,
    prims: &[ClippedPrimitive],
    textures: &Textures,
    clear: Color32,
) {
    frame.resize(size);
    let clear = clear.to_array();
    for pixel in frame.data.chunks_exact_mut(4) {
        pixel.copy_from_slice(&clear);
    }
    let (w, h) = (size[0] as usize, size[1] as usize);
    for prim in prims {
        // Paint callbacks are GL's; none of the app's views uses one.
        let Primitive::Mesh(mesh) = &prim.primitive else {
            continue;
        };
        let Some(texture) = textures.textures.get(&mesh.texture_id) else {
            continue;
        };
        // As egui_glow's scissor: the clip rect in pixels, rounded, within the frame.
        let c = prim.clip_rect;
        let px = |v: f32, end: usize| min(max((v * ppp).round(), 0.0), end as f32) as usize;
        let clip = [
            px(c.min.x, w),
            px(c.min.y, h),
            px(c.max.x, w),
            px(c.max.y, h),
        ];
        if clip[0] >= clip[2] || clip[1] >= clip[3] {
            continue;
        }
        for tri in mesh.indices.chunks_exact(3) {
            let vertex = |i: u32| mesh.vertices.get(i as usize);
            if let (Some(a), Some(b), Some(c)) = (vertex(tri[0]), vertex(tri[1]), vertex(tri[2])) {
                fill(&mut frame.data, w, clip, ppp, [a, b, c], texture);
            }
        }
    }
}

/// Copies `pixels` (a cat pane's, premultiplied RGBA8) into `frame` with its top-left corner at
/// `origin`, only within `within` (the pane's damage, the part of it a scroll area shows) and the
/// frame: they replace the frame's, so the pane is drawn over its own background.
pub fn blit(frame: &mut Frame, origin: (i32, i32), pixels: &Pixmap, within: PixelRect) {
    let (fw, fh) = (frame.width as i32, frame.height as i32);
    let (ox, oy) = origin;
    let Some(r) = within
        .clip(
            ox,
            oy,
            ox + pixels.width() as i32,
            oy + pixels.height() as i32,
        )
        .and_then(|r| r.clip(0, 0, fw, fh))
    else {
        return;
    };
    let row = (r.x1 - r.x0) as usize * 4;
    let src = pixels.data();
    for y in r.y0..r.y1 {
        let s = ((y - oy) as usize * pixels.width() as usize + (r.x0 - ox) as usize) * 4;
        let d = (y as usize * frame.width as usize + r.x0 as usize) * 4;
        frame.data[d..d + row].copy_from_slice(&src[s..s + row]);
    }
}

/// The smaller of `x` and `y` (Swift's `min`, as the workspace's `math::min`, in f32).
fn min(x: f32, y: f32) -> f32 {
    if y < x { y } else { x }
}

/// The larger of `x` and `y` (Swift's `max`).
fn max(x: f32, y: f32) -> f32 {
    if y >= x { y } else { x }
}

/// An 8-bit channel as 0…1.
fn unit(v: u8) -> f32 {
    f32::from(v) * (1.0 / 255.0)
}

/// 0…1 as an 8-bit channel, rounded to nearest (as a GL framebuffer stores it); clamped.
fn byte(v: f32) -> u8 {
    // `as` saturates (and takes NaN to 0).
    (v * 255.0 + 0.5) as u8
}

/// One triangle into `frame` (`width` pixels a row), inside `clip` (x0, y0, x1, y1 in pixels).
fn fill(
    frame: &mut [u8],
    width: usize,
    clip: [usize; 4],
    ppp: f32,
    v: [&Vertex; 3],
    texture: &Texture,
) {
    let p = v.map(|v| (v.pos.x * ppp, v.pos.y * ppp));
    let mut area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
    if area == 0.0 || !area.is_finite() {
        return;
    }
    // Clockwise on screen (y down) from here: inside is where every edge function is ≥ 0.
    let (a, mut b, mut c) = (0, 1, 2);
    if area < 0.0 {
        std::mem::swap(&mut b, &mut c);
        area = -area;
    }
    let (pa, pb, pc) = (p[a], p[b], p[c]);
    // `as` saturates: the bounds are within the clip, which is within the frame.
    let bx0 = max(min(min(pa.0, pb.0), pc.0).floor(), clip[0] as f32) as usize;
    let by0 = max(min(min(pa.1, pb.1), pc.1).floor(), clip[1] as f32) as usize;
    let bx1 = (max(max(pa.0, pb.0), pc.0).ceil() as usize).min(clip[2]);
    let by1 = (max(max(pa.1, pb.1), pc.1).ceil() as usize).min(clip[3]);
    if bx0 >= bx1 || by0 >= by1 {
        return;
    }
    // Edge q0 → q1: e(p) = (q1 − q0) × (p − q0). A pixel centre on a top or left edge is inside
    // (e ≥ 0), on any other edge outside (e must be > 0).
    let edge = |q0: (f32, f32), q1: (f32, f32)| {
        let (dx, dy) = (q1.0 - q0.0, q1.1 - q0.1);
        let top_left = (dy == 0.0 && dx > 0.0) || dy < 0.0;
        (q0, dx, dy, if top_left { 0.0 } else { f32::MIN_POSITIVE })
    };
    // Their values weigh c (edge a→b), a (edge b→c) and b (edge c→a).
    let edges = [edge(pa, pb), edge(pb, pc), edge(pc, pa)];
    let colour = |i: usize| v[i].color.to_array().map(unit);
    let (ca, cb, cc) = (colour(a), colour(b), colour(c));
    let (ua, ub, uc) = (v[a].uv, v[b].uv, v[c].uv);
    let flat_colour = ca == cb && cb == cc;
    let flat_uv = ua == ub && ub == uc;
    let filter = texture.filter(area, [ua, ub, uc]);
    // A flat triangle (the panels' and the widgets' fills): one colour for every pixel.
    let flat = (flat_colour && flat_uv).then(|| mul(ca, texture.sample(ua.x, ua.y, filter)));
    let opaque = flat.filter(|s| s[3] >= 1.0).map(|s| s.map(byte));
    let inv = 1.0 / area;
    for y in by0..by1 {
        let py = y as f32 + 0.5;
        let row = &mut frame[y * width * 4..(y + 1) * width * 4];
        for x in bx0..bx1 {
            let px = x as f32 + 0.5;
            let mut w = [0.0f32; 3];
            let mut inside = true;
            for (i, (q0, dx, dy, bias)) in edges.iter().enumerate() {
                let e = dx * (py - q0.1) - dy * (px - q0.0);
                if e < *bias {
                    inside = false;
                    break;
                }
                w[i] = e;
            }
            if !inside {
                continue;
            }
            let d = &mut row[x * 4..x * 4 + 4];
            if let Some(o) = opaque {
                d.copy_from_slice(&o);
                continue;
            }
            let src = match flat {
                Some(s) => s,
                None => {
                    let (wa, wb, wc) = (w[1] * inv, w[2] * inv, w[0] * inv);
                    let colour = if flat_colour {
                        ca
                    } else {
                        std::array::from_fn(|k| ca[k] * wa + cb[k] * wb + cc[k] * wc)
                    };
                    let texel = if flat_uv {
                        texture.sample(ua.x, ua.y, filter)
                    } else {
                        texture.sample(
                            ua.x * wa + ub.x * wb + uc.x * wc,
                            ua.y * wa + ub.y * wb + uc.y * wc,
                            filter,
                        )
                    };
                    mul(colour, texel)
                }
            };
            let k = 1.0 - src[3];
            for i in 0..4 {
                d[i] = byte(src[i] + unit(d[i]) * k);
            }
        }
    }
}

fn mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|i| a[i] * b[i])
}

impl Texture {
    /// The filter for a triangle of `area` pixels with texture coordinates `uv`: magnifying
    /// when a texel covers more than a pixel.
    fn filter(&self, area: f32, uv: [egui::Pos2; 3]) -> TextureFilter {
        let o = self.options;
        if o.magnification == o.minification {
            return o.magnification;
        }
        let [a, b, c] = uv;
        let texels = ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs()
            * (self.width * self.height) as f32;
        if texels <= area {
            o.magnification
        } else {
            o.minification
        }
    }

    /// The texel at texture coordinates (`u`, `v`), 0…1 premultiplied.
    fn sample(&self, u: f32, v: f32, filter: TextureFilter) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [0.0; 4];
        }
        let mode = self.options.wrap_mode;
        let at = |x: i64, y: i64| {
            let (x, y) = (wrap(x, self.width, mode), wrap(y, self.height, mode));
            self.texels[y * self.width + x].map(unit)
        };
        let (x, y) = (u * self.width as f32, v * self.height as f32);
        match filter {
            TextureFilter::Nearest => at(x.floor() as i64, y.floor() as i64),
            TextureFilter::Linear => {
                // Bilinear between the four texels around the point, as GL samples.
                let (x, y) = (x - 0.5, y - 0.5);
                let (x0, y0) = (x.floor(), y.floor());
                let (fx, fy) = (x - x0, y - y0);
                let (x0, y0) = (x0 as i64, y0 as i64);
                let (t00, t10) = (at(x0, y0), at(x0 + 1, y0));
                let (t01, t11) = (at(x0, y0 + 1), at(x0 + 1, y0 + 1));
                std::array::from_fn(|i| {
                    let top = t00[i] + (t10[i] - t00[i]) * fx;
                    let bottom = t01[i] + (t11[i] - t01[i]) * fx;
                    top + (bottom - top) * fy
                })
            }
        }
    }
}

/// Texel index `i` of a texture `size` texels across, per its wrap mode.
fn wrap(i: i64, size: usize, mode: TextureWrapMode) -> usize {
    let n = size as i64;
    let i = match mode {
        TextureWrapMode::ClampToEdge => i.clamp(0, n - 1),
        TextureWrapMode::Repeat => i.rem_euclid(n),
        TextureWrapMode::MirroredRepeat => {
            let m = i.rem_euclid(2 * n);
            if m < n { m } else { 2 * n - 1 - m }
        }
    };
    i as usize
}
