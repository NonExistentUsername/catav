//! `layer_ops`: display lists diffed into the op stream a Core Animation executor applies. Each
//! frame's stream is decoded and applied to an `OpTree` (the reference executor), which must then
//! hold exactly the frame's list.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::geom::{Point, Rect, Vector};
use catav_core::input::key_event::{KeyEvent, KeyEventKind};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::christmas::christmas_module::ChristmasModule;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use catav_core::session::CatSession;
use catav_draw::color::RGBA;
use catav_draw::display_list::{
    Align, Animation, DisplayList, FontKind, Mask, Node, NodeId, Nodes, Paint, Shadow, Shared,
    Stroke, TextRun, Transform, make_translation,
};
#[cfg(target_os = "macos")]
use catav_draw::fonts::MacFonts;
use catav_draw::layer_ops::{
    DecodeError, FORMAT_VERSION, LayerDiff, LayerKind, Op, OpTree, decode,
};
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::CatTheme;
use std::collections::HashSet;
use std::sync::Arc;
use tiny_skia::{Path, PathSegment};

fn square(x: f64, y: f64, side: f64) -> Path {
    catav_draw::path::rect(Rect::new(x, y, side, side)).expect("a square")
}

fn ink(white: f64) -> Option<Paint> {
    Some(Paint::Solid(RGBA::white(white, 1.0)))
}

/// A filled square named `name`, at (`at`, `at`).
fn shape(name: &'static str, at: f64) -> Node {
    Node::shape(NodeId::new(name), square(at, at, 10.0), ink(0.2), None)
}

fn fade(name: &'static str) -> Node {
    let paint = Paint::linear(
        Point::new(0.5, 0.0),
        Point::new(0.5, 1.0),
        &[RGBA::white(1.0, 1.0), RGBA::white(0.0, 0.0)],
        None,
        Rect::new(0.0, 0.0, 20.0, 20.0),
    );
    Node::shape(NodeId::new(name), square(0.0, 0.0, 20.0), Some(paint), None)
}

fn label(text: &str) -> Node {
    Node::Text(TextRun {
        id: NodeId::new("label"),
        text: text.to_string(),
        font: FontKind::Rounded,
        size: 12.0,
        weight: 0.3,
        color: RGBA::white(0.1, 1.0),
        frame: Rect::new(2.0, 3.0, 30.0, 14.0),
        align: Align::Center,
        upright: true,
    })
}

fn list(children: Vec<Node>) -> DisplayList {
    DisplayList {
        root: Node::group(NodeId::new("root"), children),
    }
}

/// Every layer kind and property: a moved, faded, shadowed and masked group, a dashed stroke, a
/// gradient and a text run.
fn sample() -> DisplayList {
    let head = Node::group(
        NodeId::new("head"),
        vec![shape("face", 5.0), shape("ear", 8.0)],
    )
    .with_transform(make_translation(3.0, 4.0))
    .with_opacity(0.5)
    .with_shadow(Shadow {
        color: RGBA::white(0.0, 1.0),
        opacity: 0.3,
        radius: 2.0,
        offset: Vector::new(0.0, 1.0),
        path: Some(square(0.0, 0.0, 5.0).into()),
    })
    .with_mask(Mask::Shapes(vec![shape("face", 6.0)].into()));
    let whisker = Node::shape(
        NodeId::new("whisker"),
        square(1.0, 1.0, 4.0),
        None,
        Some(Stroke {
            width: 0.8,
            color: RGBA::white(0.2, 1.0),
            dash: Some(vec![1.0, 2.0]),
        }),
    );
    list(vec![head, whisker, fade("glow"), label("a")])
}

/// One frame: `list` diffed, decoded, applied to `tree`, and the tree checked against the list.
fn frame(diff: &mut LayerDiff, tree: &mut OpTree, list: &DisplayList) -> Vec<Op> {
    let mut bytes = vec![];
    diff.ops(list, &mut bytes);
    let ops = decode(&bytes).unwrap_or_else(|e| panic!("a well-formed stream: {e}"));
    tree.apply(&ops)
        .unwrap_or_else(|e| panic!("ops the tree takes: {e}"));
    tree.matches(list)
        .unwrap_or_else(|e| panic!("the tree holds the list: {e}"));
    ops
}

fn creates(ops: &[Op]) -> Vec<(u32, LayerKind)> {
    ops.iter()
        .filter_map(|op| match op {
            Op::Create { handle, kind } => Some((*handle, *kind)),
            _ => None,
        })
        .collect()
}

/// The handles the last `Children` op for `parent` lists.
fn children_of(ops: &[Op], parent: u32) -> Vec<u32> {
    ops.iter()
        .rev()
        .find_map(|op| match op {
            Op::Children { handle, children } if *handle == parent => Some(children.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no Children op for {parent}"))
}

fn segments(path: &Path) -> Vec<PathSegment> {
    path.segments().collect()
}

/// The Mac's reader refuses a frame with any NaN or infinity, so the writer must never emit one: a
/// debug build stops at the source (release builds have no check).
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "finite")]
fn a_non_finite_number_is_refused_at_the_writer() {
    let moved = Node::group(NodeId::new("moved"), vec![shape("face", 5.0)])
        .with_transform(make_translation(f64::NAN, 0.0));
    LayerDiff::new().ops(&list(vec![moved]), &mut vec![]);
}

#[test]
fn first_frame_creates_every_layer() {
    let mut bytes = vec![];
    LayerDiff::new().ops(&sample(), &mut bytes);
    assert_eq!(bytes[0], FORMAT_VERSION);

    let ops = frame(&mut LayerDiff::new(), &mut OpTree::new(), &sample());
    assert_eq!(ops.last(), Some(&Op::EndFrame));
    // root, head, face, ear, the mask's container and its face, whisker, glow, label: in order,
    // handles from 1.
    let made = creates(&ops);
    let kinds: Vec<LayerKind> = made.iter().map(|c| c.1).collect();
    use LayerKind::*;
    assert_eq!(
        kinds,
        [
            Group, Group, Shape, Shape, Group, Shape, Shape, Gradient, Text
        ]
    );
    let handles: Vec<u32> = made.iter().map(|c| c.0).collect();
    assert_eq!(handles, (1..=9).collect::<Vec<u32>>());
    assert_eq!(children_of(&ops, 0), [1]);
    assert_eq!(children_of(&ops, 1), [2, 7, 8, 9]);
    assert!(ops.contains(&Op::Mask {
        handle: 2,
        container: 5
    }));
}

#[test]
fn an_unchanged_list_yields_no_ops() {
    let mut diff = LayerDiff::new();
    frame(&mut diff, &mut OpTree::new(), &sample());
    let mut bytes = vec![7, 7, 7];
    diff.ops(&sample(), &mut bytes);
    assert!(bytes.is_empty());
    assert_eq!(decode(&bytes), Ok(vec![]));
}

#[test]
fn a_transform_change_is_one_op() {
    let cat = |dx| {
        Node::group(NodeId::new("cat"), vec![shape("face", 5.0), label("a")])
            .with_transform(make_translation(dx, 0.0))
    };
    let (mut diff, mut tree) = (LayerDiff::new(), OpTree::new());
    let first = frame(&mut diff, &mut tree, &list(vec![cat(0.0), fade("glow")]));
    let cat_handle = children_of(&first, 1)[0];

    let ops = frame(&mut diff, &mut tree, &list(vec![cat(2.5), fade("glow")]));
    assert_eq!(
        ops,
        [
            Op::Transform {
                handle: cat_handle,
                transform: make_translation(2.5, 0.0)
            },
            Op::EndFrame
        ]
    );
}

#[test]
fn repeated_ids_are_keyed_by_occurrence() {
    let flake = |x| Node::shape(NodeId::new("flake"), square(x, 0.0, 2.0), ink(1.0), None);
    let (mut diff, mut tree) = (LayerDiff::new(), OpTree::new());
    let first = frame(&mut diff, &mut tree, &list(vec![flake(0.0), flake(10.0)]));
    let [a, b] = children_of(&first, 1)[..] else {
        panic!("two flakes")
    };

    // The first flake goes. The survivor is now the first "flake" under its parent, so it is
    // (flake, 0): it keeps that key's handle and takes its path. Key (flake, 1) is gone, and its
    // handle with it.
    let ops = frame(&mut diff, &mut tree, &list(vec![flake(10.0)]));
    assert_eq!(
        ops,
        [
            Op::Path {
                handle: a,
                path: segments(&square(10.0, 0.0, 2.0))
            },
            Op::Remove { handle: b },
            Op::Children {
                handle: 1,
                children: vec![a]
            },
            Op::EndFrame
        ]
    );

    // A second flake again: a new handle, never a reused one.
    let ops = frame(&mut diff, &mut tree, &list(vec![flake(10.0), flake(20.0)]));
    let [(c, LayerKind::Shape)] = creates(&ops)[..] else {
        panic!("one new shape")
    };
    assert!(c > b);
    assert_eq!(children_of(&ops, 1), [a, c]);

    // A wrapper shares its child's id one level deeper: each keeps its own handle.
    let paw = |o, x| flake(x).with_opacity(o);
    let ops = frame(&mut diff, &mut tree, &list(vec![paw(0.5, 0.0)]));
    let [(wrapper, LayerKind::Group), (inner, LayerKind::Shape)] = creates(&ops)[..] else {
        panic!("a wrapper group and its shape")
    };
    assert_eq!(children_of(&ops, wrapper), [inner]);
    let ops = frame(&mut diff, &mut tree, &list(vec![paw(0.25, 4.0)]));
    assert_eq!(
        ops,
        [
            Op::Opacity {
                handle: wrapper,
                opacity: 0.25
            },
            Op::Path {
                handle: inner,
                path: segments(&square(4.0, 0.0, 2.0))
            },
            Op::EndFrame
        ]
    );
}

#[test]
fn a_kind_change_recreates_the_layer() {
    let solid = || Node::shape(NodeId::new("fill"), square(0.0, 0.0, 20.0), ink(0.5), None);
    let (mut diff, mut tree) = (LayerDiff::new(), OpTree::new());
    let first = frame(&mut diff, &mut tree, &list(vec![solid()]));
    let a = children_of(&first, 1)[0];

    // Solid → Linear: a CAShapeLayer becomes a CAGradientLayer.
    let ops = frame(&mut diff, &mut tree, &list(vec![fade("fill")]));
    let [(b, LayerKind::Gradient)] = creates(&ops)[..] else {
        panic!("one new gradient")
    };
    assert!(b > a);
    assert_eq!(ops[0], Op::Remove { handle: a });
    assert!(matches!(ops[2], Op::Gradient { handle, .. } if handle == b));
    assert_eq!(children_of(&ops, 1), [b]);
    assert_eq!(ops.len(), 5);

    // And back.
    let ops = frame(&mut diff, &mut tree, &list(vec![solid()]));
    let [(c, LayerKind::Shape)] = creates(&ops)[..] else {
        panic!("one new shape")
    };
    assert!(c > b);
    assert_eq!(ops[0], Op::Remove { handle: b });
    assert_eq!(children_of(&ops, 1), [c]);
}

/// The Zzz animation the Mac plays: from scale .7 to 1.15 moved by (9, -20), about the origin here.
fn zzz_animation(began: f64) -> Animation {
    Animation {
        began,
        duration: 2.6,
        transform_keys: vec![
            (0.0, Transform::from_row(0.7, 0.0, 0.0, 0.7, 0.0, 0.0)),
            (1.0, Transform::from_row(1.15, 0.0, 0.0, 1.15, 9.0, -20.0)),
        ],
        opacity_keys: vec![(0.0, 0.0), (0.25, 1.0), (1.0, 0.0)],
        ease_out: true,
    }
}

/// A Z as the Mac's renderer draws it: a group at its spawn pose, invisible but for its
/// animation.
fn zed(began: f64) -> Node {
    Node::group(NodeId::new("zzz"), vec![label("z")])
        .with_transform(Transform::from_row(0.7, 0.0, 0.0, 0.7, 0.0, 0.0))
        .with_opacity(0.0)
        .with_animation(zzz_animation(began))
}

/// An `Animate` op as the contract lays it out: `began` f64, duration f64, ease u8, n u32 ×
/// (key f32, a b c d tx ty f32), m u32 × (key f32, opacity f32).
fn animate_bytes(
    handle: u32,
    began: f64,
    duration: f64,
    ease: u8,
    transforms: &[(f32, [f32; 6])],
    opacities: &[(f32, f32)],
) -> Vec<u8> {
    let mut b = vec![13];
    b.extend(handle.to_le_bytes());
    b.extend(began.to_le_bytes());
    b.extend(duration.to_le_bytes());
    b.push(ease);
    b.extend((transforms.len() as u32).to_le_bytes());
    for (at, t) in transforms {
        b.extend(at.to_le_bytes());
        t.iter().for_each(|v| b.extend(v.to_le_bytes()));
    }
    b.extend((opacities.len() as u32).to_le_bytes());
    for (at, o) in opacities {
        b.extend(at.to_le_bytes());
        b.extend(o.to_le_bytes());
    }
    b
}

fn animates(ops: &[Op]) -> Vec<u32> {
    ops.iter()
        .filter_map(|op| match op {
            Op::Animate { handle, .. } => Some(*handle),
            _ => None,
        })
        .collect()
}

#[test]
fn animate_is_sent_once_per_z() {
    let (mut diff, mut tree) = (LayerDiff::new(), OpTree::new());
    let mut bytes = vec![];
    diff.ops(&list(vec![zed(5.0)]), &mut bytes);
    let ops = decode(&bytes).expect("a well-formed stream");
    tree.apply(&ops).expect("ops the tree takes");
    tree.matches(&list(vec![zed(5.0)]))
        .expect("the tree holds the list");
    // Created at its spawn pose with its animation, in the same stream.
    let [_, (z, LayerKind::Group), _] = creates(&ops)[..] else {
        panic!("the root, the Z, its text: {ops:?}")
    };
    assert_eq!(animates(&ops), [z]);
    // The differ's bytes are the contract's layout.
    let want = animate_bytes(
        z,
        5.0,
        2.6,
        1,
        &[
            (0.0, [0.7, 0.0, 0.0, 0.7, 0.0, 0.0]),
            (1.0, [1.15, 0.0, 0.0, 1.15, 9.0, -20.0]),
        ],
        &[(0.0, 0.0), (0.25, 1.0), (1.0, 0.0)],
    );
    let at = bytes
        .windows(5)
        .position(|w| w[0] == 13 && w[1..] == z.to_le_bytes())
        .expect("the Animate op's bytes");
    assert_eq!(bytes[at..at + want.len()], want[..]);
    let hand = decode(&[&[FORMAT_VERSION][..], &want, &[0, 0, 0, 0, 0]].concat())
        .expect("the hand-made op");
    assert!(ops.contains(&hand[0]));

    // The same Z next frame: nothing. A model value changed: that value alone.
    assert!(frame(&mut diff, &mut tree, &list(vec![zed(5.0)])).is_empty());
    let faded = zed(5.0).with_opacity(0.5);
    let ops = frame(&mut diff, &mut tree, &list(vec![faded]));
    assert_eq!(
        ops,
        [
            Op::Opacity {
                handle: z,
                opacity: 0.5
            },
            Op::EndFrame
        ]
    );
    // Another animation under the same key is a new layer: `Animate` goes only with `Create`.
    let ops = frame(&mut diff, &mut tree, &list(vec![zed(6.35)]));
    assert_eq!(
        ops[..2],
        [Op::Remove { handle: z + 1 }, Op::Remove { handle: z }]
    );
    let [(again, LayerKind::Group), _] = creates(&ops)[..] else {
        panic!("the Z and its text again: {ops:?}")
    };
    assert_eq!(animates(&ops), [again]);
    // And none: a new layer without one.
    let still = Node::group(NodeId::new("zzz"), vec![label("z")]).with_opacity(0.0);
    let ops = frame(&mut diff, &mut tree, &list(vec![still]));
    assert_eq!(creates(&ops).len(), 2);
    assert!(animates(&ops).is_empty());

    // A sleeping cat on the Mac, 10 s at 10 fps: every Z's group comes with its animation, in
    // the stream that creates it, starting on the frame's clock; nothing more is sent to it
    // but its `Remove`.
    let catalog = BehaviorCatalog::standard();
    let keyboard = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let mut session = CatSession::new(keyboard.clone(), BrainConfig::new(), None, catalog.clone());
    let mut renderer = Renderer::new(CatTheme::INK, keyboard, &catalog);
    renderer.layout(Rect::new(0.0, 0.0, 240.0, 240.0 * 172.0 / 200.0), 2.0);
    let skipped = session.skip(150.0).expect("a frame");
    renderer.apply(&skipped, &session, APP);
    let start = session.now();
    let (mut diff, mut tree) = (LayerDiff::new(), OpTree::new());
    let mut animated: HashSet<u32> = HashSet::new();
    let mut removed = 0;
    for i in 1..=100 {
        let t = start + f64::from(i) / 10.0;
        let step = session.step_to(t);
        renderer.apply(&step, &session, APP);
        let ops = frame(&mut diff, &mut tree, renderer.display_list());
        let created: HashSet<u32> = creates(&ops).iter().map(|c| c.0).collect();
        for op in &ops {
            let h = op.handle();
            if let Op::Animate { animation, .. } = op {
                assert!(
                    created.contains(&h),
                    "frame {i}: Animate without its Create"
                );
                assert!(animated.insert(h), "frame {i}: Animate sent twice to {h}");
                if i == 1 {
                    // The first stream makes the whole tree: a Z from before keeps its start.
                    assert!((0.0..2.6).contains(&(t - animation.began)), "frame {i}");
                } else {
                    assert_eq!(animation.began, t, "frame {i}");
                }
                assert_eq!((animation.duration, animation.ease_out), (2.6, true));
            } else if animated.contains(&h) && !created.contains(&h) {
                assert!(matches!(op, Op::Remove { .. }), "frame {i}: {op:?}");
                removed += 1;
            }
        }
    }
    assert!(animated.len() >= 7, "a Z every 1.35 s: {}", animated.len());
    assert!(removed >= animated.len() - 2, "each removed after 2.6 s");
}

#[test]
fn masks_are_keyed_apart_from_children() {
    // The child and the mask's shape share an id, as a volume layer's do.
    let body = |child: f64, mask: Option<f64>| {
        let g = Node::group(NodeId::new("body"), vec![shape("fur", child)]);
        match mask {
            Some(m) => g.with_mask(Mask::Shapes(vec![shape("fur", m)].into())),
            None => g,
        }
    };
    let (mut diff, mut tree) = (LayerDiff::new(), OpTree::new());
    let first = frame(&mut diff, &mut tree, &list(vec![body(0.0, Some(1.0))]));
    let g = children_of(&first, 1)[0];
    let fur = children_of(&first, g)[0];
    let Some(&Op::Mask { container, .. }) = first.iter().find(|op| matches!(op, Op::Mask { .. }))
    else {
        panic!("a mask")
    };
    let masked_fur = children_of(&first, container)[0];

    let ops = frame(&mut diff, &mut tree, &list(vec![body(0.0, Some(2.0))]));
    assert_eq!(
        ops,
        [
            Op::Path {
                handle: masked_fur,
                path: segments(&square(2.0, 2.0, 10.0))
            },
            Op::EndFrame
        ]
    );

    let ops = frame(&mut diff, &mut tree, &list(vec![body(3.0, Some(2.0))]));
    assert_eq!(
        ops,
        [
            Op::Path {
                handle: fur,
                path: segments(&square(3.0, 3.0, 10.0))
            },
            Op::EndFrame
        ]
    );

    // The mask goes, and comes back as new layers; the child is never touched.
    let ops = frame(&mut diff, &mut tree, &list(vec![body(3.0, None)]));
    assert_eq!(
        ops,
        [
            Op::Mask {
                handle: g,
                container: 0
            },
            Op::Remove { handle: masked_fur },
            Op::Remove { handle: container },
            Op::EndFrame
        ]
    );
    let ops = frame(&mut diff, &mut tree, &list(vec![body(3.0, Some(2.0))]));
    let made = creates(&ops);
    assert_eq!(made.len(), 2);
    assert!(made.iter().all(|c| c.0 > masked_fur));
    assert_eq!(
        ops[ops.len() - 2],
        Op::Mask {
            handle: g,
            container: made[0].0
        }
    );
    assert!(ops.iter().all(|op| op.handle() != fur));
}

#[test]
fn equal_subtrees_send_nothing() {
    let keyboard = |cap: f64| {
        Node::group(
            NodeId::new("keyboard"),
            vec![
                shape("key", 0.0),
                Node::shape(NodeId::new("key"), square(12.0, 0.0, 10.0), ink(cap), None),
                shape("key", 24.0),
            ],
        )
        .as_static()
    };
    let cat = |dy| {
        Node::group(
            NodeId::new("cat"),
            vec![shape("face", 5.0), shape("ear", 8.0)],
        )
        .with_transform(make_translation(0.0, dy))
    };
    let (mut diff, mut tree) = (LayerDiff::new(), OpTree::new());
    let first = frame(&mut diff, &mut tree, &list(vec![keyboard(0.2), cat(0.0)]));
    let [kb, cat_handle] = children_of(&first, 1)[..] else {
        panic!("keyboard and cat")
    };
    let keys = children_of(&first, kb);

    // The cat moves: its children are equal, and so is the keyboard.
    let ops = frame(&mut diff, &mut tree, &list(vec![keyboard(0.2), cat(1.0)]));
    assert_eq!(
        ops,
        [
            Op::Transform {
                handle: cat_handle,
                transform: make_translation(0.0, 1.0)
            },
            Op::EndFrame
        ]
    );

    // A static subtree is compared, not trusted: a pressed key cap still updates.
    let ops = frame(&mut diff, &mut tree, &list(vec![keyboard(0.9), cat(1.0)]));
    assert_eq!(
        ops,
        [
            Op::Fill {
                handle: keys[1],
                color: Some([0.9, 0.9, 0.9, 1.0])
            },
            Op::EndFrame
        ]
    );
}

/// A part shared between frames (`Shared`) compares by value, as a `Vec` does, and with itself by
/// pointer.
#[test]
fn shared_parts_compare_by_value() {
    let a: Nodes = Shared::new(vec![shape("face", 5.0), shape("ear", 8.0)]);
    let b: Nodes = Shared::new(vec![shape("face", 5.0), shape("ear", 8.0)]);
    assert!(a == b, "built apart, equal");
    assert!(!Shared::ptr_eq(&a, &b));
    let kept = a.clone();
    assert!(Shared::ptr_eq(&a, &kept) && a == kept);
    let moved: Nodes = Shared::new(vec![shape("face", 6.0), shape("ear", 8.0)]);
    assert!(a != moved);
    let path: Shared<Path> = square(0.0, 0.0, 10.0).into();
    assert!(path == Shared::new(square(0.0, 0.0, 10.0)));
    assert!(path != Shared::new(square(1.0, 0.0, 10.0)));
}

/// The renderer hands back what didn't change as the very part of the last frame: a resting
/// keyboard is the same list from frame to frame (so the differ skips it by pointer), and a
/// pressed key makes a new one.
#[test]
fn an_unchanged_part_is_the_last_frames() {
    let catalog = BehaviorCatalog::standard();
    let keyboard = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let mut session = CatSession::new(keyboard.clone(), BrainConfig::new(), None, catalog.clone());
    let mut renderer = Renderer::new(CatTheme::INK, keyboard, &catalog);
    renderer.layout(Rect::new(0.0, 0.0, 240.0, 240.0 * 172.0 / 200.0), 2.0);
    let keys = |renderer: &mut Renderer, session: &mut CatSession, t: f64| {
        let step = session.step_to(t);
        renderer.apply(&step, session, APP);
        match find(&renderer.display_list().root, NodeId::new("keyboard")) {
            Some(Node::Group { children, .. }) => children.clone(),
            _ => panic!("a keyboard group"),
        }
    };
    let first = keys(&mut renderer, &mut session, 1.0 / 30.0);
    let second = keys(&mut renderer, &mut session, 2.0 / 30.0);
    assert!(
        Shared::ptr_eq(&first, &second),
        "the resting keyboard is kept"
    );
    let code = DemoKeys::code('a').expect("a key for a");
    session.handle(KeyEvent {
        characters: "a".to_string(),
        ..KeyEvent::new(KeyEventKind::Down, code, 0.0)
    });
    let mut pressed = keys(&mut renderer, &mut session, 3.0 / 30.0);
    for i in 4..12 {
        pressed = keys(&mut renderer, &mut session, i as f64 / 30.0);
        if renderer.cat().down_keys().contains(&code) {
            break;
        }
    }
    assert!(
        renderer.cat().down_keys().contains(&code),
        "the key went down"
    );
    assert!(!Shared::ptr_eq(&second, &pressed) && second != pressed);
}

/// The first node named `id` in `node`'s tree.
fn find(node: &Node, id: NodeId) -> Option<&Node> {
    if node.id() == id {
        return Some(node);
    }
    match node {
        Node::Group { children, .. } => children.iter().find_map(|c| find(c, id)),
        _ => None,
    }
}

#[test]
fn text_ops_are_redacted_in_debug() {
    let secret = "hunter2";
    let ops = frame(
        &mut LayerDiff::new(),
        &mut OpTree::new(),
        &list(vec![label(secret)]),
    );
    let Some(Op::Text { text, .. }) = ops.iter().find(|op| matches!(op, Op::Text { .. })) else {
        panic!("a Text op")
    };
    assert_eq!(text.text, secret);
    let printed = format!("{ops:?}");
    assert!(printed.contains("<redacted>"), "{printed}");
    assert!(!printed.contains(secret));
}

#[test]
fn reset_recreates_everything() {
    let mut diff = LayerDiff::new();
    let first = frame(&mut diff, &mut OpTree::new(), &sample());
    diff.reset();

    // A new executor starts empty; the stream rebuilds it with new handles.
    let again = frame(&mut diff, &mut OpTree::new(), &sample());
    let (made, remade) = (creates(&first), creates(&again));
    assert_eq!(
        made.iter().map(|c| c.1).collect::<Vec<_>>(),
        remade.iter().map(|c| c.1).collect::<Vec<_>>()
    );
    let last = made.iter().map(|c| c.0).max().unwrap();
    assert!(remade.iter().all(|c| c.0 > last));
    assert!(!again.iter().any(|op| matches!(op, Op::Remove { .. })));
}

#[test]
fn linear_with_missing_locations_does_not_panic() {
    let paint = Paint::linear(
        Point::new(0.0, 0.0),
        Point::new(1.0, 0.0),
        &[
            RGBA::white(0.0, 1.0),
            RGBA::white(0.5, 1.0),
            RGBA::white(1.0, 1.0),
        ],
        Some(&[0.0, 0.25]),
        Rect::new(0.0, 0.0, 10.0, 10.0),
    );
    let Paint::Linear { stops, .. } = &paint else {
        panic!("a linear paint")
    };
    // The given locations are kept; the missing one is where `nil` locations would put it.
    let at: Vec<f32> = stops.iter().map(|s| s.0).collect();
    assert_eq!(at, [0.0, 0.25, 1.0]);

    let node = Node::shape(
        NodeId::new("fade"),
        square(0.0, 0.0, 10.0),
        Some(paint),
        None,
    );
    frame(&mut LayerDiff::new(), &mut OpTree::new(), &list(vec![node]));
}

#[test]
fn malformed_streams_are_refused() {
    let mut good = vec![];
    LayerDiff::new().ops(&sample(), &mut good);
    assert!(decode(&good).is_ok());

    assert_eq!(decode(&[2]), Err(DecodeError::Version(2)));
    assert_eq!(decode(&[FORMAT_VERSION]), Err(DecodeError::Truncated));
    assert_eq!(decode(&good[..good.len() - 1]), Err(DecodeError::Truncated));
    assert_eq!(
        decode(&[good.as_slice(), &[0]].concat()),
        Err(DecodeError::TrailingBytes)
    );
    assert_eq!(
        decode(&[FORMAT_VERSION, 99, 1, 0, 0, 0]),
        Err(DecodeError::UnknownOp(99))
    );
    assert_eq!(
        decode(&[FORMAT_VERSION, 1, 1, 0, 0, 0, 7]),
        Err(DecodeError::BadValue { op: 1, value: 7 })
    );
    let text = [&[FORMAT_VERSION, 12, 1, 0, 0, 0, 1, 0, 0, 0][..], &[0xff]].concat();
    assert_eq!(decode(&text), Err(DecodeError::NotUtf8));

    // `Animate`: a well-formed one, then each way to break it.
    let animate = |began: f64, duration: f64, ease: u8, keys: &[f32], opacities: &[(f32, f32)]| {
        let transforms: Vec<(f32, [f32; 6])> = keys
            .iter()
            .map(|&k| (k, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]))
            .collect();
        let op = animate_bytes(1, began, duration, ease, &transforms, opacities);
        decode(&[&[FORMAT_VERSION][..], &op, &[0, 0, 0, 0, 0]].concat())
    };
    let fade = [(0.0, 0.0), (0.25, 1.0), (1.0, 0.0)];
    assert!(animate(5.0, 2.6, 1, &[0.0, 1.0], &fade).is_ok());
    assert!(animate(-1.0, 0.5, 0, &[], &[]).is_ok());
    assert_eq!(
        animate(5.0, 2.6, 2, &[0.0, 1.0], &fade),
        Err(DecodeError::BadValue { op: 13, value: 2 })
    );
    let op = animate_bytes(1, 5.0, 2.6, 1, &[], &fade);
    let cut = [&[FORMAT_VERSION][..], &op[..op.len() - 3]].concat();
    assert_eq!(decode(&cut), Err(DecodeError::Truncated));
    let huge = [&[FORMAT_VERSION][..], &op[..22], &[0xff, 0xff, 0xff, 0xff]].concat();
    assert_eq!(decode(&huge), Err(DecodeError::Truncated));
    for (what, bad) in [
        ("a NaN start", animate(f64::NAN, 2.6, 1, &[0.0, 1.0], &fade)),
        (
            "an infinite start",
            animate(f64::INFINITY, 2.6, 1, &[], &fade),
        ),
        ("no duration", animate(5.0, 0.0, 1, &[0.0, 1.0], &fade)),
        ("a negative duration", animate(5.0, -2.6, 1, &[], &fade)),
        ("an endless one", animate(5.0, f64::INFINITY, 1, &[], &fade)),
        ("a key past 1", animate(5.0, 2.6, 1, &[0.0, 1.5], &fade)),
        ("a key before 0", animate(5.0, 2.6, 1, &[-0.5, 1.0], &fade)),
        ("keys going back", animate(5.0, 2.6, 1, &[0.5, 0.25], &fade)),
        ("a NaN key", animate(5.0, 2.6, 1, &[f32::NAN], &fade)),
        (
            "opacity keys going back",
            animate(5.0, 2.6, 1, &[], &[(0.5, 1.0), (0.0, 0.0)]),
        ),
    ] {
        assert_eq!(bad, Err(DecodeError::BadAnimation), "{what}");
    }

    let mut tree = OpTree::new();
    let group = Op::Create {
        handle: 1,
        kind: LayerKind::Group,
    };
    assert_eq!(tree.apply(std::slice::from_ref(&group)), Ok(()));
    assert_eq!(tree.apply(&[group]), Err(DecodeError::HandleInUse(1)));
    assert_eq!(
        tree.apply(&[Op::Remove { handle: 5 }]),
        Err(DecodeError::UnknownHandle(5))
    );
    assert_eq!(
        tree.apply(&[Op::Fill {
            handle: 1,
            color: None
        }]),
        Err(DecodeError::WrongKind { op: 8, handle: 1 })
    );
    assert_eq!(
        tree.apply(&[Op::Opacity {
            handle: 0,
            opacity: 0.5
        }]),
        Err(DecodeError::WrongKind { op: 6, handle: 0 })
    );
    // An animation is a group's: not a shape's, nor the canvas's.
    let Ok(ops) = animate(5.0, 2.6, 1, &[0.0, 1.0], &fade) else {
        panic!("a well-formed Animate")
    };
    let mut shapes = OpTree::new();
    let shape = Op::Create {
        handle: 1,
        kind: LayerKind::Shape,
    };
    assert_eq!(
        shapes.apply(&[shape, ops[0].clone()]),
        Err(DecodeError::WrongKind { op: 13, handle: 1 })
    );
    let Op::Animate { animation, .. } = &ops[0] else {
        panic!("an Animate")
    };
    let canvas = Op::Animate {
        handle: 0,
        animation: animation.clone(),
    };
    assert_eq!(
        tree.apply(&[canvas]),
        Err(DecodeError::WrongKind { op: 13, handle: 0 })
    );
    assert_eq!(tree.apply(&ops), Ok(()));
}

// The bench's scenes (`benches/render.rs`), in the Mac app's configuration at 240 pt.

const APP: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: true,
};

struct Scene {
    name: &'static str,
    fps: f64,
    config: BrainConfig,
    /// Seconds skipped (the last step drawn) before the frames.
    skip: f64,
    keys: Vec<(f64, KeyEvent)>,
    at_start: Option<LocalTime>,
}

impl Scene {
    fn new(name: &'static str) -> Scene {
        Scene {
            name,
            fps: 30.0,
            config: BrainConfig::new(),
            skip: 0.0,
            keys: vec![],
            at_start: None,
        }
    }
}

/// 8 keys a second, each held 0.07 s, cycling through a sentence.
fn typing_keys(seconds: f64) -> Vec<(f64, KeyEvent)> {
    let text: Vec<char> = "the quick brown fox jumps over the lazy dog "
        .chars()
        .collect();
    let mut out = vec![];
    let mut i = 0;
    let mut t = 0.5;
    while t < seconds {
        let ch = text[i % text.len()];
        if let Some(code) = DemoKeys::code(ch) {
            let key = |kind| KeyEvent {
                characters: ch.to_string(),
                ..KeyEvent::new(kind, code, 0.0)
            };
            out.push((t, key(KeyEventKind::Down)));
            out.push((t + 0.07, key(KeyEventKind::Up)));
        }
        i += 1;
        t += 0.125;
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

fn scenes(frames: usize) -> Vec<Scene> {
    let mut christmas = BrainConfig::new();
    christmas.modules.set(ChristmasModule::WHEN, 2.0);
    christmas.modules.set_on(ModuleID::CHRISTMAS, true);
    let mut new_year = BrainConfig::new();
    new_year.set_sleep_delay(900.0);
    new_year.modules.set(NewYearModule::WHEN, 2.0);
    new_year.modules.set(NewYearModule::LIGHT_MODE, 5.0);
    new_year.modules.set_on(ModuleID::NEW_YEAR, true);
    vec![
        Scene::new("idle"),
        Scene {
            fps: 60.0,
            keys: typing_keys(frames as f64 / 60.0),
            ..Scene::new("typing")
        },
        Scene {
            skip: 150.0,
            ..Scene::new("asleep")
        },
        Scene {
            config: christmas,
            ..Scene::new("christmas")
        },
        Scene {
            config: new_year,
            at_start: Some(LocalTime::new(12, 31, 86400.0 - 2.0, false)),
            ..Scene::new("newYear-waves")
        },
    ]
}

/// Stand-in for the Mac's fonts where there are none (Linux, Windows): each character a 0.6 em
/// advance, no glyph ink. The op stream doesn't depend on glyphs, only on the pop-ups' widths.
#[cfg(not(target_os = "macos"))]
struct StubFonts;

#[cfg(not(target_os = "macos"))]
impl catav_draw::raster::Fonts for StubFonts {
    fn glyph_paths(&self, _run: &TextRun) -> Vec<Path> {
        Vec::new()
    }

    fn line_width(&self, run: &TextRun) -> f32 {
        run.text.chars().count() as f32 * 0.6 * run.size
    }
}

fn test_fonts() -> Arc<dyn catav_draw::raster::Fonts + Send + Sync> {
    #[cfg(target_os = "macos")]
    return Arc::new(MacFonts::load().expect("SF and SF Rounded in /System/Library/Fonts"));
    #[cfg(not(target_os = "macos"))]
    return Arc::new(StubFonts);
}

#[test]
fn replaying_ops_reproduces_every_frame() {
    let frames = 300;
    let fonts = test_fonts();
    let catalog = BehaviorCatalog::standard();
    // Which ops the frames after the first sent, over all scenes.
    let mut sent = HashSet::new();
    for scene in scenes(frames) {
        let name = scene.name;
        let keyboard = KeyboardGeometry::make(PhysicalLayout::Ansi);
        let mut session = CatSession::new(
            keyboard.clone(),
            scene.config.clone(),
            None,
            catalog.clone(),
        );
        if let Some(lt) = &scene.at_start {
            session.receive(lt);
        }
        let mut renderer = Renderer::new(CatTheme::INK, keyboard, &catalog);
        renderer.set_fonts(fonts.clone());
        renderer.layout(Rect::new(0.0, 0.0, 240.0, 240.0 * 172.0 / 200.0), 2.0);
        let mut start = 0.0;
        if scene.skip > 0.0 {
            if let Some(f) = session.skip(scene.skip) {
                renderer.apply(&f, &session, APP);
            }
            start = session.now();
        }

        let (mut diff, mut tree, mut bytes) = (LayerDiff::new(), OpTree::new(), vec![]);
        let mut next_key = 0;
        for i in 1..=frames {
            let t = start + i as f64 / scene.fps;
            while let Some((at, e)) = scene.keys.get(next_key)
                && *at <= t
            {
                session.handle(e.clone());
                next_key += 1;
            }
            let step = session.step_to(t);
            renderer.apply(&step, &session, APP);
            let list = renderer.display_list();
            diff.ops(list, &mut bytes);
            let ops = decode(&bytes).unwrap_or_else(|e| panic!("{name} frame {i}: {e}"));
            tree.apply(&ops)
                .unwrap_or_else(|e| panic!("{name} frame {i}: {e}"));
            tree.matches(list)
                .unwrap_or_else(|e| panic!("{name} frame {i}: {e}"));
            if i > 1 {
                sent.extend(ops.iter().map(std::mem::discriminant));
            }
        }

        let list = renderer.display_list();
        let mut fresh = OpTree::new();
        LayerDiff::new().ops(list, &mut bytes);
        fresh
            .apply(&decode(&bytes).expect("a well-formed stream"))
            .expect("ops the tree takes");
        fresh
            .matches(list)
            .unwrap_or_else(|e| panic!("{name}, a fresh diff of the last frame: {e}"));
    }
    assert_eq!(sent.len(), 14, "every op, from EndFrame to Animate");
}
