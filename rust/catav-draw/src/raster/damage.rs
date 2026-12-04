//! What changed between two frames' display lists, in the target's pixels: a live window keeps
//! the last frame, redraws only that ([`super::render_region`]) and presents only that, and skips
//! a frame where nothing changed (desktop map §4).
//!
//! **The walk.** Both roots are walked together, child by child **by position** (ids aren't
//! unique: a wrapper group shares its child's id), with the transform accumulated from `base`:
//! - a group whose own transform, opacity, mask, shadow and static flag are equal goes on to its
//!   children, unless they are the very same part as last frame (`Shared::ptr_eq`, the memos'
//!   unchanged parts), which nothing in can have changed;
//! - two children that differ otherwise (a shape, a run, a group's own properties) add both
//!   their old and their new bounds; a child only one list has (the lists' lengths differ) adds
//!   its own;
//! - a group with a shadow adds its whole old and new bounds when anything in it changed: the
//!   blur spreads a change, and its content is drawn in a layer placed by the whole content's
//!   bounds. So does a group with an opacity under 1 whose subtree turns from one primitive to
//!   more or back, which `render` then composites another way.
//!
//! Everything else is drawn in place: a node's pixels depend on it, its ancestors' transforms and
//! opacities, and what is under it there, not on where its siblings are (offscreen layers are the
//! target's size, under the same transforms; a static subtree's bitmap is drawn the same way). So
//! a pixel outside every bound added is drawn alike in both frames.
//!
//! **The bounds** are [`super::bounds`], an outer bound of what a node draws (half strokes,
//! shadows' reach and offset, glyphs, the antialiased pixel), within the masks above it; each is
//! padded by [`PAD`] pixels, and the rects merged where one costs little more than two.

use super::{Bounds, Fonts, PixelRect, bounds, casts, primitives, unit};
use crate::display_list::{DisplayList, Mask, Node, Shared};
use tiny_skia::Transform;

/// What to redraw of a target that shows the last frame.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Damage {
    /// Nothing changed: the frame needn't be drawn or presented.
    Empty,
    /// Everything: the first frame, a new size, canvas transform or fonts ([`DamageTracker`]).
    Full,
    /// These pixels of the target, padded and merged. From [`damage`] they may reach past its
    /// edges; from [`DamageTracker`] they lie within it.
    Rects(Vec<PixelRect>),
}

/// Pixels added on every side of each changed bound, past its antialiased pixel.
pub const PAD: i32 = 2;

/// Two rects become one when it covers at most this many pixels more than they do apart: each
/// rect is a pass over the whole list (`render_region`), which costs about as much as drawing
/// that many pixels.
const SLACK: i64 = 4096;

/// At most this many rects; past it the two that merge most cheaply do.
const MAX_RECTS: usize = 4;

/// Coordinates are held within ±this, far past any window, so areas don't overflow.
const FAR: i32 = 1 << 24;

/// The pixels that differ between `prev` and `next` drawn under `base` with `fonts` (padded,
/// merged, possibly past the target's edges), or [`Damage::Empty`] when they draw alike.
/// Never [`Damage::Full`]: a change of size, transform or fonts is [`DamageTracker`]'s to see.
pub fn damage(
    prev: &DisplayList,
    next: &DisplayList,
    base: Transform,
    fonts: &dyn Fonts,
) -> Damage {
    within(prev, next, base, fonts, (-FAR, -FAR, FAR, FAR))
}

/// [`damage`], each rect clipped to `area` (x0, y0, x1, y1) before they are merged.
fn within(
    prev: &DisplayList,
    next: &DisplayList,
    base: Transform,
    fonts: &dyn Fonts,
    area: (i32, i32, i32, i32),
) -> Damage {
    let mut changed = Vec::new();
    diff(&prev.root, &next.root, base, None, fonts, &mut changed);
    let mut rects = Vec::new();
    for b in changed {
        if let Some(r) = b.pixels().grown(PAD).clip(area.0, area.1, area.2, area.3) {
            insert(&mut rects, r);
            if rects.len() > MAX_RECTS {
                let (i, j) = cheapest_pair(&rects);
                // `j > i`: taking `j` out first leaves `i` where it is.
                let b = rects.swap_remove(j);
                let a = rects.swap_remove(i);
                insert(&mut rects, a.union(b));
            }
        }
    }
    if rects.is_empty() {
        Damage::Empty
    } else {
        Damage::Rects(rects)
    }
}

/// Adds to `out` the bounds of what differs between `a` and `b`, drawn under `ts`, each within
/// `clip` (the masks above them; `None` for none).
fn diff(
    a: &Node,
    b: &Node,
    ts: Transform,
    clip: Option<Bounds>,
    fonts: &dyn Fonts,
    out: &mut Vec<Bounds>,
) {
    if let (
        Node::Group {
            transform,
            opacity,
            mask,
            shadow,
            children,
            is_static,
            ..
        },
        Node::Group {
            transform: transform2,
            opacity: opacity2,
            mask: mask2,
            shadow: shadow2,
            children: children2,
            is_static: is_static2,
            ..
        },
    ) = (a, b)
        && (transform, opacity, mask, shadow, is_static)
            == (transform2, opacity2, mask2, shadow2, is_static2)
    {
        if Shared::ptr_eq(children, children2) {
            return;
        }
        // Nothing is drawn under a clear group, before or after.
        if unit(*opacity).is_nan() || unit(*opacity) <= 0.0 {
            return;
        }
        let composited_otherwise =
            *opacity < 1.0 && (primitives(children) > 1) != (primitives(children2) > 1);
        let shadowed = shadow.as_ref().is_some_and(casts);
        if shadowed && children == children2 {
            // Built apart, but equal.
            return;
        }
        if shadowed || composited_otherwise {
            add(out, std::slice::from_ref(a), ts, clip, fonts);
            add(out, std::slice::from_ref(b), ts, clip, fonts);
            return;
        }
        let ts = ts.pre_concat(*transform);
        let clip = match mask {
            // A mask that draws nothing hides everything under it.
            Some(Mask::Shapes(m)) => Some(
                Bounds::intersect(clip.or(Some(EVERYWHERE)), bounds(m, ts, fonts, true))
                    .unwrap_or(NOWHERE),
            ),
            None => clip,
        };
        for (x, y) in children.iter().zip(children2.iter()) {
            diff(x, y, ts, clip, fonts, out);
        }
        let n = children.len().min(children2.len());
        add(out, &children[n..], ts, clip, fonts);
        add(out, &children2[n..], ts, clip, fonts);
        return;
    }
    if a == b {
        return;
    }
    add(out, std::slice::from_ref(a), ts, clip, fonts);
    add(out, std::slice::from_ref(b), ts, clip, fonts);
}

/// Adds the bound of `nodes` under `ts`, within `clip`, to `out`.
fn add(
    out: &mut Vec<Bounds>,
    nodes: &[Node],
    ts: Transform,
    clip: Option<Bounds>,
    fonts: &dyn Fonts,
) {
    let b = bounds(nodes, ts, fonts, true);
    out.extend(match clip {
        Some(c) => Bounds::intersect(b, Some(c)),
        None => b,
    });
}

/// Everywhere a window can be.
const EVERYWHERE: Bounds = Bounds {
    x0: -FAR as f32,
    y0: -FAR as f32,
    x1: FAR as f32,
    y1: FAR as f32,
};

/// Nowhere: intersects nothing.
const NOWHERE: Bounds = Bounds {
    x0: 1.0,
    y0: 1.0,
    x1: 0.0,
    y1: 0.0,
};

/// The pixels `a` and `b` merged cover beyond what they cover apart (less than 0 when they
/// overlap).
fn added(a: PixelRect, b: PixelRect) -> i64 {
    a.union(b).area() - a.area() - b.area()
}

/// Adds `r` to `rects`, merged with every rect it costs little to merge with.
fn insert(rects: &mut Vec<PixelRect>, mut r: PixelRect) {
    while let Some(i) = rects.iter().position(|&o| added(o, r) <= SLACK) {
        r = r.union(rects.swap_remove(i));
    }
    rects.push(r);
}

/// The two rects (`i < j`) whose merge adds the fewest pixels.
fn cheapest_pair(rects: &[PixelRect]) -> (usize, usize) {
    let mut best = (0, 1, i64::MAX);
    for i in 0..rects.len() {
        for j in i + 1..rects.len() {
            let cost = added(rects[i], rects[j]);
            if cost < best.2 {
                best = (i, j, cost);
            }
        }
    }
    (best.0, best.1)
}

/// The damage between the frames a live window shows: what it showed last (the list, the
/// target's size, the canvas transform, the fonts) against the next frame. Keep one per window.
#[derive(Default)]
pub struct DamageTracker {
    shown: Option<Shown>,
}

/// A frame as it was shown.
struct Shown {
    list: DisplayList,
    size: (u32, u32),
    base: Transform,
    /// The fonts' address, as the [`super::Cache`] tells them apart.
    fonts: usize,
}

impl DamageTracker {
    pub fn new() -> DamageTracker {
        DamageTracker::default()
    }

    /// What to redraw of a target `size` pixels, which shows the last frame passed here, to
    /// show `list` drawn under `base` with `fonts`:
    /// - [`Damage::Full`] for the first frame, and after the size, `base` or the fonts changed
    ///   (a window moved to a display of another scale, or resized) or a [`reset`](Self::reset);
    /// - [`Damage::Empty`] when nothing that shows in the target changed;
    /// - else [`Damage::Rects`] within the target.
    ///
    /// `list` is then taken as shown: draw it ([`super::render_region`]) before the next call.
    pub fn next(
        &mut self,
        list: &DisplayList,
        size: (u32, u32),
        base: Transform,
        fonts: &dyn Fonts,
    ) -> Damage {
        let id = fonts as *const dyn Fonts as *const () as usize;
        let d = match &self.shown {
            Some(s) if s.size == size && s.base == base && s.fonts == id => {
                let (w, h) = (size.0.min(FAR as u32) as i32, size.1.min(FAR as u32) as i32);
                within(&s.list, list, base, fonts, (0, 0, w, h))
            }
            _ => Damage::Full,
        };
        self.shown = Some(Shown {
            list: list.clone(),
            size,
            base,
            fonts: id,
        });
        d
    }

    /// The target's pixels were lost (a window shown again, a buffer made anew): the next frame
    /// is drawn whole.
    pub fn reset(&mut self) {
        self.shown = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::RGBA;
    use crate::display_list::{NodeId, Paint, Shadow};
    use crate::fonts::BundledFonts;
    use crate::raster::{Cache, render};
    use crate::renderer::{RenderOptions, Renderer};
    use crate::theme::CatTheme;
    use catav_core::behavior::behavior_catalog::BehaviorCatalog;
    use catav_core::behavior::cat_brain::BrainConfig;
    use catav_core::behavior::module::ModuleID;
    use catav_core::behavior::senses::local_time::LocalTime;
    use catav_core::geom::{Rect, Vector};
    use catav_core::input::key_event::{KeyEvent, KeyEventKind};
    use catav_core::keyboard::demo_keys::DemoKeys;
    use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
    use catav_core::modules::christmas::christmas_module::ChristmasModule;
    use catav_core::modules::new_year::new_year_module::NewYearModule;
    use catav_core::session::CatSession;
    use tiny_skia::{PathBuilder, Pixmap};

    const DESKTOP: RenderOptions = RenderOptions {
        on_screen: true,
        text: true,
        core_animation: false,
    };

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Node {
        let path = PathBuilder::from_rect(tiny_skia::Rect::from_xywh(x, y, w, h).unwrap());
        Node::shape(
            NodeId::new("r"),
            path,
            Some(Paint::Solid(RGBA::gray(0.2, 1.0))),
            None,
        )
    }

    fn list(children: Vec<Node>) -> DisplayList {
        DisplayList {
            root: Node::group(NodeId::new("root"), children),
        }
    }

    fn rects(d: Damage) -> Vec<PixelRect> {
        match d {
            Damage::Rects(r) => r,
            other => panic!("{other:?}"),
        }
    }

    /// The pixels `d` covers.
    fn covers(d: &[PixelRect], x: i32, y: i32) -> bool {
        d.iter()
            .any(|r| (r.x0..r.x1).contains(&x) && (r.y0..r.y1).contains(&y))
    }

    #[test]
    fn a_moved_shape_damages_where_it_was_and_is_and_nothing_else() {
        let fonts = BundledFonts::load();
        let still = rect(100.0, 100.0, 10.0, 10.0);
        let a = list(vec![rect(0.0, 0.0, 10.0, 10.0), still.clone()]);
        let b = list(vec![rect(30.0, 0.0, 10.0, 10.0), still]);
        let d = rects(damage(&a, &b, Transform::identity(), &fonts));
        assert!(covers(&d, 5, 5) && covers(&d, 35, 5), "{d:?}");
        assert!(!covers(&d, 105, 105), "{d:?}");
        // Bound (0, 0)–(40, 10), a pixel for antialiasing and the padding: one rect.
        assert_eq!(d, vec![PixelRect::new(-3, -3, 43, 13)]);
    }

    #[test]
    fn far_apart_changes_stay_apart_and_close_ones_merge() {
        let fonts = BundledFonts::load();
        let a = list(vec![rect(0.0, 0.0, 4.0, 4.0), rect(300.0, 300.0, 4.0, 4.0)]);
        let b = list(vec![rect(1.0, 0.0, 4.0, 4.0), rect(301.0, 300.0, 4.0, 4.0)]);
        let d = rects(damage(&a, &b, Transform::identity(), &fonts));
        assert_eq!(d.len(), 2, "{d:?}");
        // Twenty changes scattered over a window: at most `MAX_RECTS` rects, all of them covered.
        let scattered = |dx: f32| {
            list(
                (0..20)
                    .map(|i| rect((i * 97 % 600) as f32 + dx, (i * 61 % 500) as f32, 3.0, 3.0))
                    .collect(),
            )
        };
        let d = rects(damage(
            &scattered(0.0),
            &scattered(1.0),
            Transform::identity(),
            &fonts,
        ));
        assert!(d.len() <= MAX_RECTS, "{d:?}");
        for i in 0..20 {
            assert!(covers(&d, i * 97 % 600 + 2, i * 61 % 500 + 1), "{i}: {d:?}");
        }
    }

    #[test]
    fn a_list_grown_or_shrunk_damages_the_children_it_gained_or_lost() {
        let fonts = BundledFonts::load();
        let a = list(vec![rect(0.0, 0.0, 10.0, 10.0)]);
        let b = list(vec![
            rect(0.0, 0.0, 10.0, 10.0),
            rect(50.0, 50.0, 10.0, 10.0),
        ]);
        let d = rects(damage(&a, &b, Transform::identity(), &fonts));
        assert!(covers(&d, 55, 55) && !covers(&d, 5, 5), "{d:?}");
        let d = rects(damage(&b, &a, Transform::identity(), &fonts));
        assert!(covers(&d, 55, 55) && !covers(&d, 5, 5), "{d:?}");
    }

    #[test]
    fn a_change_under_a_mask_damages_only_within_it() {
        let fonts = BundledFonts::load();
        let masked = |color: f64| {
            let wide = Node::shape(
                NodeId::new("wide"),
                PathBuilder::from_rect(tiny_skia::Rect::from_xywh(0.0, 0.0, 400.0, 400.0).unwrap()),
                Some(Paint::Solid(RGBA::gray(color, 1.0))),
                None,
            );
            list(vec![Node::group(NodeId::new("g"), vec![wide]).with_mask(
                Mask::Shapes(vec![rect(10.0, 10.0, 20.0, 20.0)].into()),
            )])
        };
        let d = rects(damage(
            &masked(0.1),
            &masked(0.9),
            Transform::identity(),
            &fonts,
        ));
        assert_eq!(d, vec![PixelRect::new(7, 7, 33, 33)]);
    }

    #[test]
    fn a_change_in_a_shadowed_group_damages_its_shadow_too() {
        let fonts = BundledFonts::load();
        let shadowed = |x: f32| {
            let still = rect(100.0, 0.0, 10.0, 10.0);
            list(vec![
                Node::group(NodeId::new("g"), vec![rect(x, 0.0, 10.0, 10.0), still]).with_shadow(
                    Shadow {
                        color: RGBA::gray(0.0, 1.0),
                        opacity: 0.5,
                        radius: 4.0,
                        offset: Vector::new(0.0, 6.0),
                        path: None,
                    },
                ),
            ])
        };
        let d = rects(damage(
            &shadowed(0.0),
            &shadowed(1.0),
            Transform::identity(),
            &fonts,
        ));
        // The whole group, the part that didn't move too (its content's layer moves with the
        // rest), grown by the blur's reach (σ 2 px: 4 px) and the offset (6 pt in base space:
        // 3 px), then the antialiased pixel and the padding.
        assert_eq!(d, vec![PixelRect::new(-10, -10, 120, 20)]);
    }

    #[test]
    fn the_same_list_or_an_equal_one_is_no_damage() {
        let fonts = BundledFonts::load();
        let a = list(vec![rect(0.0, 0.0, 10.0, 10.0)]);
        let b = list(vec![rect(0.0, 0.0, 10.0, 10.0)]);
        assert_eq!(damage(&a, &a, Transform::identity(), &fonts), Damage::Empty);
        assert_eq!(damage(&a, &b, Transform::identity(), &fonts), Damage::Empty);
    }

    /// `node` with every static group made plain: drawn in place, not clipped to the bitmap
    /// [`bounds`] sizes.
    fn unstatic(node: &Node) -> Node {
        match node {
            Node::Group {
                id,
                transform,
                opacity,
                mask,
                shadow,
                children,
                ..
            } => Node::Group {
                id: *id,
                transform: *transform,
                opacity: *opacity,
                mask: mask.as_ref().map(|Mask::Shapes(m)| {
                    Mask::Shapes(m.iter().map(unstatic).collect::<Vec<_>>().into())
                }),
                shadow: shadow.clone(),
                children: children.iter().map(unstatic).collect::<Vec<_>>().into(),
                is_static: false,
                animation: None,
            },
            other => other.clone(),
        }
    }

    /// Every node under `node` (masks' nodes too) with the transform it is drawn under.
    fn every_node<'a>(node: &'a Node, ts: Transform, out: &mut Vec<(&'a Node, Transform)>) {
        out.push((node, ts));
        if let Node::Group {
            transform,
            mask,
            children,
            ..
        } = node
        {
            let ts = ts.pre_concat(*transform);
            for c in children {
                every_node(c, ts, out);
            }
            if let Some(Mask::Shapes(m)) = mask {
                for n in m {
                    every_node(n, ts, out);
                }
            }
        }
    }

    /// Frames of the bench's scenes, as the desktop draws them at 125 % and 200 %.
    fn sample_frames() -> Vec<(String, DisplayList, (u32, u32), Transform)> {
        let catalog = BehaviorCatalog::standard();
        let fonts = std::sync::Arc::new(BundledFonts::load());
        let mut out = vec![];
        let mut christmas = BrainConfig::new();
        christmas.modules.set(ChristmasModule::WHEN, 2.0);
        christmas.modules.set_on(ModuleID::CHRISTMAS, true);
        let mut new_year = BrainConfig::new();
        new_year.set_sleep_delay(900.0);
        new_year.modules.set(NewYearModule::WHEN, 2.0);
        new_year.modules.set(NewYearModule::LIGHT_MODE, 5.0);
        new_year.modules.set_on(ModuleID::NEW_YEAR, true);
        let scenes = [
            ("idle", BrainConfig::new(), false, vec![2.0]),
            ("typing", BrainConfig::new(), true, vec![1.3, 2.6]),
            ("christmas", christmas, false, vec![2.0, 6.0]),
            ("newYear", new_year, false, vec![1.0, 4.0]),
        ];
        for scale in [1.25, 2.0] {
            let bounds = Rect::new(0.0, 0.0, 240.0, 206.4);
            let (w, h) = ((240.0 * scale) as u32, (206.4 * scale) as u32);
            let s = (scale * 240.0 / 200.0) as f32;
            let base = Transform::from_row(s, 0.0, 0.0, s, 0.0, -(206.4 * scale % 1.0) as f32);
            for (name, config, typing, times) in &scenes {
                let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
                let mut session =
                    CatSession::new(geometry.clone(), config.clone(), None, catalog.clone());
                if *name == "newYear" {
                    session.receive(&LocalTime::new(12, 31, 86400.0 - 2.0, false));
                }
                let mut renderer = Renderer::new(CatTheme::INK, geometry, &catalog);
                renderer.set_fonts(fonts.clone());
                renderer.layout(bounds, scale);
                // A key every 0.125 s from 0.5 s on, each held 0.07 s.
                let mut keys = vec![];
                if *typing {
                    for (i, ch) in "the quick brown fox jumps".chars().enumerate() {
                        let Some(code) = DemoKeys::code(ch) else {
                            continue;
                        };
                        let at = 0.5 + i as f64 * 0.125;
                        let key = |kind| KeyEvent {
                            characters: ch.to_string(),
                            ..KeyEvent::new(kind, code, 0.0)
                        };
                        keys.push((at, key(KeyEventKind::Down)));
                        keys.push((at + 0.07, key(KeyEventKind::Up)));
                    }
                }
                keys.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut keys = keys.into_iter().peekable();
                let mut t = 0.0;
                for &at in times {
                    while t < at {
                        t += 0.05;
                        while let Some((_, e)) = keys.next_if(|(k, _)| *k <= t) {
                            session.handle(e);
                        }
                        let frame = session.step_to(t);
                        renderer.apply(&frame, &session, DESKTOP);
                    }
                    let list = renderer.display_list().clone();
                    out.push((format!("{name} at {at} s, {scale}"), list, (w, h), base));
                }
            }
        }
        out
    }

    /// The bound damage takes of a node holds every pixel the node draws, drawn alone (statics
    /// drawn in place, so nothing clips it): every shape, text run, shadowed and masked group of
    /// frames of the bench's scenes, masks' nodes included. A plain group's bound is its
    /// children's, and its opacity only takes away.
    #[test]
    fn bounds_hold_everything_each_node_draws() {
        let fonts = BundledFonts::load();
        let mut cache = Cache::new();
        let mut checked = 0;
        for (name, list, (w, h), base) in sample_frames() {
            let mut nodes = vec![];
            every_node(&list.root, base, &mut nodes);
            let mut target = Pixmap::new(w, h).unwrap();
            let clear = vec![0u8; target.data().len()];
            for (node, ts) in nodes {
                let own = match node {
                    Node::Group { mask, shadow, .. } => {
                        mask.is_some() || shadow.as_ref().is_some_and(casts)
                    }
                    _ => true,
                };
                let px = bounds(std::slice::from_ref(node), ts, &fonts, true).map(Bounds::pixels);
                let whole = px.is_some_and(|r| {
                    r.x0 <= 0 && r.y0 <= 0 && r.x1 >= w as i32 && r.y1 >= h as i32
                });
                if !own || whole {
                    continue;
                }
                let alone = DisplayList {
                    root: Node::group(NodeId::new("alone"), vec![unstatic(node)])
                        .with_transform(ts),
                };
                target.data_mut().fill(0);
                render(
                    &alone,
                    &mut target,
                    Transform::identity(),
                    &fonts,
                    &mut cache,
                );
                // What is left once the bound is cleared must be nothing.
                if let Some(r) = px {
                    super::super::clear(&mut target, r);
                }
                checked += 1;
                if target.data() == clear.as_slice() {
                    continue;
                }
                let i = target.pixels().iter().position(|p| p.alpha() > 0).unwrap();
                let (x, y) = (i as u32 % w, i as u32 / w);
                panic!(
                    "{name}: {:?} draws at ({x}, {y}) outside its bound {px:?}",
                    node.id()
                );
            }
        }
        assert!(checked > 2000, "{checked} nodes");
    }
}
