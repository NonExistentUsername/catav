//! What the rasterizer keeps between frames: the offscreen layers group opacity, masks and
//! shadows draw into (reused instead of reallocated), thin strokes' working buffers, and a bitmap
//! per static subtree (`Node::Group { is_static: true, .. }`).
//!
//! **Static subtrees.** A static subtree is drawn on its own into a clear layer the size of the
//! one it belongs to, under its device transform, and the pixels it covers are kept; while it
//! stays the same, later frames composite that bitmap instead of drawing it again. Compositing a
//! group drawn apart rounds a little differently from drawing its parts straight onto what lies
//! below (a level here and there on antialiased edges), which the parity metric allows.
//!
//! A bitmap is reused only for the very same subtree, so it can never be stale:
//! - **Identity:** the static group's id and the ids of every group above it ([`identity`]), and
//!   which occurrence of that path it is in the frame, as ids repeat (a wrapper group shares its
//!   child's id, the popcorn's held kernel shares a stage kernel's).
//! - **Key:** that identity, the device transform it is drawn under, and the size of the layer
//!   it is drawn into.
//! - **Content:** the subtree itself, compared with the one the bitmap was drawn from. Every
//!   color (the theme, night's palette, the backlight's legends), every path (the keyboard's
//!   geometry), every shadow (`RenderOptions::on_screen` gives ground shadows their paths) and
//!   every text run (`RenderOptions::text`) is in it, so any change draws the subtree again.
//! - **Fonts:** a frame drawn with other `Fonts` drops every bitmap (they hold drawn text).
//!
//! A bitmap not used in a frame is dropped at its end: a theme or geometry change, a resize or a
//! prop that left frees what no longer shows. A frame drawn over damaged regions alone
//! (`render_region`) keeps the bitmaps of the static subtrees it passes by without drawing.

use super::Fonts;
use super::stroke::FineScratch;
use crate::display_list::{Node, NodeId};
use std::collections::HashMap;
use tiny_skia::{Color, Pixmap, Transform};

/// Spare layers kept at most; deeper nesting allocates.
const SPARE: usize = 8;

/// The rasterizer's memory between frames: spare layers, scratch buffers and the static subtrees'
/// bitmaps. Keep one `Cache` per view. `end_frame` drops every bitmap the frame didn't use, so
/// two views sharing one (say the Large cat and the 320 pt Settings stage) would each throw away
/// the other's bitmaps every frame.
#[derive(Default)]
pub struct Cache {
    spare: Vec<Pixmap>,
    /// Thin strokes' working buffers.
    pub(super) fine: FineScratch,
    /// Wide strokes' working buffers.
    pub(super) coverage: super::coverage::Scratch,
    /// The static subtrees' bitmaps.
    pub(super) statics: Statics,
    /// How often each identity has come up in this frame.
    seen: HashMap<u64, u32>,
    /// The fonts the bitmaps' text was drawn with (their address).
    fonts: usize,
    /// How many times each static subtree was rasterized, by its id.
    static_draws: HashMap<NodeId, usize>,
}

impl Cache {
    pub fn new() -> Cache {
        Cache::default()
    }

    /// A transparent layer of this size. `None` for a zero size.
    pub(crate) fn take(&mut self, width: u32, height: u32) -> Option<Pixmap> {
        match self
            .spare
            .iter()
            .position(|p| p.width() == width && p.height() == height)
        {
            Some(i) => {
                let mut p = self.spare.swap_remove(i);
                p.fill(Color::TRANSPARENT);
                Some(p)
            }
            None => Pixmap::new(width, height),
        }
    }

    /// A layer of this size whose pixels are left as they were: the caller clears what it reads.
    /// `None` for a zero size.
    pub(crate) fn take_dirty(&mut self, width: u32, height: u32) -> Option<Pixmap> {
        match self
            .spare
            .iter()
            .position(|p| p.width() == width && p.height() == height)
        {
            Some(i) => Some(self.spare.swap_remove(i)),
            None => Pixmap::new(width, height),
        }
    }

    /// A frame begins, drawn with `fonts`.
    pub(super) fn begin_frame(&mut self, fonts: &dyn Fonts) {
        let fonts = fonts as *const dyn Fonts as *const () as usize;
        if fonts != self.fonts {
            self.statics.entries.clear();
            self.fonts = fonts;
        }
        self.statics.frame += 1;
        self.seen.clear();
    }

    /// The frame is drawn again from its root, over another region (`render_region`): the
    /// static subtrees come up in the same order, so their occurrences count from 0 again.
    pub(super) fn begin_pass(&mut self) {
        self.seen.clear();
    }

    /// The frame is drawn: the bitmaps it didn't use go.
    pub(super) fn end_frame(&mut self) {
        let frame = self.statics.frame;
        self.statics.entries.retain(|_, s| s.used == frame);
    }

    /// The key of a static subtree with this identity: the identity and how many times it has
    /// already come up in the frame.
    pub(super) fn static_key(&mut self, identity: u64) -> StaticKey {
        let n = self.seen.entry(identity).or_default();
        let key = (identity, *n);
        *n += 1;
        key
    }

    /// How many bitmaps are kept.
    pub fn static_count(&self) -> usize {
        self.statics.entries.len()
    }

    /// How many times the static subtrees named `id` have been rasterized (tests).
    pub fn static_draws(&self, id: NodeId) -> usize {
        self.static_draws.get(&id).copied().unwrap_or(0)
    }

    pub(super) fn count_static_draw(&mut self, id: NodeId) {
        *self.static_draws.entry(id).or_default() += 1;
    }

    /// The sizes of the layers kept for reuse (tests: how big the rasterizer's layers were).
    pub fn spare_sizes(&self) -> Vec<(u32, u32)> {
        self.spare.iter().map(|p| (p.width(), p.height())).collect()
    }

    /// Keeps `layer` for reuse. When the spares are full it replaces the smallest one if it is
    /// larger, so the target-size layers (costly to allocate) stay while shadows' small ones,
    /// whose sizes change from frame to frame, come and go.
    pub(crate) fn give(&mut self, layer: Pixmap) {
        if self.spare.len() < SPARE {
            self.spare.push(layer);
            return;
        }
        let area = |p: &Pixmap| p.width() as u64 * p.height() as u64;
        if let Some((i, smallest)) = self
            .spare
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| area(p))
            .map(|(i, p)| (i, area(p)))
            && area(&layer) > smallest
        {
            self.spare[i] = layer;
        }
    }
}

/// A static subtree's identity in its frame: [`identity`], and its occurrence.
pub(super) type StaticKey = (u64, u32);

/// The identity of a group named `id` under the group whose identity is `parent` (0 at the
/// root): FNV-1a over the ids along the way.
pub(super) fn identity(parent: u64, id: NodeId) -> u64 {
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut h = if parent == 0 {
        0xcbf2_9ce4_8422_2325
    } else {
        parent
    };
    for b in id.0.bytes().chain(id.1.to_le_bytes()).chain([0xff]) {
        h = (h ^ b as u64).wrapping_mul(PRIME);
    }
    h
}

/// Whether `a` and `b` are the same subtree, or the same but for the root group's opacity when
/// `but_opacity`.
fn same(a: &Node, b: &Node, but_opacity: bool) -> bool {
    match (a, b) {
        (
            Node::Group {
                id,
                transform,
                mask,
                shadow,
                children,
                is_static,
                ..
            },
            Node::Group {
                id: id2,
                transform: transform2,
                mask: mask2,
                shadow: shadow2,
                children: children2,
                is_static: is_static2,
                ..
            },
        ) if but_opacity => {
            id == id2
                && transform == transform2
                && mask == mask2
                && shadow == shadow2
                && is_static == is_static2
                && children == children2
        }
        _ => a == b,
    }
}

/// A static subtree drawn once.
struct Static {
    /// The subtree as it was drawn.
    node: Node,
    /// The transform it was drawn under and the size of the layer it was drawn into.
    ts: Transform,
    layer: (u32, u32),
    /// The pixels it covers and where their top-left corner goes; `None` when it draws nothing.
    bitmap: Option<(Pixmap, (i32, i32))>,
    /// The last frame that drew it.
    used: u64,
}

/// The static subtrees' bitmaps, by key.
#[derive(Default)]
pub(super) struct Statics {
    entries: HashMap<StaticKey, Static>,
    /// The frame being drawn (counting from 1).
    frame: u64,
}

impl Statics {
    /// Whether the bitmap kept for `key` was drawn from this very `node` under `ts` into a layer
    /// this size (but for the group's own opacity when `fades`); if so it is marked as used by
    /// this frame.
    pub(super) fn has(
        &mut self,
        key: StaticKey,
        node: &Node,
        ts: Transform,
        layer: (u32, u32),
        fades: bool,
    ) -> bool {
        match self.entries.get_mut(&key) {
            Some(s) if s.ts == ts && s.layer == layer && same(&s.node, node, fades) => {
                s.used = self.frame;
                true
            }
            _ => false,
        }
    }

    /// Keeps what `node` drew under `ts` into a layer this size.
    pub(super) fn keep(
        &mut self,
        key: StaticKey,
        node: Node,
        ts: Transform,
        layer: (u32, u32),
        bitmap: Option<(Pixmap, (i32, i32))>,
    ) {
        let s = Static {
            node,
            ts,
            layer,
            bitmap,
            used: self.frame,
        };
        self.entries.insert(key, s);
    }

    /// Keeps the bitmap for `key`, if there is one, through this frame without drawing it (a
    /// damaged region that doesn't reach it). It is still compared before it is next used.
    pub(super) fn touch(&mut self, key: StaticKey) {
        if let Some(s) = self.entries.get_mut(&key) {
            s.used = self.frame;
        }
    }

    /// The bitmap kept for `key` and where it goes.
    pub(super) fn bitmap(&self, key: StaticKey) -> Option<(&Pixmap, (i32, i32))> {
        let (p, at) = self.entries.get(&key)?.bitmap.as_ref()?;
        Some((p, *at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::NoText;
    use crate::raster::render;
    use crate::renderer::{RenderOptions, Renderer};
    use crate::theme::CatTheme;
    use catav_core::behavior::behavior_catalog::BehaviorCatalog;
    use catav_core::behavior::cat_brain::BrainConfig;
    use catav_core::geom::Rect;
    use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
    use catav_core::session::CatSession;
    use tiny_skia::Transform;

    /// The app's Large view: 240 pt at scale 2, as on screen (where the ground shadows show).
    const ON_SCREEN: RenderOptions = RenderOptions {
        on_screen: true,
        text: true,
        core_animation: false,
    };

    struct Idle {
        session: CatSession,
        renderer: Renderer,
        frames: usize,
    }

    impl Idle {
        fn new() -> Idle {
            let catalog = BehaviorCatalog::standard();
            let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
            let session =
                CatSession::new(geometry.clone(), BrainConfig::new(), None, catalog.clone());
            let mut renderer = Renderer::new(CatTheme::INK, geometry, &catalog);
            renderer.layout(Rect::new(0.0, 0.0, 240.0, 206.4), 2.0);
            Idle {
                session,
                renderer,
                frames: 0,
            }
        }

        /// The next frame (30 fps), drawn with `cache`.
        fn frame(&mut self, cache: &mut Cache) -> Pixmap {
            self.frames += 1;
            let frame = self.session.step_to(self.frames as f64 / 30.0);
            self.renderer.apply(&frame, &self.session, ON_SCREEN);
            let mut target = Pixmap::new(480, 412).unwrap();
            let base = Transform::from_row(2.4, 0.0, 0.0, 2.4, 0.0, -0.8);
            render(
                self.renderer.display_list(),
                &mut target,
                base,
                &NoText,
                cache,
            );
            target
        }
    }

    /// Ten frames of an idle cat rasterize the keyboard's body and the ground shadows once; the
    /// frames drawn from their bitmaps are the frames drawn afresh.
    #[test]
    fn static_subtrees_are_drawn_once() {
        let mut idle = Idle::new();
        let mut cache = Cache::new();
        let mut last = None;
        for _ in 0..10 {
            last = Some(idle.frame(&mut cache));
        }
        assert_eq!(cache.static_draws(NodeId::new("keyboardBody")), 1);
        assert_eq!(cache.static_draws(NodeId::new("shadowGroup")), 1);
        let afresh = {
            let mut c = Cache::new();
            let mut target = Pixmap::new(480, 412).unwrap();
            let base = Transform::from_row(2.4, 0.0, 0.0, 2.4, 0.0, -0.8);
            render(
                idle.renderer.display_list(),
                &mut target,
                base,
                &NoText,
                &mut c,
            );
            target
        };
        assert!(last.unwrap().data() == afresh.data());
    }

    /// A static subtree that changes (the keyboard recolored by a theme) is drawn again, and the
    /// bitmaps no frame uses any more go.
    #[test]
    fn a_changed_static_subtree_is_drawn_again() {
        let mut idle = Idle::new();
        let mut cache = Cache::new();
        idle.frame(&mut cache);
        idle.frame(&mut cache);
        let kept = cache.static_count();
        assert_eq!(cache.static_draws(NodeId::new("keyboardBody")), 1);
        idle.renderer.set_theme(CatTheme {
            keyboard: crate::theme::KeyboardFinish::Silver,
            ..CatTheme::INK
        });
        let silver = idle.frame(&mut cache);
        assert_eq!(cache.static_draws(NodeId::new("keyboardBody")), 2);
        assert_eq!(cache.static_count(), kept);
        let mut afresh = Pixmap::new(480, 412).unwrap();
        let base = Transform::from_row(2.4, 0.0, 0.0, 2.4, 0.0, -0.8);
        let list = idle.renderer.display_list();
        render(list, &mut afresh, base, &NoText, &mut Cache::new());
        assert!(silver.data() == afresh.data());
    }

    /// A frame drawn over damaged regions alone keeps the bitmaps of the static subtrees its
    /// regions don't reach (the rim's fill, under the rim's mask, skipped with it), so they
    /// aren't drawn again when the damage comes back to them.
    #[test]
    fn damaged_regions_keep_the_bitmaps_they_pass_by() {
        use crate::raster::{Damage, PixelRect, render_region};
        let mut idle = Idle::new();
        let mut cache = Cache::new();
        let mut target = idle.frame(&mut cache);
        let base = Transform::from_row(2.4, 0.0, 0.0, 2.4, 0.0, -0.8);
        let list = idle.renderer.display_list();
        let corner = Damage::Rects(vec![PixelRect::new(0, 0, 8, 8)]);
        render_region(list, &mut target, base, &NoText, &mut cache, &corner);
        let all = Damage::Rects(vec![PixelRect::new(0, 0, 480, 412)]);
        render_region(list, &mut target, base, &NoText, &mut cache, &all);
        assert_eq!(cache.static_draws(NodeId::new("rimFill")), 1);
        assert_eq!(cache.static_draws(NodeId::new("keyboardBody")), 1);
    }

    #[test]
    fn full_spares_keep_the_largest_layers() {
        let mut cache = Cache::new();
        for i in 0..SPARE as u32 {
            cache.give(Pixmap::new(10 + i, 10).unwrap());
        }
        cache.give(Pixmap::new(480, 412).unwrap());
        cache.give(Pixmap::new(5, 5).unwrap());
        let sizes = cache.spare_sizes();
        assert_eq!(sizes.len(), SPARE);
        assert!(sizes.contains(&(480, 412)));
        assert!(!sizes.contains(&(10, 10)), "the smallest went");
        assert!(!sizes.contains(&(5, 5)), "a smaller one isn't kept");
        // Taken back by exact size, cleared.
        let p = cache.take(480, 412).unwrap();
        assert!(p.data().iter().all(|&b| b == 0));
        assert!(!cache.spare_sizes().contains(&(480, 412)));
    }
}
