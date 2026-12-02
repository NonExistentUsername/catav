//! `CatKitTests/DuckTests.swift`'s renderer half (lines 22–64): ducking lowers the cat behind
//! the keyboard and cuts what's drawn over it at the keyboard's top edge, never the keyboard's
//! ground shadow, never the resting paws on a slight duck, and at the display's own scale.
//! `duckIsAClipChannel` is in `catav-core`. `fullDuckHidesTheSantaHat` maps the hat's highest
//! point through the transforms from the canvas down to the hat's node (`canvas.convert(_:from:)`).

mod support;

use catav_core::animation::layers::props_layer::PropPose;
use catav_core::animation::pose::Pose;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::props::PropID;
use catav_core::geom::Rect;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_draw::display_list::{DisplayList, Node, NodeId};
use catav_draw::fonts::NoText;
use catav_draw::raster::{self, Cache};
use catav_draw::render::cat_renderer::CatRenderer;
use catav_draw::render::prop_layers::PropArtRegistry;
use catav_draw::theme::CatTheme;
use tiny_skia::{Pixmap, Transform};

fn renderer() -> CatRenderer {
    CatRenderer::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        CatTheme::INK,
        CatLayout::standard(),
        &BehaviorCatalog::standard(),
        PropArtRegistry::standard(),
    )
}

fn ducked(duck: f64) -> Pose {
    let mut pose = Pose::sitting();
    pose.duck = duck;
    pose
}

#[test]
fn duck_hides_the_cat_behind_the_keyboard() {
    let mut r = renderer();
    let fresh = r.head_position();
    assert_eq!(r.upper_mask(), None);
    r.apply(&ducked(1.0));
    // Canvas units, y down.
    assert!((r.head_position().y - fresh.y - CatRenderer::DUCK_DISTANCE).abs() < 0.01);
    let top = CatLayout::standard()
        .keyboard_base(&KeyboardGeometry::make(PhysicalLayout::Ansi))
        .min_y();
    assert!((r.upper_mask().map_or(0.0, |m| m.max_y()) - (top + 1.5)).abs() < 0.01);
    r.apply(&ducked(0.0));
    assert_eq!(r.upper_mask(), None);
    assert_eq!(r.head_position(), fresh);
}

#[test]
fn duck_keeps_the_keyboard_shadow() {
    let mut r = renderer();
    r.apply(&ducked(0.5));
    let chain = support::path_to(&r.display_list().root, NodeId::new("shadowGroup"))
        .expect("the ground shadows are drawn");
    // From the canvas down to the shadows, nothing masks them.
    let masked = chain
        .iter()
        .skip_while(|n| n.id() != NodeId::new("canvas"))
        .skip(1)
        .any(|n| matches!(n, Node::Group { mask: Some(_), .. }));
    assert!(!masked);
}

#[test]
fn a_slight_duck_doesnt_cut_the_resting_paws() {
    let mut r = renderer();
    r.apply(&ducked(0.002));
    let paw_bottom = CatLayout::standard().rest_paw_l.y + 5.0;
    assert!(r.upper_mask().map_or(0.0, |m| m.max_y()) > paw_bottom);
}

/// Swift checks the cut's `contentsScale` (4 px per unit for a 400-pt view at scale 2). Here the
/// cut is geometry in the display list, drawn at the target's own resolution: at 4 px per unit
/// the head ends at the cut in one pixel row, not in a smear upscaled from a coarser mask.
#[test]
fn cut_matches_the_display_scale() {
    let mut r = renderer();
    r.layout(Rect::new(0.0, 0.0, 400.0, 344.0), 2.0);
    // Far enough for the head to cross the cut (fully risen) at the canvas's center line.
    r.apply(&ducked(0.3));
    let cut = r.upper_mask().expect("cut while ducking").max_y();
    let upper = support::find(&r.display_list().root, NodeId::new("upper"))
        .expect("the upper half")
        .clone();
    let list = DisplayList {
        root: Node::group(NodeId::new("canvas"), vec![upper]),
    };
    let mut image = Pixmap::new(800, 688).unwrap();
    raster::render(
        &list,
        &mut image,
        Transform::from_scale(4.0, 4.0),
        &NoText,
        &mut Cache::new(),
    );
    let row = (cut * 4.0) as u32;
    assert_eq!(cut * 4.0, row as f64, "the cut lands on a pixel edge");
    let alpha = |y: u32| image.pixel(400, y).unwrap().alpha();
    assert!(
        alpha(row - 1) > 250,
        "fur above the cut: {}",
        alpha(row - 1)
    );
    assert_eq!(alpha(row), 0, "nothing below it");
}

#[test]
fn full_duck_hides_the_santa_hat() {
    let mut r = renderer();
    let mut pose = ducked(1.0);
    pose.props = vec![PropPose::new(PropID::SANTA_HAT, 1.0, 1.0, 0.0)];
    r.apply(&pose);
    let chain = support::path_to(&r.display_list().root, NodeId::new("santaHat"))
        .expect("the hat is drawn");
    // `canvasPoint(_:from: hat)`: the hat's own transform and every one above it, up to the
    // canvas.
    let to_canvas = chain
        .iter()
        .skip_while(|n| n.id() != NodeId::new("canvas"))
        .skip(1)
        .fold(Transform::identity(), |ts, n| match n {
            Node::Group { transform, .. } => ts.pre_concat(*transform),
            _ => ts,
        });
    // The cone's highest point.
    let mut tip = [tiny_skia::Point::from_xy(118.0, 8.0)];
    to_canvas.map_points(&mut tip);
    let cut = r.upper_mask().map_or(f64::INFINITY, |m| m.max_y());
    assert!(
        tip[0].y as f64 > cut,
        "tip {} over the cut at {cut}",
        tip[0].y
    );
}
