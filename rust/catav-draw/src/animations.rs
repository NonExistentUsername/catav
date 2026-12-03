//! Core Animation's explicit animations as frame state: the key pop-ups, the sleepy Zzz and the
//! release fade of a key (`CatRenderer.pop`, `spawnZ`, `KeyboardLayers.setDown`).
//!
//! Core Animation runs these off the layer tree. `render(in:)` never shows them (the model value
//! of a bubble's or a Z's opacity is 0, and a released key already has its final color), so the
//! parity renderer leaves them out; on screen each is a track here, advanced to the clock of the
//! frame being drawn (the same drawing-state rule as the props': only when a frame is drawn) and
//! read back as display-list nodes.
//!
//! Time. A track that meets a clock it can't use (before an animation's start, for a clock that
//! went backwards) drops the animation: nothing lives past its duration or waits for a clock to
//! come back, so the tracks stay small whatever the clock does.
//!
//! Privacy. A pop-up holds typed text: a [`PopupTrack`] drops a bubble's text the moment the
//! bubble ends, and nothing here prints it (`Debug` shows `<redacted>`).

use crate::color::RGBA;
use crate::display_list::{
    Align, Animation, FontKind, Node, NodeId, Nodes, Paint, Shadow, Shared, TextRun, concat,
    make_scale, make_translation,
};
use crate::path::MutablePath;
use crate::raster::Fonts;
use crate::render::memo::Memo;
use catav_core::geom::{Point, Rect, Vector, lerp};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::math::{max, min};
use catav_core::session::{CatSession, Popup};
use std::collections::BTreeMap;
use std::fmt;
use tiny_skia::Transform;

// MARK: - Timing

/// `CAMediaTimingFunction(name: .easeOut)`: the cubic Bézier through (0, 0), (0, 0), (0.58, 1),
/// (1, 1). `x` is the fraction of the duration (held to 0 … 1); the result is the progress.
pub fn ease_out(x: f64) -> f64 {
    const X2: f64 = 0.58;
    const Y2: f64 = 1.0;
    if x.is_nan() {
        return 0.0;
    }
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    // x(s) = 3(1 - s)s²·X2 + s³ rises with s on 0 … 1: bisect for s, then read y(s).
    let at = |s: f64| 3.0 * (1.0 - s) * s * s * X2 + s * s * s;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if at(mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let s = (lo + hi) / 2.0;
    3.0 * (1.0 - s) * s * s * Y2 + s * s * s
}

/// A `CAKeyframeAnimation`'s value at `t` (0 … 1): linear between its keys (no timing functions
/// are set), held at the ends.
fn keyframes(values: &[f64], times: &[f64], t: f64) -> f64 {
    let t = if t.is_nan() { 0.0 } else { t };
    if t <= times[0] {
        return values[0];
    }
    for i in 1..times.len() {
        if t <= times[i] {
            let f = (t - times[i - 1]) / (times[i] - times[i - 1]);
            return lerp(values[i - 1], values[i], f);
        }
    }
    values[values.len() - 1]
}

// MARK: - Pop-ups

/// A pop-up's `CAAnimationGroup`: how long it runs, which is how long the session keeps it.
pub const POPUP_DURATION: f64 = CatSession::POPUP_LIFETIME;
/// The fade of the bubble a newer one replaces, and when it is removed.
pub const YIELD_FADE: f64 = 0.12;
pub const YIELD_REMOVED: f64 = 0.13;

const POP_TIMES: [f64; 5] = [0.0, 0.2, 0.32, 0.74, 1.0];
const POP_SCALE: [f64; 5] = [0.6, 1.07, 1.0, 1.0, 0.98];
const POP_DY: [f64; 5] = [6.0, -0.5, 0.0, 0.0, -2.0];
const POP_OPACITY_TIMES: [f64; 5] = [0.0, 0.12, 0.32, 0.74, 1.0];
const POP_OPACITY: [f64; 5] = [0.0, 1.0, 1.0, 1.0, 0.0];

/// What a bubble's animation gives at an age: `CATransform3DConcat(scale(s), translation(0, dy))`
/// about the bubble's anchor, and its opacity.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PopupPose {
    pub scale: f64,
    pub dy: f64,
    pub opacity: f64,
}

/// The pop-up animation `age` seconds in (0 … `POPUP_DURATION`; held at the ends).
pub fn popup_pose(age: f64) -> PopupPose {
    let f = age / POPUP_DURATION;
    PopupPose {
        scale: keyframes(&POP_SCALE, &POP_TIMES, f),
        dy: keyframes(&POP_DY, &POP_TIMES, f),
        opacity: keyframes(&POP_OPACITY, &POP_OPACITY_TIMES, f),
    }
}

/// How a bubble looks, worked out when it pops (`CatRenderer.pop`).
#[derive(Clone)]
pub struct BubbleSpec {
    pub text: String,
    /// Where the tail's tip is: the anchor (0.5, 1) of the bubble's layer.
    pub tip: Point,
    /// The body's width and height; the tail adds [`BubbleSpec::TAIL`] below.
    pub width: f64,
    pub height: f64,
    pub font_size: f64,
    pub fill: RGBA,
    pub text_color: RGBA,
}

impl BubbleSpec {
    pub const TAIL: f64 = 2.4;
    /// `NSFont.Weight.bold`.
    pub const WEIGHT: f32 = 0.4;

    /// The bubble for `text` over the key at `key`: its font (at least 9 pt on screen), the body's
    /// width from the text as `fonts` measures it, the tail's tip 4 units above the key.
    pub fn new(
        text: String,
        key: Rect,
        display_scale: f64,
        fonts: &dyn Fonts,
        fill: RGBA,
        text_color: RGBA,
    ) -> BubbleSpec {
        let font_size = max(9.5, 9.0 / max(display_scale, 0.1));
        let height = font_size * 1.45;
        let id = NodeId::new("popText");
        let mut run = Self::run(id, text, font_size, text_color, Rect::ZERO);
        let text_width = fonts.line_width(&run) as f64;
        BubbleSpec {
            text: std::mem::take(&mut run.text),
            tip: Point::new(key.mid_x(), key.min_y() - 4.0),
            width: max(height, text_width + 10.0),
            height,
            font_size,
            fill,
            text_color,
        }
    }

    /// The text as a run, for measuring (`NSString.size(withAttributes:)`) and drawing.
    fn run(id: NodeId, text: String, font_size: f64, color: RGBA, frame: Rect) -> TextRun {
        TextRun {
            id,
            text,
            font: FontKind::Rounded,
            size: font_size as f32,
            weight: Self::WEIGHT,
            color,
            frame,
            align: Align::Center,
            upright: true,
        }
    }

    /// The text's frame in the bubble's own coordinates (`LayerKit.upright(label, frame:)`).
    fn text_frame(font_size: f64, width: f64, height: f64) -> Rect {
        Rect::new(
            0.0,
            (height - font_size * 1.22) / 2.0 + 0.2,
            width,
            font_size * 1.25,
        )
    }

    /// The body: a pill with a tail pointing down at the key.
    fn path(&self) -> Option<tiny_skia::Path> {
        let (w, h) = (self.width, self.height);
        let mut p = MutablePath::new();
        p.add_rounded_rect(Rect::new(0.0, 0.0, w, h), h / 2.0, h / 2.0);
        p.move_to(Point::new(w / 2.0 - 2.6, h - 0.5));
        p.add_line(Point::new(w / 2.0, h + Self::TAIL));
        p.add_line(Point::new(w / 2.0 + 2.6, h - 0.5));
        p.close_subpath();
        p.path()
    }
}

impl fmt::Debug for BubbleSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BubbleSpec")
            .field("text", &format_args!("<redacted>"))
            .field("tip", &self.tip)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

/// The bubble's fade when a newer one replaces it: from the opacity it had, to 0, linearly.
#[derive(Clone, Copy, Debug)]
struct Yield {
    at: f64,
    from: f64,
}

#[derive(Clone, Debug)]
struct Bubble {
    id: u32,
    code: KeyCode,
    /// When it popped (the session's `Popup::at`).
    at: f64,
    spec: BubbleSpec,
    /// The pop animation is replaced by this when a newer bubble comes; the bubble then rests at
    /// its model values (full size, in place).
    yielded: Option<Yield>,
    /// Its body and text, and its shadow's path, as first drawn (with or without the text):
    /// only the bubble's transform and opacity change while it shows.
    parts: Memo<bool, (Nodes, Option<Shared<tiny_skia::Path>>)>,
}

/// The pop-ups on show. Follows `CatSession::popups()`: a pop-up the track hasn't met pops a
/// bubble; the bubble before it yields.
#[derive(Clone, Default, Debug)]
pub struct PopupTrack {
    bubbles: Vec<Bubble>,
    /// The session's pop-ups already met (code, `at`'s bits), so each pops once.
    seen: Vec<(KeyCode, u64)>,
    /// `lastBubble`: the newest bubble, which the next one makes yield.
    last: Option<u32>,
    next_id: u32,
    now: f64,
}

impl PopupTrack {
    pub fn new() -> PopupTrack {
        PopupTrack::default()
    }

    /// Draws up to `now`: pops a bubble for each of `popups` not met before (`spec` makes it, or
    /// says there is no key to pop over), yields the bubble before it, and ends what is over.
    ///
    /// The session keeps a bubble in `popups()` after a newer one replaced it. The track doesn't
    /// need that: it yields the previous bubble at the newer pop-up's `at`, from the opacity it
    /// had then, or from 1 when both popped in the same step (Swift has no presentation layer for
    /// a layer added in the same transaction).
    pub fn advance(
        &mut self,
        now: f64,
        popups: &[Popup],
        mut spec: impl FnMut(&Popup) -> Option<BubbleSpec>,
    ) {
        self.now = now;
        let key = |p: &Popup| (p.code, p.at.to_bits());
        self.seen.retain(|s| popups.iter().any(|p| key(p) == *s));
        // The session lists a pop-up for its whole life, so one it no longer lists was cleared
        // (paused): its text goes now, not when its animation would have ended.
        self.bubbles.retain(|b| {
            b.yielded.is_some() || popups.iter().any(|p| key(p) == (b.code, b.at.to_bits()))
        });
        for p in popups {
            if self.seen.contains(&key(p)) {
                continue;
            }
            self.seen.push(key(p));
            let age = now - p.at;
            // Over before the track saw it (or from a clock yet to come): never shown.
            if !(0.0..POPUP_DURATION).contains(&age) || p.text.is_empty() {
                continue;
            }
            let Some(spec) = spec(p) else {
                continue;
            };
            self.yield_last(p.at);
            let id = self.next_id;
            self.next_id = self.next_id.wrapping_add(1);
            self.last = Some(id);
            self.bubbles.push(Bubble {
                id,
                code: p.code,
                at: p.at,
                spec,
                yielded: None,
                parts: Memo::new(),
            });
        }
        // What is over is dropped, and its text with it.
        self.bubbles.retain(|b| match b.yielded {
            Some(y) => (0.0..YIELD_REMOVED).contains(&(now - y.at)),
            None => (0.0..POPUP_DURATION).contains(&(now - b.at)),
        });
    }

    /// Forgets every bubble and its text (the session was paused: no frame comes to end them).
    pub fn clear(&mut self) {
        self.bubbles.clear();
        self.seen.clear();
        self.last = None;
    }

    /// `pop`'s first step: the last bubble fades out over [`YIELD_FADE`] from where it is.
    fn yield_last(&mut self, at: f64) {
        let Some(id) = self.last else {
            return;
        };
        let Some(old) = self.bubbles.iter_mut().find(|b| b.id == id) else {
            return;
        };
        if old.yielded.is_some() {
            return;
        }
        let age = at - old.at;
        // Over already: its layer is gone, nothing to fade.
        if age >= POPUP_DURATION {
            return;
        }
        let from = if age > 0.0 {
            popup_pose(age).opacity
        } else {
            1.0
        };
        old.yielded = Some(Yield { at, from });
    }

    /// How many bubbles are on show, yielding ones included (`activePopupCount`).
    pub fn count(&self) -> usize {
        self.bubbles.len()
    }

    /// The bubbles as nodes, oldest first, as they are at the clock the track was advanced to.
    /// Their text is drawn when `text` is set; the bubble's body is drawn either way.
    pub fn nodes(&self, text: bool) -> Vec<Node> {
        self.bubbles.iter().map(|b| self.node(b, text)).collect()
    }

    fn node(&self, b: &Bubble, text: bool) -> Node {
        let s = &b.spec;
        let (scale, dy, opacity) = match b.yielded {
            Some(y) => {
                let f = min(max((self.now - y.at) / YIELD_FADE, 0.0), 1.0);
                (1.0, 0.0, y.from * (1.0 - f))
            }
            None => {
                let p = popup_pose(self.now - b.at);
                (p.scale, p.dy, p.opacity)
            }
        };
        // About the anchor (0.5, 1), at the tip: scale first, then the translation.
        let (ax, ay) = (s.width / 2.0, s.height + BubbleSpec::TAIL);
        let transform = concat(
            concat(
                concat(make_translation(-ax, -ay), make_scale(scale, scale)),
                make_translation(0.0, dy),
            ),
            make_translation(s.tip.x, s.tip.y),
        );
        let (children, path) = b.parts.get(text, || {
            let path = s.path().map(Shared::new);
            let mut children = Vec::new();
            if let Some(path) = &path {
                children.push(Node::shape(
                    NodeId::indexed("popBody", b.id),
                    path.clone(),
                    Some(Paint::Solid(s.fill)),
                    None,
                ));
            }
            if text {
                let id = NodeId::indexed("popText", b.id);
                let frame = BubbleSpec::text_frame(s.font_size, s.width, s.height);
                children.push(Node::Text(BubbleSpec::run(
                    id,
                    s.text.clone(),
                    s.font_size,
                    s.text_color,
                    frame,
                )));
            }
            (Shared::new(children), path)
        });
        Node::Group {
            id: NodeId::indexed("pop", b.id),
            transform,
            opacity: opacity as f32,
            mask: None,
            shadow: Some(Shadow {
                color: RGBA::gray(0.0, 1.0),
                opacity: 0.3,
                radius: 2.0,
                offset: Vector::new(0.0, 1.0),
                path,
            }),
            children,
            is_static: false,
            animation: None,
        }
    }
}

// MARK: - Zzz

/// How often a Z spawns while the cat sleeps, in seconds of the frame clock (Swift: wall time).
pub const Z_EVERY: f64 = 1.35;
/// A Z's animation.
pub const Z_DURATION: f64 = 2.6;
const Z_SIZES: [f64; 3] = [6.0, 8.0, 10.0];
/// The scale from and to, about the Z's center, and how far it drifts.
const Z_SCALE: [f64; 2] = [0.7, 1.15];
const Z_DRIFT: (f64, f64) = (9.0, -20.0);
const Z_OPACITY_TIMES: [f64; 3] = [0.0, 0.25, 1.0];
const Z_OPACITY: [f64; 3] = [0.0, 1.0, 0.0];

/// What a Z's animation gives at an age: its scale about its own center, the translation, and its
/// opacity. The group's `easeOut` shapes all of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ZPose {
    pub scale: f64,
    pub dx: f64,
    pub dy: f64,
    pub opacity: f64,
}

pub fn zzz_pose(age: f64) -> ZPose {
    let e = ease_out(age / Z_DURATION);
    ZPose {
        scale: lerp(Z_SCALE[0], Z_SCALE[1], e),
        dx: Z_DRIFT.0 * e,
        dy: Z_DRIFT.1 * e,
        opacity: keyframes(&Z_OPACITY, &Z_OPACITY_TIMES, e),
    }
}

#[derive(Clone, Debug)]
struct Z {
    id: u32,
    at: f64,
    size: f64,
    /// Where it spawned: the center of its 12-wide frame, 7 above its middle.
    origin: Point,
    color: RGBA,
    /// Its node for Core Animation, the same every frame until it ends (`animated_nodes`).
    animated: Option<Node>,
}

impl Z {
    /// Its text layer's frame (`LayerKit.upright(z, frame:)`).
    fn frame(&self) -> Rect {
        Rect::new(
            self.origin.x - 6.0,
            self.origin.y - 7.0,
            12.0,
            self.size * 1.3,
        )
    }

    /// The Z at `p`, its group carrying `animation` when given.
    fn node(&self, p: ZPose, animation: Option<Animation>) -> Node {
        let frame = self.frame();
        let run = TextRun {
            id: NodeId::indexed("zzzText", self.id),
            text: "z".to_string(),
            font: FontKind::Rounded,
            size: self.size as f32,
            weight: 0.3,
            color: self.color,
            frame,
            align: Align::Center,
            upright: true,
        };
        let node = Node::group(NodeId::indexed("zzz", self.id), vec![Node::Text(run)])
            .with_transform(z_transform(frame, p))
            .with_opacity(p.opacity as f32);
        match animation {
            Some(a) => node.with_animation(a),
            None => node,
        }
    }

    /// `spawnZ`'s `CAAnimationGroup`, from the Z's spawn: the transform from the pose at 0 to
    /// the pose at the end (scale and drift), the opacity's keyframes, all under easeOut.
    fn animation(&self) -> Animation {
        let frame = self.frame();
        let end = ZPose {
            scale: Z_SCALE[1],
            dx: Z_DRIFT.0,
            dy: Z_DRIFT.1,
            opacity: Z_OPACITY[Z_OPACITY.len() - 1],
        };
        Animation {
            began: self.at,
            duration: Z_DURATION,
            transform_keys: vec![
                (0.0, z_transform(frame, zzz_pose(0.0))),
                (1.0, z_transform(frame, end)),
            ],
            opacity_keys: Z_OPACITY_TIMES
                .iter()
                .zip(Z_OPACITY)
                .map(|(&at, o)| (at, o as f32))
                .collect(),
            ease_out: true,
        }
    }
}

/// A Z's transform at `p`: scaled about the center of its `frame`, then moved.
fn z_transform(frame: Rect, p: ZPose) -> Transform {
    let (cx, cy) = (frame.mid_x(), frame.mid_y());
    concat(
        concat(
            concat(make_translation(-cx, -cy), make_scale(p.scale, p.scale)),
            make_translation(cx, cy),
        ),
        make_translation(p.dx, p.dy),
    )
}

/// The z's drifting up from a sleeping cat's head.
#[derive(Clone, Debug)]
pub struct ZzzTrack {
    /// `lastZ` (Swift starts it at 0), and `zIndex`, which cycles the sizes.
    last_z: f64,
    z_index: usize,
    next_id: u32,
    zs: Vec<Z>,
    now: f64,
}

impl Default for ZzzTrack {
    fn default() -> ZzzTrack {
        ZzzTrack {
            last_z: 0.0,
            z_index: 0,
            next_id: 0,
            zs: Vec::new(),
            now: 0.0,
        }
    }
}

impl ZzzTrack {
    pub fn new() -> ZzzTrack {
        ZzzTrack::default()
    }

    /// Draws up to `now`. While `asleep` (`pose.zzz`) a Z spawns beside the head every
    /// [`Z_EVERY`] seconds (`updateZzz`); finished ones go. A clock that went backwards restarts
    /// the count instead of waiting for it.
    pub fn advance(&mut self, now: f64, asleep: bool, head_offset: Vector, color: RGBA) {
        self.now = now;
        if now < self.last_z {
            self.last_z = now;
        }
        if asleep && now - self.last_z > Z_EVERY {
            self.last_z = now;
            let size = Z_SIZES[self.z_index % Z_SIZES.len()];
            self.z_index = self.z_index.wrapping_add(1);
            let id = self.next_id;
            self.next_id = self.next_id.wrapping_add(1);
            let mut z = Z {
                id,
                at: now,
                size,
                origin: Point::new(126.0 + head_offset.dx, 42.0 + head_offset.dy * 0.6),
                color,
                animated: None,
            };
            z.animated = Some(z.node(zzz_pose(0.0), Some(z.animation())));
            self.zs.push(z);
        }
        self.zs
            .retain(|z| (0.0..Z_DURATION).contains(&(now - z.at)));
    }

    pub fn count(&self) -> usize {
        self.zs.len()
    }

    /// The z's as nodes, oldest first, each posed at the clock the track was advanced to.
    pub fn nodes(&self) -> Vec<Node> {
        self.zs
            .iter()
            .map(|z| z.node(zzz_pose(self.now - z.at), None))
            .collect()
    }

    /// The z's for Core Animation to animate, oldest first (`RenderOptions::core_animation`):
    /// each at its spawn pose, whose opacity is 0, with the [`Animation`] that shows it. A Z's
    /// node is the same every frame until it ends: as `spawnZ` leaves the layer to the render
    /// server.
    pub fn animated_nodes(&self) -> Vec<Node> {
        self.zs
            .iter()
            .map(|z| {
                z.animated
                    .clone()
                    .unwrap_or_else(|| z.node(zzz_pose(0.0), Some(z.animation())))
            })
            .collect()
    }
}

// MARK: - Key release

/// A released key's `fillColor` fade.
pub const RELEASE_DURATION: f64 = 0.22;

#[derive(Clone, Copy, Debug)]
struct Fade {
    at: f64,
    from: RGBA,
    to: RGBA,
}

/// The keys fading back from their pressed color.
#[derive(Clone, Default, Debug)]
pub struct ReleaseFades {
    fades: BTreeMap<KeyCode, Fade>,
}

impl ReleaseFades {
    pub fn new() -> ReleaseFades {
        ReleaseFades::default()
    }

    /// `key` released at `now`: fades from `from` to `to`. A fade already running restarts, as
    /// adding an animation under the same key does.
    pub fn start(&mut self, key: KeyCode, now: f64, from: RGBA, to: RGBA) {
        self.fades.insert(key, Fade { at: now, from, to });
    }

    /// Drops the fades that are over at `now`.
    pub fn advance(&mut self, now: f64) {
        self.fades
            .retain(|_, f| (0.0..RELEASE_DURATION).contains(&(now - f.at)));
    }

    /// The fill `key` shows at `now` while it fades; `None` when it isn't. A fade keeps going
    /// when the key goes down again (Swift never removes it).
    pub fn fill(&self, key: KeyCode, now: f64) -> Option<RGBA> {
        let f = self.fades.get(&key)?;
        let age = now - f.at;
        if !(0.0..RELEASE_DURATION).contains(&age) {
            return None;
        }
        Some(RGBA::mix(f.from, f.to, ease_out(age / RELEASE_DURATION)))
    }

    pub fn clear(&mut self) {
        self.fades.clear();
    }

    /// Whether no key is fading.
    pub fn is_empty(&self) -> bool {
        self.fades.is_empty()
    }
}
