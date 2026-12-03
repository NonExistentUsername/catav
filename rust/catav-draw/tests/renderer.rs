//! `CatKitTests/RendererTests.swift`: the renderer builds every key, its snapshots aren't blank,
//! a burst of keys lights them all, and a theme change recolors the fur. Snapshots are the
//! renderer's display list rasterized as `CatView.snapshot(scale: 2)` does, at the tests' 200 ×
//! 172 pt.
//!
//! Also: ISO and JIS keyboards draw every cap (Review Focus 3), and every standard prop has art.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::geom::Rect;
use catav_core::input::key_event::{KeyEvent, KeyEventKind};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_core::math::{max, min};
use catav_core::session::CatSession;
use catav_draw::display_list::{Node, NodeId};
use catav_draw::fonts::NoText;
use catav_draw::raster::{self, Cache};
use catav_draw::render::cat_renderer::CatRenderer;
use catav_draw::render::prop_layers::PropArtRegistry;
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::{CatTheme, FurColor};
use std::collections::BTreeSet;
use std::sync::Arc;
use tiny_skia::{Pixmap, Transform};

const PARITY: RenderOptions = RenderOptions {
    on_screen: false,
    text: false,
    core_animation: false,
};

fn geometry() -> KeyboardGeometry {
    KeyboardGeometry::make(PhysicalLayout::Ansi)
}

/// `CatView(geometry:theme:config:clock: .manual)` at 200 × 172, laid out: a session and the
/// renderer it drives.
struct View {
    session: CatSession,
    renderer: Renderer,
}

impl View {
    fn new(theme: CatTheme) -> View {
        let catalog = BehaviorCatalog::standard();
        let mut renderer = Renderer::new(theme, geometry(), &catalog);
        renderer.layout(Rect::new(0.0, 0.0, 200.0, 172.0), 2.0);
        View {
            session: CatSession::new(geometry(), BrainConfig::default(), None, catalog),
            renderer,
        }
    }

    /// `advance(by:fps:)`: every step drawn. One step at a time, each applied right after it ran
    /// (`apply` reads the session's clock and pop-ups live).
    fn advance(&mut self, by: f64, fps: f64) {
        let mut remaining = by;
        while remaining > 1e-9 {
            let d = min(1.0 / fps, remaining);
            for frame in self.session.advance(d, fps) {
                self.renderer.apply(&frame, &self.session, PARITY);
            }
            remaining -= d;
        }
    }

    /// `snapshot(scale: 2)`: 400 × 344 px, the canvas at 2 px per unit.
    fn snapshot(&mut self) -> Pixmap {
        self.renderer.layout(Rect::new(0.0, 0.0, 200.0, 172.0), 2.0);
        let mut image = Pixmap::new(400, 344).unwrap();
        raster::render(
            self.renderer.display_list(),
            &mut image,
            Transform::from_scale(2.0, 2.0),
            &NoText,
            &mut Cache::new(),
        );
        image
    }
}

/// Fraction of pixels whose RGB is within `tol` of `hex`, and the opaque fraction (alpha > 250).
fn stats(image: &Pixmap, hex: u32, tol: i32) -> (f64, f64) {
    let (r0, g0, b0) = (
        ((hex >> 16) & 0xFF) as i32,
        ((hex >> 8) & 0xFF) as i32,
        (hex & 0xFF) as i32,
    );
    let (mut near, mut opaque) = (0, 0);
    for px in image.data().chunks(4) {
        if px[3] <= 250 {
            continue;
        }
        opaque += 1;
        if (px[0] as i32 - r0).abs() <= tol
            && (px[1] as i32 - g0).abs() <= tol
            && (px[2] as i32 - b0).abs() <= tol
        {
            near += 1;
        }
    }
    let total = (image.width() * image.height()) as f64;
    (near as f64 / total, opaque as f64 / total)
}

#[test]
fn renderer_builds_all_key_layers() {
    let r = CatRenderer::new(
        geometry(),
        CatTheme::INK,
        CatLayout::standard(),
        &BehaviorCatalog::standard(),
        PropArtRegistry::standard(),
    );
    assert_eq!(r.key_layer_count(), geometry().keys.len());
}

#[test]
fn snapshot_is_not_blank() {
    let mut v = View::new(CatTheme::INK);
    v.advance(0.5, 60.0);
    let (near, opaque) = stats(&v.snapshot(), 0x1F1F22, 6);
    assert!(opaque > 0.05, "opaque {opaque}");
    assert!(near > 0.01, "near {near}");
}

#[test]
fn burst_of_keys_all_light_up() {
    let mut v = View::new(CatTheme::INK);
    v.advance(0.3, 120.0);
    let codes = [
        KeyCode::H,
        KeyCode::E,
        KeyCode::L,
        KeyCode::O,
        KeyCode::W,
        KeyCode::R,
        KeyCode::D,
        KeyCode::A,
        KeyCode::S,
        KeyCode::K,
    ];
    let mut seen = BTreeSet::new();
    for code in codes {
        let mut e = KeyEvent::new(KeyEventKind::Down, code, 0.0);
        e.characters = "x".into();
        v.session.handle(e);
        for _ in 0..2 {
            v.advance(1.0 / 120.0, 120.0);
            seen.extend(v.renderer.cat().down_keys().iter().copied());
        }
    }
    for _ in 0..30 {
        v.advance(1.0 / 120.0, 120.0);
        seen.extend(v.renderer.cat().down_keys().iter().copied());
    }
    assert!(seen.is_superset(&codes.into_iter().collect()), "{seen:?}");
}

#[test]
fn theme_change_recolors_fur_in_the_snapshot() {
    let mut ink = View::new(CatTheme::INK);
    ink.advance(0.5, 60.0);
    let ink_dark = stats(&ink.snapshot(), 0x1F1F22, 6).0;
    let mut v = View::new(CatTheme::INK);
    v.renderer.set_theme(CatTheme {
        fur: FurColor::Ginger,
        ..CatTheme::INK
    });
    v.advance(0.5, 60.0);
    let img = v.snapshot();
    // The keyboard lip is near-black in both; the fur itself must no longer be ink.
    assert!(stats(&img, 0x1F1F22, 6).0 < ink_dark * 0.35);
    assert!(stats(&img, 0xE39A5E, 10).0 > 0.01);
}

/// The keycap shapes in a display list: `NodeId("key", i)` shapes (a cap's shape, possibly
/// wrapped in a group carrying its shadow or press offset), by index, with their path's bounds.
fn caps(node: &Node, out: &mut Vec<(u32, tiny_skia::Rect)>) {
    match node {
        Node::Group { children, .. } => {
            for c in children {
                caps(c, out);
            }
        }
        Node::Shape { id, path, .. } => {
            if id.0 == "key" {
                out.push((id.1, path.bounds()));
            }
        }
        Node::Text(_) => {}
    }
}

/// Review Focus 3: ISO and JIS keyboards, which catsnap can't show, draw one cap per key where
/// the geometry puts it, none overlapping, and render without a panic.
#[test]
fn iso_and_jis_draw_every_cap() {
    let layout = CatLayout::standard();
    for physical in [
        PhysicalLayout::Iso,
        PhysicalLayout::Jis,
        PhysicalLayout::Ansi,
    ] {
        let g = KeyboardGeometry::make(physical);
        let codes: BTreeSet<KeyCode> = g.keys.iter().map(|k| k.code).collect();
        assert_eq!(codes.len(), g.keys.len(), "{physical:?}: a code repeats");
        let catalog = BehaviorCatalog::standard();
        let mut session = CatSession::new(g.clone(), BrainConfig::default(), None, catalog.clone());
        let mut r = Renderer::new(CatTheme::INK, g.clone(), &catalog);
        r.layout(Rect::new(0.0, 0.0, 240.0, 206.4), 2.0);
        for _ in 0..15 {
            for frame in session.advance(1.0 / 30.0, 30.0) {
                r.apply(&frame, &session, PARITY);
            }
        }
        let mut found = Vec::new();
        caps(&r.display_list().root, &mut found);
        found.sort_by_key(|c| c.0);
        assert_eq!(found.len(), g.keys.len(), "{physical:?}: caps drawn");
        for (i, cap) in g.keys.iter().enumerate() {
            let want = layout.canvas_rect(cap.rect, &g).inset_by(0.55, 0.45);
            let (index, got) = found[i];
            assert_eq!(index, i as u32);
            let close = |a: f32, b: f64| (a as f64 - b).abs() < 1e-3;
            assert!(
                close(got.left(), want.min_x())
                    && close(got.top(), want.min_y())
                    && close(got.right(), want.max_x())
                    && close(got.bottom(), want.max_y()),
                "{physical:?}: cap {i} at {got:?}, want {want:?}"
            );
            for (j, other) in g.keys.iter().enumerate().skip(i + 1) {
                let o = layout.canvas_rect(other.rect, &g).inset_by(0.55, 0.45);
                let overlap_x = min(want.max_x(), o.max_x()) - max(want.min_x(), o.min_x());
                let overlap_y = min(want.max_y(), o.max_y()) - max(want.min_y(), o.min_y());
                assert!(
                    overlap_x <= 0.0 || overlap_y <= 0.0,
                    "{physical:?}: caps {i} and {j} overlap"
                );
            }
        }
        let mut image = Pixmap::new(480, 412).unwrap();
        raster::render(
            r.display_list(),
            &mut image,
            Transform::from_row(2.4, 0.0, 0.0, 2.4, 0.0, -0.8),
            &NoText,
            &mut Cache::new(),
        );
        assert!(image.data().chunks(4).any(|p| p[3] > 0));
    }
}

/// Every prop of the standard catalog has art registered (Tasks 7 and 8 add it).
#[test]
fn every_standard_prop_has_art() {
    let art = PropArtRegistry::standard();
    let catalog: Arc<BehaviorCatalog> = BehaviorCatalog::standard();
    let missing: Vec<_> = catalog
        .props()
        .iter()
        .map(|p| p.id())
        .filter(|id| !art.has(*id))
        .collect();
    assert!(missing.is_empty(), "no art for {missing:?}");
}

/// What a new renderer shows is `CatRenderer.init`'s picture: the resting pose already applied
/// (most previews snapshot their first frame before any `apply`).
#[test]
fn a_new_renderer_shows_the_resting_cat() {
    let make = || {
        CatRenderer::new(
            geometry(),
            CatTheme::INK,
            CatLayout::standard(),
            &BehaviorCatalog::standard(),
            PropArtRegistry::standard(),
        )
    };
    let fresh = make();
    let mut applied = make();
    applied.apply(&catav_core::animation::pose::Pose::sitting());
    let draw = |r: &CatRenderer| {
        let mut image = Pixmap::new(280, 240).unwrap();
        raster::render(
            r.display_list(),
            &mut image,
            Transform::from_row(1.4, 0.0, 0.0, 1.4, 0.0, -0.8),
            &NoText,
            &mut Cache::new(),
        );
        image
    };
    let (a, b) = (draw(&fresh), draw(&applied));
    assert!(a.data().chunks(4).filter(|p| p[3] > 0).count() > 10_000);
    assert_eq!(a.data(), b.data());
    assert!(support::find(&fresh.display_list().root, NodeId::new("headGroup")).is_some());
}

fn standard_renderer() -> CatRenderer {
    CatRenderer::new(
        geometry(),
        CatTheme::INK,
        CatLayout::standard(),
        &BehaviorCatalog::standard(),
        PropArtRegistry::standard(),
    )
}

/// The shadow of the group named `id`: `Some(has a path)`, `None` when it has no shadow.
fn shadow_path(r: &CatRenderer, id: NodeId) -> Option<bool> {
    match support::find(&r.display_list().root, id) {
        Some(Node::Group { shadow, .. }) => shadow.as_ref().map(|s| s.path.is_some()),
        _ => None,
    }
}

/// One code path, two pictures: on screen the ground shadows and a pressed key's glow cast from
/// their shadow paths; under `render(in:)` (the parity reference) from what they draw, so the
/// ground shadows, which draw nothing, cast nothing.
#[test]
fn shadows_use_their_paths_only_on_screen() {
    let mut r = standard_renderer();
    r.set_key(KeyCode::A, true);
    let a = geometry()
        .keys
        .iter()
        .position(|k| k.code == KeyCode::A)
        .unwrap() as u32;
    for (on_screen, with_path) in [(true, true), (false, false)] {
        r.set_options(RenderOptions {
            on_screen,
            text: true,
            core_animation: false,
        });
        for id in ["ambientShadow", "contactShadow"] {
            assert_eq!(shadow_path(&r, NodeId::new(id)), Some(with_path), "{id}");
        }
        assert_eq!(shadow_path(&r, NodeId::indexed("key", a)), Some(with_path));
    }
}

/// `render(in:)` ignores `zPosition`: the forelegs draw left then right. On screen Core Animation
/// sorts them by depth (the paw's y), so a nearer (lower) paw draws on top.
#[test]
fn forelegs_follow_z_position_only_on_screen() {
    let mut r = standard_renderer();
    let mut pose = catav_core::animation::pose::Pose::sitting();
    pose.paw_l.target.y += 10.0;
    r.apply(&pose);
    let order =
        |r: &CatRenderer| match support::find(&r.display_list().root, NodeId::new("armsGroup")) {
            Some(Node::Group { children, .. }) => {
                children.iter().map(|c| c.id().1).collect::<Vec<_>>()
            }
            _ => panic!("no arms"),
        };
    assert_eq!(order(&r), vec![0, 1]);
    r.set_options(RenderOptions {
        on_screen: true,
        text: true,
        core_animation: false,
    });
    assert_eq!(order(&r), vec![1, 0]);
}

/// Night dims in steps of 1/32, and the eyes' glow follows it up to `NightEyesModule.dim`.
#[test]
fn night_dims_in_steps_of_a_32nd() {
    let mut r = standard_renderer();
    let repaints = r.legend_repaints();
    r.set_night(0.3);
    assert_eq!(r.night_amount(), 10.0 / 32.0);
    assert!((r.eye_glow_opacity() as f64 - (10.0 / 32.0) / 0.55).abs() < 1e-6);
    assert_eq!(r.legend_repaints(), repaints + 1);
    // Within the same step: nothing is recolored.
    r.set_night(0.31);
    assert_eq!(r.legend_repaints(), repaints + 1);
    r.set_night(0.9);
    assert_eq!(r.night_amount(), 29.0 / 32.0);
    assert_eq!(r.eye_glow_opacity(), 1.0);
    r.set_night(0.0);
    assert_eq!(r.eye_glow_opacity(), 0.0);
}
