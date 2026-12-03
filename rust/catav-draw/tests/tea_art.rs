//! The drawing half of `CatKitTests/TeaTests.swift` (line 98, `TeaMotionTests.steamDrifts`):
//! the resting mug's steam moves with the clock. Swift reads `TeaMugDrawing.wisps`; here the
//! art's output is read, the first wisp by name. The rest of `TeaTests` is the snack's logic,
//! in `catav-core/tests/tea.rs`.

mod support;

use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::{PropID, PropState};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_draw::display_list::{Node, NodeId};
use catav_draw::props::popcorn::tea_mug::TeaMugDrawing;
use catav_draw::render::prop_layers::{PropArt, PropOutput};
use catav_draw::scene::{PropAnchor, PropScene};
use catav_draw::theme::CatTheme;

fn apply(d: &mut TeaMugDrawing, clock: f64) -> PropOutput {
    let scene = PropScene::new(
        &CatLayout::standard(),
        &KeyboardGeometry::make(PhysicalLayout::Ansi),
    );
    let pose = PropPose {
        clock,
        ..PropPose::new(PropID::TEA_MUG, 1.0, 1.0, 0.0)
    };
    d.draw(
        &PropState::new(PropID::TEA_MUG, 1.0),
        &pose,
        &scene,
        &CatTheme::INK,
        clock,
    )
}

/// The resting mug's first wisp (`d.wisps.first?.path`).
fn first_wisp(out: &PropOutput) -> Option<tiny_skia::Path> {
    let (_, rest) = out.nodes.iter().find(|(a, _)| *a == PropAnchor::Scene)?;
    match support::find(rest, NodeId::indexed("teaWisp", 0))? {
        Node::Shape { path, .. } => Some((**path).clone()),
        Node::Group { children, .. } => children.iter().find_map(|c| match c {
            Node::Shape { path, .. } => Some((**path).clone()),
            _ => None,
        }),
        Node::Text(_) => None,
    }
}

#[test]
fn steam_drifts() {
    let mut d = TeaMugDrawing::new(&CatLayout::standard());
    let before = first_wisp(&apply(&mut d, 0.0));
    let after = first_wisp(&apply(&mut d, 1.3));
    assert!(before.is_some() && after != before);
}
