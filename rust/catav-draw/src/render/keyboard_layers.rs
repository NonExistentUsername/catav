//! `CatKit/Render/KeyboardLayers.swift`: the cat's little keyboard. Body, lip, highlight, the
//! F-key strip, keycaps with their labels, the shades under them, the backlight's underglow, and
//! pressed and lit keys.
//!
//! Swift recolors a key's layers when its state changes (`paint`); here a key's colors are worked
//! out from that same state when the nodes are built, which is the same picture: every change of
//! a key's state (pressed, lit, the palette, the backlight's legend step) repainted it in Swift.

use crate::animations::ReleaseFades;
use crate::color::RGBA;
use crate::display_list::{
    Align, FontKind, Node, NodeId, Paint, Shadow, Shared, Stroke, TextRun, make_translation,
};
use crate::path::MutablePath;
use crate::render::memo::{Memo, SharedList};
use crate::renderer::RenderOptions;
use crate::theme::CatPalette;
use catav_core::geom::{Point, Rect, Vector};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::KeyboardGeometry;
use catav_core::keyboard::us_key_labels::USKeyLabels;
use catav_core::layout::CatLayout;
use catav_core::math::{max, min};
use std::collections::{BTreeMap, BTreeSet};
use tiny_skia::Path;

/// `NSFont.Weight.semibold` and `.medium`.
const SEMIBOLD: f32 = 0.3;
const MEDIUM: f32 = 0.23;

/// One keycap: its shape and its label.
#[derive(Clone, Debug)]
struct Key {
    code: KeyCode,
    /// The cap on the canvas, inset for the gaps.
    rect: Rect,
    path: Option<Shared<Path>>,
    label: String,
    /// The label layer's opacity (`setLabelOpacity`, `setDown` and `layoutLabels` set it).
    label_opacity: f32,
}

#[derive(Clone, Debug)]
pub struct KeyboardLayers {
    layout: CatLayout,
    geometry: KeyboardGeometry,
    palette: CatPalette,
    label_opacity: f32,
    /// In the geometry's order (the container's).
    keys: Vec<Key>,
    /// Where each code's key is (`keys[code]`).
    index: BTreeMap<KeyCode, usize>,
    labels: BTreeMap<KeyCode, String>,
    down: BTreeSet<KeyCode>,
    /// The backlight, 0 … 1, and keys lit in a color (`set_lighting`).
    backlight: f64,
    /// How many times the legends were recolored for the backlight (tests).
    legend_repaints: usize,
    /// The backlight as the legends show it: in 16 steps, so a fading backlight recolors them
    /// only when the change is visible.
    legend_step: f64,
    lit: BTreeMap<KeyCode, RGBA>,
    lip: Option<Path>,
    body: Option<Path>,
    highlight: Option<Path>,
    strip: Option<Path>,
    key_shades: Option<Path>,
    underglow: Option<Path>,
    /// The 13 slots of the F-key strip, and the fill a pressed slot was given.
    strip_slots: Vec<(Option<Path>, Option<RGBA>)>,
    /// The clock of the frame being drawn, and the keys fading back from pressed (on screen
    /// only: `render(in:)` never shows a fade).
    clock: f64,
    fades: ReleaseFades,
    /// The container's parts as last built (`container`): kept while what they are built from
    /// stays the same, dropped when the keys or their labels change.
    built: Built,
    /// Counts the changes to what the container shows: the whole container is kept for one
    /// count (and options).
    version: u64,
}

/// What one keycap's nodes are built from, beside its shape and label: its colors (pressed, lit,
/// fading), its label's opacity and the options.
#[derive(Clone, Copy, PartialEq)]
struct CapLook {
    down: bool,
    fill: RGBA,
    stroke: RGBA,
    label: RGBA,
    shadow: RGBA,
    shadow_opacity: f32,
    label_opacity: f32,
    on_screen: bool,
    text: bool,
}

/// The container's parts kept from the frame that built them.
#[derive(Clone, Debug, Default)]
struct Built {
    /// The whole container, by the version of the keyboard's state it shows and the options.
    container: Memo<(u64, RenderOptions), Node>,
    /// Lip, body, highlight and strip, by their colors (lip, body, edge, keycap).
    body: Memo<[RGBA; 4], Node>,
    shades: Memo<(), Option<Node>>,
    /// The underglow, by its opacity and whether it is on screen.
    underglow: Memo<(f32, bool), Option<Node>>,
    /// Each key's `keyCap` group, in the keys' order.
    caps: Vec<Memo<CapLook, Node>>,
    list: SharedList,
}

impl KeyboardLayers {
    /// The backlight's color, and a lit key's legend.
    pub fn glow() -> RGBA {
        RGBA::hex(0xF3F7FF, 1.0)
    }

    pub fn lit_label() -> RGBA {
        RGBA::hex(0x2B2210, 1.0)
    }

    pub fn new(geometry: KeyboardGeometry, layout: CatLayout, palette: CatPalette) -> Self {
        let mut k = KeyboardLayers {
            layout,
            geometry,
            palette,
            label_opacity: 1.0,
            keys: vec![],
            index: BTreeMap::new(),
            labels: BTreeMap::new(),
            down: BTreeSet::new(),
            backlight: 0.0,
            legend_repaints: 0,
            legend_step: 0.0,
            lit: BTreeMap::new(),
            lip: None,
            body: None,
            highlight: None,
            strip: None,
            key_shades: None,
            underglow: None,
            strip_slots: vec![],
            clock: 0.0,
            fades: ReleaseFades::new(),
            built: Built::default(),
            version: 0,
        };
        k.rebuild();
        k
    }

    pub fn key_count(&self) -> usize {
        self.index.len()
    }

    pub fn down(&self) -> &BTreeSet<KeyCode> {
        &self.down
    }

    pub fn backlight(&self) -> f64 {
        self.backlight
    }

    pub fn lit(&self) -> &BTreeMap<KeyCode, RGBA> {
        &self.lit
    }

    pub fn legend_repaints(&self) -> usize {
        self.legend_repaints
    }

    pub fn set_geometry(&mut self, g: KeyboardGeometry) {
        self.geometry = g;
        self.rebuild();
    }

    pub fn set_palette(&mut self, p: CatPalette) {
        self.palette = p;
        self.apply_colors();
        self.changed();
    }

    /// What the container shows changed.
    fn changed(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    pub fn set_labels(&mut self, l: BTreeMap<KeyCode, String>) {
        self.changed();
        self.labels = l;
        for i in 0..self.keys.len() {
            self.keys[i].label = self.label(self.keys[i].code);
        }
        self.built.caps.iter_mut().for_each(Memo::clear);
        self.layout_labels();
    }

    /// A key's frame on the canvas (its cap, or its strip slot).
    pub fn frame(&self, code: KeyCode) -> Option<Rect> {
        if let Some(&i) = self.index.get(&code) {
            return Some(self.keys[i].rect);
        }
        let slot = self.geometry.strip_target(code)?;
        Some(self.layout.canvas_rect(slot, &self.geometry))
    }

    pub fn set_label_opacity(&mut self, o: f32) {
        self.changed();
        self.label_opacity = o;
        for k in &mut self.keys {
            k.label_opacity = o;
        }
    }

    /// Lights the keyboard (see `KeyboardLighting`); only what changed is touched.
    pub fn set_lighting(&mut self, b: f64, new_lit: BTreeMap<KeyCode, RGBA>) {
        let level = min(max(b, 0.0), 1.0);
        if (level - self.backlight).abs() > 0.001 || (level == 0.0) != (self.backlight == 0.0) {
            self.backlight = level;
            let step = (level * 16.0).round() / 16.0;
            if step != self.legend_step {
                self.legend_step = step;
                self.apply_backlight();
            }
            self.changed();
        }
        if new_lit != self.lit {
            self.lit = new_lit;
            self.changed();
        }
    }

    /// The clock of the frame being drawn: where the key fades are read, and past which they end.
    pub fn set_clock(&mut self, now: f64) {
        self.clock = now;
        // A fading key's fill follows the clock, and it ends at its time.
        if !self.fades.is_empty() {
            self.changed();
        }
        self.fades.advance(now);
    }

    /// A key's fill when it isn't pressed: its lit color, or the keycap (`restingFill`).
    fn resting_fill(&self, code: KeyCode) -> RGBA {
        self.lit.get(&code).copied().unwrap_or(self.palette.kb_key)
    }

    /// A key goes down or up. On screen Core Animation fades a released key back over 0.22 s
    /// (`ReleaseFades`); `render(in:)` shows it at its final color at once.
    pub fn set_down(&mut self, code: KeyCode, is_down: bool) {
        self.changed();
        if !is_down && self.index.contains_key(&code) {
            let (from, to) = (self.palette.key_down, self.resting_fill(code));
            self.fades.start(code, self.clock, from, to);
        }
        if is_down {
            self.down.insert(code);
        } else {
            self.down.remove(&code);
        }
        if let Some(&i) = self.index.get(&code) {
            self.keys[i].label_opacity = if is_down { 1.0 } else { self.label_opacity };
        } else if let Some(slot) = self.slot_index(code) {
            let fill = is_down.then_some(self.palette.key_down);
            if let Some(s) = self.strip_slots.get_mut(slot) {
                s.1 = fill;
            }
        }
    }

    // MARK: - Build

    fn rebuild(&mut self) {
        self.changed();
        self.fades.clear();
        self.keys.clear();
        self.index.clear();
        self.strip_slots.clear();
        self.down.clear();

        let base = self.layout.keyboard_base(&self.geometry);
        self.body = rounded(base, 5.5, 5.0);
        self.lip = rounded(base.offset_by(0.0, 2.2), 5.5, 5.0);
        let mut hl = MutablePath::new();
        hl.move_to(Point::new(base.min_x() + 5.0, base.min_y() + 0.7));
        hl.add_line(Point::new(base.max_x() - 5.0, base.min_y() + 0.7));
        self.highlight = hl.path();

        let strip_rect = self
            .layout
            .canvas_rect(self.geometry.strip_rect, &self.geometry)
            .inset_by(0.6, 0.0);
        self.strip = rounded(strip_rect, 1.0, 1.0);
        for i in 0..13 {
            let w = strip_rect.width() / 13.0;
            let r = Rect::new(
                strip_rect.min_x() + i as f64 * w + 0.3,
                strip_rect.min_y(),
                w - 0.6,
                strip_rect.height(),
            );
            self.strip_slots.push((rounded(r, 0.8, 0.8), None));
        }

        for cap in self.geometry.keys.clone() {
            let r = self
                .layout
                .canvas_rect(cap.rect, &self.geometry)
                .inset_by(0.55, 0.45);
            let label = self.label(cap.code);
            self.index.insert(cap.code, self.keys.len());
            self.keys.push(Key {
                code: cap.code,
                rect: r,
                path: rounded(r, 1.7, 1.5).map(Shared::new),
                label,
                label_opacity: self.label_opacity,
            });
        }
        self.built = Built {
            caps: self.keys.iter().map(|_| Memo::new()).collect(),
            ..Built::default()
        };
        let mut shades = MutablePath::new();
        for k in &self.keys {
            shades.move_to(Point::new(k.rect.min_x() + 1.2, k.rect.max_y() - 0.25));
            shades.add_line(Point::new(k.rect.max_x() - 1.2, k.rect.max_y() - 0.25));
        }
        self.key_shades = shades.path();
        let mut glow = MutablePath::new();
        for k in &self.keys {
            glow.add_rounded_rect(k.rect.inset_by(-0.7, -0.7), 1.2, 1.2);
        }
        self.underglow = glow.path();
        self.layout_labels();
        self.apply_colors();
    }

    fn layout_labels(&mut self) {
        for k in &mut self.keys {
            k.label_opacity = if self.down.contains(&k.code) {
                1.0
            } else {
                self.label_opacity
            };
        }
    }

    /// A label's point size and weight: 4.6 pt semibold for one letter or digit, 3.4 pt
    /// otherwise (semibold for one character, medium for more). Characters are counted as
    /// `char`s; every key label is one scalar per character.
    ///
    /// On a PC keyboard (`pc`) the words (Ctrl, Shift, Enter: three characters or more) are
    /// 3.0 pt, one size for all, so ISO's one-unit-wide Enter keeps room on both sides
    /// (`tests/pc_labels.rs`). The Mac's keyboards have no such word.
    fn label_font(text: &str, pc: bool) -> (f64, f32) {
        let count = text.chars().count();
        let letter_or_digit = text
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c.is_numeric());
        let size = if count <= 1 && letter_or_digit {
            4.6
        } else if pc && count >= 3 {
            3.0
        } else {
            3.4
        };
        (size, if count <= 1 { SEMIBOLD } else { MEDIUM })
    }

    fn apply_colors(&mut self) {
        self.apply_backlight();
    }

    /// Light keycaps (Silver): a backlight can't brighten them, so only the gaps glow, faintly.
    fn light_keys(&self) -> bool {
        let k = self.palette.kb_key;
        0.2126 * k.r + 0.7152 * k.g + 0.0722 * k.b >= 0.5
    }

    fn backlight_strength(&self) -> f64 {
        if self.light_keys() { 0.35 } else { 1.0 }
    }

    /// Recolors the legends for the backlight's step (the gap glow follows every change itself).
    fn apply_backlight(&mut self) {
        self.legend_repaints += 1;
    }

    /// The legends' color at this backlight step.
    fn legend(&self) -> RGBA {
        let step = if self.light_keys() {
            0.0
        } else {
            self.legend_step
        };
        RGBA::mix(self.palette.kb_label, Self::glow(), step)
    }

    /// The underglow's opacity: 0 when hidden (no backlight).
    pub fn underglow_opacity(&self) -> f32 {
        if self.backlight == 0.0 {
            0.0
        } else {
            (0.3 * self.backlight * self.backlight_strength()) as f32
        }
    }

    /// A key's colors from its state: pressed beats lit beats the (backlit) keycap. Returns the
    /// fill, the stroke, the label's color and the shadow (color, opacity). Legends glow by
    /// color, not by shadow (sixty text shadows would cost an offscreen pass every frame).
    fn paint(&self, code: KeyCode) -> (RGBA, RGBA, RGBA, RGBA, f32) {
        let p = &self.palette;
        if self.down.contains(&code) {
            (p.key_down, p.key_down, p.key_down_label, p.key_down, 0.7)
        } else if let Some(&lit) = self.lit.get(&code) {
            (lit, lit, Self::lit_label(), lit, 0.8)
        } else {
            (p.kb_key, p.kb_key_edge, self.legend(), p.key_down, 0.0)
        }
    }

    /// A key's fill as drawn now.
    pub fn key_fill(&self, code: KeyCode) -> Option<RGBA> {
        self.index.get(&code).map(|_| self.paint(code).0)
    }

    /// A key's legend color as drawn now.
    pub fn legend_color(&self, code: KeyCode) -> Option<RGBA> {
        self.index.get(&code).map(|_| self.paint(code).2)
    }

    fn label(&self, code: KeyCode) -> String {
        if let Some(l) = self.labels.get(&code) {
            return l.clone();
        }
        if let Some(s) = self.geometry.cap(code).and_then(|cap| cap.symbol) {
            return s.to_string();
        }
        USKeyLabels::labels()
            .get(&code)
            .map_or(String::new(), |s| s.to_string())
    }

    fn slot_index(&self, code: KeyCode) -> Option<usize> {
        let slot = self.geometry.strip_target(code)?;
        let i = (slot.min_x() / (self.geometry.strip_rect.width() / 13.0)).round();
        (i >= 0.0).then_some(i as usize)
    }

    // MARK: - Nodes

    /// The keyboard's container, back to front: lip, body, highlight and strip (in a
    /// `keyboardBody` group), underglow, key shades, the strip's slots, then each key's shape and
    /// label in the geometry's order, the two in a `keyCap` group. Everything but the underglow
    /// and the strip's pressed slots is static: the rasterizer keeps its bitmap while it stays
    /// the same (a key is drawn again when it is pressed, lit, fading or recolored).
    ///
    /// A pressed or lit key casts a shadow in its color; on screen from its own path
    /// (`shadowPath`), under `render(in:)` from what it draws. The underglow alike.
    pub fn container(&self, opts: RenderOptions) -> Node {
        self.built
            .container
            .get((self.version, opts), || self.build_container(opts))
    }

    fn build_container(&self, opts: RenderOptions) -> Node {
        let p = &self.palette;
        let built = &self.built;
        let mut out = Vec::with_capacity(self.keys.len() + 4);
        out.push(
            built
                .body
                .get([p.kb_lip, p.kb_body, p.kb_edge, p.kb_key], || self.body()),
        );
        if self.backlight != 0.0 {
            let o = self.underglow_opacity();
            out.extend(
                built
                    .underglow
                    .get((o, opts.on_screen), || self.underglow(o, opts)),
            );
        }
        out.extend(built.shades.get((), || {
            self.key_shades.as_ref().map(|shades| {
                Node::shape(
                    NodeId::new("keyShades"),
                    shades.clone(),
                    None,
                    Some(line((RGBA::gray(0.0, 0.2), 0.5))),
                )
                .as_static()
            })
        }));
        for (i, (path, fill)) in self.strip_slots.iter().enumerate() {
            if let (Some(path), Some(fill)) = (path, fill) {
                out.push(Node::shape(
                    NodeId::indexed("stripSlot", i as u32),
                    path.clone(),
                    Some(Paint::Solid(*fill)),
                    None,
                ));
            }
        }
        let pc = self.geometry.layout.is_pc();
        for (i, (k, memo)) in self.keys.iter().zip(&built.caps).enumerate() {
            let (mut fill, stroke, label, shadow, shadow_opacity) = self.paint(k.code);
            if opts.on_screen
                && let Some(fading) = self.fades.fill(k.code, self.clock)
            {
                fill = fading;
            }
            let look = CapLook {
                down: self.down.contains(&k.code),
                fill,
                stroke,
                label,
                shadow,
                shadow_opacity,
                label_opacity: k.label_opacity,
                on_screen: opts.on_screen,
                text: opts.text,
            };
            out.push(memo.get(look, || Self::cap(i as u32, k, look, pc)));
        }
        Node::group(NodeId::new("keyboard"), built.list.share(out))
    }

    /// Lip, body, highlight and strip: one static bitmap.
    fn body(&self) -> Node {
        let p = &self.palette;
        let id = NodeId::new;
        let mut base = Vec::new();
        let mut put = |name: &'static str,
                       path: &Option<Path>,
                       fill: Option<RGBA>,
                       stroke: Option<(RGBA, f32)>| {
            if let Some(path) = path {
                base.push(Node::shape(
                    id(name),
                    path.clone(),
                    fill.map(Paint::Solid),
                    stroke.map(line),
                ));
            }
        };
        put("lip", &self.lip, Some(p.kb_lip), None);
        put("body", &self.body, Some(p.kb_body), Some((p.kb_edge, 0.6)));
        let highlight = RGBA::gray(1.0, if p.kb_body.r > 0.6 { 0.7 } else { 0.10 });
        put("highlight", &self.highlight, None, Some((highlight, 0.6)));
        if let Some(strip) = &self.strip {
            base.push(
                Node::shape(
                    id("strip"),
                    strip.clone(),
                    Some(Paint::Solid(p.kb_key)),
                    None,
                )
                .with_opacity(0.55),
            );
        }
        Node::group(id("keyboardBody"), base).as_static()
    }

    /// A soft spill: the gap light blurs a little past the keycaps.
    fn underglow(&self, opacity: f32, opts: RenderOptions) -> Option<Node> {
        let glow = Shared::new(self.underglow.clone()?);
        Some(
            Node::shape(
                NodeId::new("underglow"),
                glow.clone(),
                Some(Paint::Solid(Self::glow())),
                None,
            )
            .with_shadow(Shadow {
                color: Self::glow(),
                opacity: 0.9,
                radius: 1.4,
                offset: Vector::ZERO,
                path: opts.on_screen.then_some(glow),
            })
            .with_opacity(opacity),
        )
    }

    /// Key `i`'s shape and label, in a `keyCap` group; `pc` for a PC keyboard's label sizes.
    fn cap(i: u32, k: &Key, look: CapLook, pc: bool) -> Node {
        let mut cap = Vec::with_capacity(2);
        let press = if look.down {
            make_translation(0.0, 0.7)
        } else {
            make_translation(0.0, 0.0)
        };
        if let Some(path) = &k.path {
            let mut shape = Node::shape(
                NodeId::indexed("key", i),
                path.clone(),
                Some(Paint::Solid(look.fill)),
                Some(line((look.stroke, 0.35))),
            );
            if look.shadow_opacity > 0.0 {
                shape = shape.with_shadow(Shadow {
                    color: look.shadow,
                    opacity: look.shadow_opacity,
                    radius: 2.2,
                    offset: Vector::ZERO,
                    path: look.on_screen.then(|| path.clone()),
                });
            }
            if look.down {
                shape = shape.with_transform(press);
            }
            cap.push(shape);
        }
        if look.text {
            let (size, weight) = Self::label_font(&k.label, pc);
            let run = TextRun {
                id: NodeId::indexed("keyLabel", i),
                text: k.label.clone(),
                font: FontKind::System,
                size: size as f32,
                weight,
                color: look.label,
                frame: Rect::new(
                    k.rect.min_x(),
                    k.rect.mid_y() - size * 0.62,
                    k.rect.width(),
                    size * 1.3,
                ),
                align: Align::Center,
                upright: true,
            };
            cap.push(
                Node::Text(run)
                    .with_opacity(look.label_opacity)
                    .with_transform(press),
            );
        }
        Node::group(NodeId::indexed("keyCap", i), cap).as_static()
    }
}

fn rounded(r: Rect, cw: f64, ch: f64) -> Option<Path> {
    let mut p = MutablePath::new();
    p.add_rounded_rect(r, cw, ch);
    p.path()
}

fn line((color, width): (RGBA, f32)) -> Stroke {
    Stroke {
        width,
        color,
        dash: None,
    }
}
