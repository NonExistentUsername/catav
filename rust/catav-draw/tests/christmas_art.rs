//! The drawing halves of `CatKitTests/ChristmasTests.swift` (lines 66–165): the Santa hat stacks
//! over headphones in the head's container whichever came first (`ChristmasTests`), snow falls,
//! the drift grows from the snow's first drawn frame, near flakes melt before the keyboard, and
//! the settled snow fades in with the other props (`ChristmasMotionTests`). The shake-off tests
//! in that range are brain tests, in `catav-core/tests/christmas.rs`.
//!
//! Swift reads the drawings' layers (`farFlakes.path`, `drift.path`, `parts`); here an art's
//! [`PropOutput`] is read: the nodes it drew this frame, by name.

mod support;

use catav_core::animation::layers::props_layer::PropPose;
use catav_core::animation::pose::Pose;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::props::{PropID, PropState};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_draw::color::RGBA;
use catav_draw::display_list::{Node, NodeId, Paint};
use catav_draw::path::ellipse_in;
use catav_draw::props::christmas::falling_snow::FallingSnowDrawing;
use catav_draw::props::christmas::settled_snow::SettledSnowDrawing;
use catav_draw::render::cat_renderer::CatRenderer;
use catav_draw::render::prop_layers::{PropArt, PropArtRegistry, PropOutput};
use catav_draw::scene::{PropAnchor, PropScene};
use catav_draw::theme::CatTheme;
use std::sync::Arc;
use tiny_skia::Path;

fn scene() -> PropScene {
    PropScene::new(
        &CatLayout::standard(),
        &KeyboardGeometry::make(PhysicalLayout::Ansi),
    )
}

/// `PropPose(id:fill:shown:drop:clock:)`.
fn pose(id: PropID, fill: f64, shown: f64, clock: f64) -> PropPose {
    PropPose {
        clock,
        ..PropPose::new(id, fill, shown, 0.0)
    }
}

/// `drawing.apply(pose)`: one drawn frame.
fn apply(art: &mut dyn PropArt, p: &PropPose) -> PropOutput {
    let state = PropState {
        id: p.id,
        fill: p.fill,
        variant: p.variant,
    };
    art.draw(&state, p, &scene(), &CatTheme::INK, p.clock)
}

/// The path of the shape named `name` in a drawing's output.
fn path_of(out: &PropOutput, name: &'static str) -> Option<Path> {
    out.nodes
        .iter()
        .find_map(|(_, n)| support::find(n, NodeId::new(name)))
        .and_then(|n| match n {
            Node::Shape { path, .. } => Some((**path).clone()),
            _ => None,
        })
}

/// A stand-in for the headphones' art (Task 8's), drawing one shape on the head: what is under
/// test is the order of the head's container, not the headphones' look.
struct Phones;

impl PropArt for Phones {
    fn draw(
        &mut self,
        _state: &PropState,
        _pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let cup = ellipse_in(catav_core::geom::Rect::new(70.0, 40.0, 8.0, 12.0)).unwrap();
        PropOutput {
            nodes: vec![(
                PropAnchor::Head,
                Node::shape(
                    NodeId::new("phones"),
                    cup,
                    Some(Paint::Solid(RGBA::hex(0x333333, 1.0))),
                    None,
                ),
            )],
            ..PropOutput::default()
        }
    }
}

fn renderer() -> CatRenderer {
    let mut art = PropArtRegistry::standard();
    art.register(
        PropID::HEADPHONES,
        Arc::new(|_: &PropScene| Box::new(Phones)),
    );
    CatRenderer::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        CatTheme::INK,
        CatLayout::standard(),
        &BehaviorCatalog::standard(),
        art,
    )
}

/// The names of what is drawn in the head's prop container, back to front.
fn head_props(r: &CatRenderer) -> Vec<NodeId> {
    match support::find(&r.display_list().root, NodeId::new("propsHead")) {
        Some(Node::Group { children, .. }) => children.iter().map(Node::id).collect(),
        _ => panic!("no propsHead"),
    }
}

fn index(order: &[NodeId], name: &'static str) -> usize {
    order
        .iter()
        .position(|id| *id == NodeId::new(name))
        .unwrap_or_else(|| panic!("{name} isn't drawn on the head: {order:?}"))
}

// Review Focus 5
#[test]
fn hat_draws_over_headphones() {
    let mut r = renderer();
    let mut p = Pose::sitting();
    p.props = vec![
        PropPose::new(PropID::HEADPHONES, 1.0, 1.0, 0.0),
        PropPose::new(PropID::SANTA_HAT, 1.0, 1.0, 0.0),
    ];
    r.apply(&p);
    let order = head_props(&r);
    assert!(index(&order, "santaHat") > index(&order, "phones"));
}

/// The common order: hat first, AirPods later.
#[test]
fn hat_stays_over_headphones_put_on_later() {
    let mut r = renderer();
    let mut p = Pose::sitting();
    p.props = vec![PropPose::new(PropID::SANTA_HAT, 1.0, 1.0, 0.0)];
    r.apply(&p);
    p.props = vec![
        PropPose::new(PropID::HEADPHONES, 1.0, 1.0, 0.0),
        PropPose::new(PropID::SANTA_HAT, 1.0, 1.0, 0.0),
    ];
    r.apply(&p);
    let order = head_props(&r);
    assert!(index(&order, "santaHat") > index(&order, "phones"));
}

#[test]
fn snow_falls() {
    let mut d = FallingSnowDrawing::new(&CatLayout::standard());
    let before = path_of(
        &apply(&mut d, &pose(PropID::FALLING_SNOW, 1.0, 1.0, 0.0)),
        "farFlakes",
    );
    let after = path_of(
        &apply(&mut d, &pose(PropID::FALLING_SNOW, 1.0, 1.0, 1.0)),
        "farFlakes",
    );
    assert!(before.is_some() && after != before);
}

#[test]
fn settled_snow_grows() {
    let mut d = SettledSnowDrawing::new(&CatLayout::standard());
    let height = |out: &PropOutput| {
        path_of(out, "drift")
            .and_then(|p| p.compute_tight_bounds())
            .map_or(0.0, |b| b.height())
    };
    apply(&mut d, &pose(PropID::SETTLED_SNOW, 0.2, 1.0, 0.0));
    let early = height(&apply(&mut d, &pose(PropID::SETTLED_SNOW, 0.2, 1.0, 120.0)));
    let full = height(&apply(
        &mut d,
        &pose(PropID::SETTLED_SNOW, 0.2, 1.0, 1200.0),
    ));
    assert!(early < full, "{early} < {full}");
}

/// They'd blink out on the bezel.
#[test]
fn near_flakes_never_reach_the_keyboard() {
    let mut d = FallingSnowDrawing::new(&CatLayout::standard());
    for k in 0..300 {
        let out = apply(
            &mut d,
            &pose(PropID::FALLING_SNOW, 1.0, 1.0, k as f64 * 0.37),
        );
        let bottom = path_of(&out, "nearFlakes")
            .and_then(|p| p.compute_tight_bounds())
            .map_or(0.0, |b| b.bottom());
        assert!(bottom < 108.6, "at {}: {bottom}", k as f64 * 0.37);
    }
}

#[test]
fn settled_snow_fades_in_with_the_others() {
    let mut d = SettledSnowDrawing::new(&CatLayout::standard());
    let out = apply(&mut d, &pose(PropID::SETTLED_SNOW, 0.5, 0.3, 0.0));
    assert_eq!(out.nodes.len(), 3);
    for (anchor, part) in &out.nodes {
        let Node::Group { opacity, .. } = part else {
            panic!("{anchor:?}: a part is a layer");
        };
        assert!((opacity - 0.3).abs() < 0.01, "{anchor:?}: {opacity}");
    }
}
