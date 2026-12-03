//! Core Animation's animations as frame state (`catav_draw::animations`): the key pop-up
//! (`CatRenderer.pop`), the sleepy Zzz (`spawnZ`) and a released key's fade
//! (`KeyboardLayers.setDown`). Swift's tests never see them (`activePopupCount` only counts
//! bubbles); these pin the values from the Swift source. Text is never drawn: tests read nodes.

use catav_core::animation::pose::Pose;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::geom::{Point, Rect, Vector};
use catav_core::input::key_event::{KeyEvent, KeyEventKind};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_core::session::{CatSession, Popup};
use catav_draw::animations::{
    BubbleSpec, POPUP_DURATION, PopupTrack, RELEASE_DURATION, ReleaseFades, Z_DURATION, ZzzTrack,
    ease_out, popup_pose, zzz_pose,
};
use catav_draw::color::RGBA;
use catav_draw::display_list::{DisplayList, Mask, Node, NodeId, Paint, Transform};
use catav_draw::fonts::NoText;
use catav_draw::render::cat_renderer::CatRenderer;
use catav_draw::render::prop_layers::PropArtRegistry;
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::CatTheme;
use std::collections::BTreeSet;
use std::sync::Arc;

const SCREEN: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: false,
};
const PARITY: RenderOptions = RenderOptions {
    on_screen: false,
    text: true,
    core_animation: false,
};
/// The Mac's: Core Animation runs the Zzz.
const MAC: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: true,
};

fn near(a: f64, b: f64) -> bool {
    // Opacities are f32 in the display list.
    (a - b).abs() < 1e-6
}

fn geometry() -> KeyboardGeometry {
    KeyboardGeometry::make(PhysicalLayout::Ansi)
}

fn cat_renderer(opts: RenderOptions) -> CatRenderer {
    let mut r = CatRenderer::new(
        geometry(),
        CatTheme::INK,
        CatLayout::standard(),
        &BehaviorCatalog::standard(),
        PropArtRegistry::standard(),
    );
    r.set_options(opts);
    r
}

/// The children of the `fx` group.
fn fx(list: &DisplayList) -> &[Node] {
    fn find(n: &Node) -> Option<&[Node]> {
        let Node::Group { id, children, .. } = n else {
            return None;
        };
        if *id == NodeId::new("fx") {
            return Some(children);
        }
        children.iter().find_map(find)
    }
    find(&list.root).expect("the fx group")
}

fn group(n: &Node) -> (NodeId, Transform, f32, &[Node]) {
    match n {
        Node::Group {
            id,
            transform,
            opacity,
            children,
            ..
        } => (*id, *transform, *opacity, children),
        other => panic!("a group, not {:?}", other.id()),
    }
}

fn all_ids(n: &Node, out: &mut Vec<NodeId>) {
    out.push(n.id());
    if let Node::Group { children, .. } = n {
        children.iter().for_each(|c| all_ids(c, out));
    }
}

/// Where `transform` takes (x, y).
fn map(transform: Transform, x: f64, y: f64) -> (f64, f64) {
    let mut p = [tiny_skia::Point::from_xy(x as f32, y as f32)];
    transform.map_points(&mut p);
    (p[0].x as f64, p[0].y as f64)
}

fn spec(text: &str) -> BubbleSpec {
    BubbleSpec::new(
        text.to_string(),
        Rect::new(40.0, 100.0, 10.0, 10.0),
        1.0,
        &NoText,
        RGBA::hex(0x112233, 1.0),
        RGBA::hex(0xFFFFFF, 1.0),
    )
}

fn popup(code: KeyCode, text: &str, at: f64) -> Popup {
    Popup {
        code,
        text: text.to_string(),
        at,
    }
}

/// A track advanced to `now` over `popups`, every pop-up having a key.
fn advance(track: &mut PopupTrack, now: f64, popups: &[Popup]) {
    track.advance(now, popups, |p| Some(spec(&p.text)));
}

fn bubble_opacity(track: &PopupTrack, index: usize) -> f64 {
    group(&track.nodes(false)[index]).2 as f64
}

// MARK: - Pop-ups

#[test]
fn easing_is_core_animations_ease_out() {
    assert!(near(ease_out(0.0), 0.0));
    assert!(near(ease_out(1.0), 1.0));
    // Above the diagonal, steep at the start: the cubic (0, 0, 0.58, 1) at x = 0.5 is 0.6846.
    assert!((ease_out(0.5) - 0.6846).abs() < 5e-4, "{}", ease_out(0.5));
    assert!(ease_out(0.1) > 0.15);
    let mut last = 0.0;
    for i in 0..=100 {
        let y = ease_out(i as f64 / 100.0);
        assert!(y >= last);
        last = y;
    }
    // Held outside 0 … 1.
    assert_eq!(ease_out(-3.0), 0.0);
    assert_eq!(ease_out(7.0), 1.0);
}

#[test]
fn popup_keyframes_match_core_animation() {
    let d = POPUP_DURATION;
    assert_eq!(d, 0.77);
    // Transform keys at [0, .2, .32, .74, 1]: scale .6 / 1.07 / 1 / 1 / .98, dy 6 / -.5 / 0 / 0 / -2.
    for (f, scale, dy) in [
        (0.0, 0.6, 6.0),
        (0.2, 1.07, -0.5),
        (0.32, 1.0, 0.0),
        (0.74, 1.0, 0.0),
        (1.0, 0.98, -2.0),
    ] {
        let p = popup_pose(f * d);
        assert!(near(p.scale, scale), "scale at {f}: {}", p.scale);
        assert!(near(p.dy, dy), "dy at {f}: {}", p.dy);
    }
    // Opacity keys at [0, .12, .32, .74, 1]: 0 / 1 / 1 / 1 / 0.
    for (f, opacity) in [
        (0.0, 0.0),
        (0.12, 1.0),
        (0.32, 1.0),
        (0.74, 1.0),
        (1.0, 0.0),
    ] {
        assert!(near(popup_pose(f * d).opacity, opacity), "opacity at {f}");
    }
    // Linear between keys (no timing function on the group).
    let p = popup_pose(0.1 * d);
    assert!(near(p.scale, 0.6 + (1.07 - 0.6) * 0.5), "{p:?}");
    assert!(near(p.dy, 6.0 + (-0.5 - 6.0) * 0.5), "{p:?}");
    assert!(near(p.opacity, 0.1 / 0.12), "{p:?}");
    let p = popup_pose(0.26 * d);
    assert!(near(p.scale, 1.07 + (1.0 - 1.07) * 0.5), "{p:?}");
    assert!(near(p.dy, -0.25), "{p:?}");
    let p = popup_pose(0.87 * d);
    assert!(near(p.scale, 0.99), "{p:?}");
    assert!(near(p.dy, -1.0), "{p:?}");
    assert!(near(p.opacity, 0.5), "{p:?}");
}

#[test]
fn a_bubble_is_the_pose_about_its_tail_tip() {
    let mut track = PopupTrack::new();
    let s = spec("a");
    let (tip, w, h) = (s.tip, s.width, s.height);
    let popups = [popup(KeyCode::A, "a", 5.0)];
    for age in [0.0, 0.1, 0.2, 0.5, 0.76] {
        advance(&mut track, 5.0 + age, &popups);
        let nodes = track.nodes(true);
        assert_eq!(nodes.len(), 1);
        let (id, transform, opacity, children) = group(&nodes[0]);
        assert_eq!(id, NodeId::indexed("pop", 0));
        let pose = popup_pose(age);
        assert!(near(opacity as f64, pose.opacity), "opacity at {age}");
        // The anchor (0.5, 1) lands on the tip, `dy` lower; the body scales about it.
        let (x, y) = map(transform, w / 2.0, h + BubbleSpec::TAIL);
        assert!((x - tip.x).abs() < 1e-4, "{x}");
        assert!((y - (tip.y + pose.dy)).abs() < 1e-4, "{y}");
        assert!((transform.sx as f64 - pose.scale).abs() < 1e-5);
        assert!((transform.sy as f64 - pose.scale).abs() < 1e-5);
        // The body, then its letter.
        assert_eq!(children.len(), 2);
        assert!(matches!(
            &children[0],
            Node::Shape {
                fill: Some(Paint::Solid(_)),
                ..
            }
        ));
        assert!(matches!(&children[1], Node::Text(run) if run.text == "a"));
    }
    // With no text the body still draws.
    let nodes = track.nodes(false);
    assert_eq!(group(&nodes[0]).3.len(), 1);
}

#[test]
fn a_bubble_ends_with_its_animation() {
    let mut track = PopupTrack::new();
    let popups = [popup(KeyCode::A, "secretword", 5.0)];
    advance(&mut track, 5.0, &popups);
    assert_eq!(track.count(), 1);
    advance(&mut track, 5.0 + 0.76, &popups);
    assert_eq!(track.count(), 1);
    advance(&mut track, 5.0 + 0.771, &popups);
    assert_eq!(track.count(), 0);
    assert!(track.nodes(true).is_empty());
    // The session keeping it a little longer doesn't pop it again.
    advance(&mut track, 5.0 + 0.5, &popups);
    assert_eq!(track.count(), 0, "met once, never twice");
}

#[test]
fn the_newer_bubble_makes_the_older_yield() {
    let mut track = PopupTrack::new();
    // Not the same step: A is 0.05 s old when B pops, the pop-up's opacity then 0.05 / 0.12.
    let both = [popup(KeyCode::A, "a", 1.0), popup(KeyCode::S, "s", 1.05)];
    advance(&mut track, 1.0, &both[..1]);
    advance(&mut track, 1.05, &both);
    let from = popup_pose(0.05).opacity;
    assert!(near(from, 0.05 / (0.12 * 0.77)), "{from}");
    assert_eq!(track.count(), 2);
    assert!(
        near(bubble_opacity(&track, 0), from),
        "yield starts where it was"
    );
    assert!(near(bubble_opacity(&track, 1), 0.0), "B starts invisible");
    // The yield is linear over 0.12 s, the bubble at rest (scale 1, no offset).
    advance(&mut track, 1.05 + 0.06, &both);
    assert!(near(bubble_opacity(&track, 0), from * 0.5));
    let n = track.nodes(false);
    let (_, t, _, _) = group(&n[0]);
    assert_eq!((t.sx, t.sy), (1.0, 1.0));
    advance(&mut track, 1.05 + 0.12, &both);
    assert!(near(bubble_opacity(&track, 0), 0.0));
    assert_eq!(track.count(), 2, "removed at 0.13 s, not before");
    advance(&mut track, 1.05 + 0.13, &both);
    assert_eq!(track.count(), 1);
    assert_eq!(group(&track.nodes(false)[0]).0, NodeId::indexed("pop", 1));
}

#[test]
fn bubbles_that_pop_in_one_step_yield_at_once_from_full_opacity() {
    let mut track = PopupTrack::new();
    // Same `at`: list order decides, and Swift has no presentation value for the first (1).
    let both = [popup(KeyCode::A, "a", 2.0), popup(KeyCode::S, "s", 2.0)];
    advance(&mut track, 2.0, &both);
    assert!(near(bubble_opacity(&track, 0), 1.0));
    advance(&mut track, 2.0 + 0.03, &both);
    assert!(near(bubble_opacity(&track, 0), 0.75));
}

#[test]
fn a_bubble_that_finished_isnt_yielded_and_a_key_without_a_cap_pops_nothing() {
    let mut track = PopupTrack::new();
    advance(&mut track, 1.0, &[popup(KeyCode::A, "a", 1.0)]);
    let both = [popup(KeyCode::A, "a", 1.0), popup(KeyCode::S, "s", 3.0)];
    advance(&mut track, 3.0, &both);
    assert_eq!(track.count(), 1);
    assert_eq!(group(&track.nodes(false)[0]).0, NodeId::indexed("pop", 1));
    // No key frame (`keyboard.frame(of:)` nil), or no text: no bubble, nobody yields.
    let more = [both[1].clone(), popup(KeyCode::D, "d", 3.1)];
    track.advance(3.1, &more, |_| None);
    assert_eq!(track.count(), 1);
    assert!(near(bubble_opacity(&track, 0), popup_pose(0.1).opacity));
    let empty = [more[0].clone(), more[1].clone(), popup(KeyCode::F, "", 3.2)];
    advance(&mut track, 3.2, &empty);
    assert_eq!(track.count(), 1);
}

#[test]
fn bubble_ids_are_unique_and_the_body_has_a_shadow_path() {
    let mut track = PopupTrack::new();
    let popups: Vec<Popup> = (0..5)
        .map(|i| popup(KeyCode::A, "a", 1.0 + 0.05 * i as f64))
        .collect();
    for (i, _) in popups.iter().enumerate() {
        advance(&mut track, 1.0 + 0.05 * i as f64, &popups[..=i]);
    }
    let mut ids = Vec::new();
    track.nodes(true).iter().for_each(|n| all_ids(n, &mut ids));
    assert!(ids.len() >= 4 * 3, "{ids:?}");
    let unique: BTreeSet<NodeId> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
    match &track.nodes(true)[0] {
        Node::Group {
            shadow: Some(s),
            is_static,
            ..
        } => {
            assert!(s.path.is_some());
            assert_eq!(
                (s.opacity, s.radius, s.offset),
                (0.3, 2.0, Vector::new(0.0, 1.0))
            );
            assert!(!is_static);
        }
        _ => panic!("a shadowed group"),
    }
}

#[test]
fn a_pop_up_never_prints_its_text() {
    let mut track = PopupTrack::new();
    advance(&mut track, 1.0, &[popup(KeyCode::A, "qzxwv", 1.0)]);
    let shown = format!("{track:?} {:?} {:?}", spec("qzxwv"), track.nodes(true));
    assert!(!shown.contains("qzxwv"), "typed text in Debug output");
    assert!(shown.contains("<redacted>"));
}

// MARK: - Zzz

#[test]
fn zzz_spawns_every_1_35_s_and_cycles_sizes() {
    let mut track = ZzzTrack::new();
    let color = RGBA::white(1.0, 0.75);
    let mut sizes = Vec::new();
    // Asleep from 1.4 s on, clock stepping 0.01 s: each spawn is a Z more.
    let (mut spawns, mut last_count) = (Vec::new(), 0);
    let mut spawned_ids = BTreeSet::new();
    for i in 0..1000 {
        let now = 1.4 + i as f64 * 0.01;
        track.advance(now, true, Vector::ZERO, color);
        for n in track.nodes() {
            let (id, _, _, children) = group(&n);
            if spawned_ids.insert(id) {
                spawns.push(now);
                match &children[0] {
                    Node::Text(run) => sizes.push(run.size),
                    _ => panic!("text"),
                }
            }
        }
        last_count = last_count.max(track.count());
    }
    assert!(last_count <= 2, "2.6 s over 1.35 s: at most two at once");
    assert!(spawns.len() >= 7, "{spawns:?}");
    assert!(
        (spawns[0] - 1.4).abs() < 1e-9,
        "the first at once: lastZ starts at 0"
    );
    for pair in spawns.windows(2) {
        let gap = pair[1] - pair[0];
        // Strictly more than 1.35 s, in steps of 0.01 s.
        assert!((1.35 - 1e-9..=1.36 + 1e-9).contains(&gap), "gap {gap}");
    }
    let want = [6.0, 8.0, 10.0, 6.0, 8.0, 10.0, 6.0];
    assert_eq!(&sizes[..7], &want);
}

#[test]
fn a_z_drifts_as_core_animation_animates_it() {
    // easeOut over 2.6 s: scale .7 -> 1.15, translate (0, 0) -> (9, -20); opacity 0 / 1 / 0 at
    // 0 / .25 / 1 of the eased progress.
    assert_eq!(Z_DURATION, 2.6);
    let p = zzz_pose(0.0);
    assert_eq!((p.scale, p.dx, p.dy, p.opacity), (0.7, 0.0, 0.0, 0.0));
    let p = zzz_pose(2.6);
    assert!(near(p.scale, 1.15) && near(p.dx, 9.0) && near(p.dy, -20.0) && near(p.opacity, 0.0));
    let e = ease_out(0.5);
    let p = zzz_pose(1.3);
    assert!(near(p.scale, 0.7 + 0.45 * e));
    assert!(near(p.dx, 9.0 * e) && near(p.dy, -20.0 * e));
    // Past 0.25 of the progress the opacity falls linearly toward the end.
    assert!(near(p.opacity, 1.0 - (e - 0.25) / 0.75));

    let mut track = ZzzTrack::new();
    let head = Vector::new(3.0, 10.0);
    track.advance(5.0, true, head, RGBA::white(1.0, 0.75));
    track.advance(5.0 + 1.3, true, head, RGBA::white(1.0, 0.75));
    let nodes = track.nodes();
    assert_eq!(nodes.len(), 1);
    let (id, transform, opacity, children) = group(&nodes[0]);
    assert_eq!(id, NodeId::indexed("zzz", 0));
    let Node::Text(run) = &children[0] else {
        panic!("text")
    };
    assert_eq!(run.text, "z");
    // Spawned at (126 + dx, 42 + 0.6 dy) in a 12-wide frame.
    let origin = Point::new(129.0, 48.0);
    assert!(near(run.frame.min_x(), origin.x - 6.0) && near(run.frame.min_y(), origin.y - 7.0));
    assert!(near(run.frame.width(), 12.0) && near(run.frame.height(), 6.0 * 1.3));
    assert!(run.upright);
    // Scaled about the frame's center, then moved.
    let (cx, cy) = (run.frame.mid_x(), run.frame.mid_y());
    let (x, y) = map(transform, cx, cy);
    assert!((x - (cx + 9.0 * e)).abs() < 1e-3 && (y - (cy - 20.0 * e)).abs() < 1e-3);
    assert!((transform.sx as f64 - p.scale).abs() < 1e-5);
    assert!((opacity as f64 - p.opacity).abs() < 1e-5);
    // Over at 2.6 s, though the cat woke.
    track.advance(5.0 + 2.59, false, head, RGBA::white(1.0, 0.75));
    assert_eq!(track.count(), 1);
    track.advance(5.0 + 2.61, false, head, RGBA::white(1.0, 0.75));
    assert_eq!(track.count(), 0);
}

#[test]
fn zzz_only_while_asleep() {
    let mut track = ZzzTrack::new();
    for i in 0..400 {
        track.advance(
            2.0 + i as f64 * 0.05,
            false,
            Vector::ZERO,
            RGBA::white(1.0, 1.0),
        );
        assert_eq!(track.count(), 0);
    }
}

/// The z's under `fx`, oldest first.
fn zs(list: &DisplayList) -> Vec<Node> {
    fx(list)
        .iter()
        .filter(|n| n.id().0 == "zzz")
        .cloned()
        .collect()
}

/// Whether a group anywhere in `n` (masks included) carries an animation.
fn animated(n: &Node) -> bool {
    match n {
        Node::Group {
            animation,
            mask,
            children,
            ..
        } => {
            let Mask::Shapes(masked) = mask.clone().unwrap_or(Mask::Shapes(vec![].into()));
            animation.is_some() || children.iter().chain(&masked).any(animated)
        }
        _ => false,
    }
}

fn sleeping() -> Pose {
    let mut pose = Pose::new(&CatLayout::standard());
    pose.zzz = true;
    pose.head_offset = Vector::new(3.0, 10.0);
    pose
}

#[test]
fn core_animation_zzz_is_one_static_node() {
    // Swift's `spawnZ`: one `CAAnimationGroup` of 2.6 s, easeOut, the transform from scale .7
    // to scale 1.15 moved by (9, -20), the opacity 0 / 1 / 0 at 0 / .25 / 1. The layer itself
    // stays at its spawn pose with opacity 0: only the animation shows it.
    let mut r = cat_renderer(MAC);
    let pose = sleeping();
    r.set_clock(5.0);
    r.apply(&pose);
    let first = zs(r.display_list());
    assert_eq!(first.len(), 1);
    let Node::Group {
        id,
        transform,
        opacity,
        children,
        animation: Some(a),
        ..
    } = &first[0]
    else {
        panic!("an animated group")
    };
    assert_eq!(*id, NodeId::indexed("zzz", 0));
    assert_eq!(*opacity, 0.0);
    let Node::Text(run) = &children[0] else {
        panic!("text")
    };
    assert_eq!((run.text.as_str(), run.size), ("z", 6.0));
    assert_eq!(a.began, 5.0);
    assert_eq!(a.duration, Z_DURATION);
    assert_eq!(a.duration, 2.6);
    assert!(a.ease_out);
    assert_eq!(a.opacity_keys, [(0.0, 0.0), (0.25, 1.0), (1.0, 0.0)]);
    let [(from_at, from), (to_at, to)] = a.transform_keys[..] else {
        panic!("two transform keys: {:?}", a.transform_keys)
    };
    assert_eq!((from_at, to_at), (0.0, 1.0));
    // The model value is the first key: the animation starts where the layer is.
    assert_eq!(from, *transform);
    // Scaled about the frame's center, then moved.
    let (cx, cy) = (run.frame.mid_x(), run.frame.mid_y());
    assert!((from.sx as f64 - 0.7).abs() < 1e-6 && (from.sy as f64 - 0.7).abs() < 1e-6);
    let (x, y) = map(from, cx, cy);
    assert!((x - cx).abs() < 1e-3 && (y - cy).abs() < 1e-3);
    assert!((to.sx as f64 - 1.15).abs() < 1e-6 && (to.sy as f64 - 1.15).abs() < 1e-6);
    let (x, y) = map(to, cx, cy);
    assert!((x - (cx + 9.0)).abs() < 1e-3 && (y - (cy - 20.0)).abs() < 1e-3);
    // The per-frame track's poses at both ends are the keys.
    let ends = [zzz_pose(0.0), zzz_pose(Z_DURATION)];
    for ((_, key), p) in a.transform_keys.iter().zip(ends) {
        assert!((key.sx as f64 - p.scale).abs() < 1e-6);
        let (x, y) = map(*key, cx, cy);
        assert!((x - (cx + p.dx)).abs() < 1e-3 && (y - (cy + p.dy)).abs() < 1e-3);
    }

    // The same node every frame, the head moving or not, until it is over at 2.6 s; the next
    // Z comes 1.35 s on with its own start.
    let mut moved = pose.clone();
    moved.head_offset = Vector::new(-4.0, 2.0);
    for (now, pose) in [
        (5.1, &pose),
        (5.9, &moved),
        (6.4, &pose),
        (7.0, &moved),
        (7.59, &pose),
    ] {
        r.set_clock(now);
        r.apply(pose);
        let nodes = zs(r.display_list());
        assert_eq!(nodes[0], first[0], "at {now}");
        if now >= 6.4 {
            assert_eq!(nodes.len(), 2);
            let Node::Group {
                animation: Some(next),
                ..
            } = &nodes[1]
            else {
                panic!("an animated group")
            };
            assert_eq!(next.began, 6.4);
        }
    }
    r.set_clock(7.61);
    r.apply(&pose);
    let nodes = zs(r.display_list());
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].id(), NodeId::indexed("zzz", 1));
}

#[test]
fn without_core_animation_nothing_changes() {
    // catsnap, Windows and Linux draw every frame: they leave it off.
    assert!(!RenderOptions::default().core_animation);
    // On screen each frame poses the Z at its clock, and no node carries an animation.
    let mut r = cat_renderer(SCREEN);
    let pose = sleeping();
    let mut last = None;
    for now in [5.0, 5.4, 6.0, 6.4, 7.0] {
        r.set_clock(now);
        r.apply(&pose);
        let list = r.display_list();
        assert!(!animated(&list.root), "at {now}");
        let nodes = zs(list);
        let (id, _, opacity, _) = group(&nodes[0]);
        assert_eq!(id, NodeId::indexed("zzz", 0));
        assert!((opacity as f64 - zzz_pose(now - 5.0).opacity).abs() < 1e-6);
        assert_ne!(Some(&nodes[0]), last.as_ref(), "at {now}");
        last = Some(nodes[0].clone());
    }
    // `render(in:)`'s frames (the parity renders, `snap_hashes.txt`) are the same with it: they
    // hold no Zzz.
    let mut with = cat_renderer(RenderOptions {
        core_animation: true,
        ..PARITY
    });
    let mut without = cat_renderer(PARITY);
    for now in [5.0, 5.4, 6.4, 7.0, 9.0] {
        for r in [&mut with, &mut without] {
            r.set_clock(now);
            r.apply(&pose);
        }
        assert_eq!(with.display_list().root, without.display_list().root);
        assert!(!animated(&with.display_list().root));
        assert!(fx(with.display_list()).is_empty());
    }
}

// MARK: - Key release

fn key_fill(list: &DisplayList, index: u32) -> RGBA {
    fn find(n: &Node, id: NodeId) -> Option<RGBA> {
        match n {
            Node::Shape {
                id: i,
                fill: Some(Paint::Solid(c)),
                ..
            } if *i == id => Some(*c),
            Node::Group { children, .. } => children.iter().find_map(|c| find(c, id)),
            _ => None,
        }
    }
    find(&list.root, NodeId::indexed("key", index)).expect("the key's shape")
}

fn key_index(code: KeyCode) -> u32 {
    geometry().keys.iter().position(|k| k.code == code).unwrap() as u32
}

fn assert_color(c: RGBA, want: RGBA, what: &str) {
    for (a, b) in [(c.r, want.r), (c.g, want.g), (c.b, want.b), (c.a, want.a)] {
        assert!((a - b).abs() < 1e-6, "{what}: {c:?} vs {want:?}");
    }
}

#[test]
fn release_fades_in_0_22_s() {
    assert_eq!(RELEASE_DURATION, 0.22);
    let palette = CatTheme::INK.palette();
    let (down, rest) = (palette.key_down, palette.kb_key);
    let i = key_index(KeyCode::A);
    let mut r = cat_renderer(SCREEN);
    r.set_clock(1.0);
    r.set_key(KeyCode::A, true);
    assert_color(key_fill(r.display_list(), i), down, "pressed");
    r.set_clock(2.0);
    r.set_key(KeyCode::A, false);
    for (age, what) in [
        (0.0, "start"),
        (0.055, "a quarter"),
        (0.11, "half"),
        (0.2, "late"),
    ] {
        r.set_clock(2.0 + age);
        let p = if age == 0.0 {
            0.0
        } else {
            ease_out(age / 0.22)
        };
        let want = RGBA::mix(down, rest, p);
        assert_color(key_fill(r.display_list(), i), want, what);
    }
    // Eased out: more than halfway at the midpoint.
    r.set_clock(2.11);
    let mid = key_fill(r.display_list(), i);
    assert!((mid.r - down.r) / (rest.r - down.r) > 0.5);
    r.set_clock(2.22);
    assert_color(key_fill(r.display_list(), i), rest, "done");
    r.set_clock(2.5);
    assert_color(key_fill(r.display_list(), i), rest, "after");
}

#[test]
fn a_lit_key_fades_to_its_lit_color() {
    let gold = RGBA::hex(0xF6D27A, 1.0);
    let mut fades = ReleaseFades::new();
    let down = RGBA::hex(0x112233, 1.0);
    fades.start(KeyCode::A, 4.0, down, gold);
    assert_eq!(fades.fill(KeyCode::A, 4.0), Some(down));
    assert_eq!(fades.fill(KeyCode::S, 4.1), None);
    assert!(fades.fill(KeyCode::A, 4.1).is_some());
    assert_eq!(fades.fill(KeyCode::A, 4.23), None);
    // A clock before the release shows no fade; one long after, none.
    assert_eq!(fades.fill(KeyCode::A, 3.0), None);
    assert_eq!(fades.fill(KeyCode::A, 1e7), None);
    fades.advance(1e7);
    assert_eq!(fades.fill(KeyCode::A, 4.1), None, "pruned");
}

// MARK: - Parity mode

#[test]
fn parity_mode_hides_them() {
    let palette = CatTheme::INK.palette();
    let i = key_index(KeyCode::A);
    let mut r = cat_renderer(PARITY);
    r.set_clock(1.0);
    r.set_key(KeyCode::A, true);
    r.set_clock(2.0);
    r.set_key(KeyCode::A, false);
    r.set_clock(2.05);
    // A released key shows its final color at once.
    assert_color(key_fill(r.display_list(), i), palette.kb_key, "released");
    // A sleeping cat's z's, and a bubble over a key, are state without nodes.
    let mut pose = catav_core::animation::pose::Pose::new(&CatLayout::standard());
    pose.zzz = true;
    r.set_clock(5.0);
    r.apply(&pose);
    r.set_clock(9.0);
    r.apply(&pose);
    r.apply_popups(&[popup(KeyCode::A, "a", 9.0)]);
    assert!(fx(r.display_list()).is_empty());
    // The same on screen shows both.
    let mut s = cat_renderer(SCREEN);
    s.set_clock(5.0);
    s.apply(&pose);
    s.set_clock(9.0);
    s.apply(&pose);
    s.apply_popups(&[popup(KeyCode::A, "a", 9.0)]);
    assert_eq!(fx(s.display_list()).len(), 2);
    // Without text only the bubble's body.
    s.set_options(RenderOptions {
        on_screen: true,
        text: false,
        core_animation: false,
    });
    let nodes = fx(s.display_list());
    assert_eq!(nodes.len(), 1);
    assert_eq!(group(&nodes[0]).3.len(), 1);
}

// MARK: - The renderer's frames

/// One displayed frame at 60 fps, the pattern a view follows: step the session, then apply the
/// frame it produced at once (`apply` reads the session's clock and pop-ups live).
fn step_and_apply(session: &mut CatSession, renderer: &mut Renderer, opts: RenderOptions) -> f64 {
    let t = session.now() + 1.0 / 60.0;
    let frame = session.step_to(t);
    renderer.apply(&frame, session, opts);
    t
}

/// A session and its renderer, with a key typed until its bubble shows.
fn typed_bubble(text: &str, opts: RenderOptions) -> (CatSession, Renderer, f64) {
    let catalog = BehaviorCatalog::standard();
    let mut session = CatSession::new(geometry(), BrainConfig::new(), None, catalog.clone());
    let mut renderer = Renderer::new(CatTheme::INK, geometry(), &catalog);
    renderer.set_fonts(Arc::new(NoText));
    renderer.layout(Rect::new(0.0, 0.0, 200.0, 172.0), 2.0);
    for _ in 0..18 {
        step_and_apply(&mut session, &mut renderer, opts);
    }
    let mut e = KeyEvent::new(KeyEventKind::Down, KeyCode::A, 0.0);
    e.characters = text.to_string();
    session.handle(e);
    for _ in 0..60 {
        step_and_apply(&mut session, &mut renderer, opts);
        if let Some(p) = session.popups().first() {
            let at = p.at;
            return (session, renderer, at);
        }
    }
    panic!("the paw never landed on the key");
}

#[test]
fn the_session_pops_a_bubble_that_follows_the_frame_clock() {
    let (mut session, mut renderer, at) = typed_bubble("ж", SCREEN);
    assert_eq!(renderer.cat().popup_count(), 1);
    for age in [0.1, 0.3, 0.6] {
        let frame = session.step_to(at + age);
        renderer.apply(&frame, &session, SCREEN);
        let (_, _, opacity, _) = group(&fx(renderer.display_list())[0]);
        assert!(
            (opacity as f64 - popup_pose(age).opacity).abs() < 1e-5,
            "at {age}"
        );
    }
    // The renderer measured nothing (NoText): a pill as wide as it is tall.
    let frame = session.step_to(at + 0.78);
    renderer.apply(&frame, &session, SCREEN);
    assert_eq!(renderer.cat().popup_count(), 0);
    assert!(
        fx(renderer.display_list())
            .iter()
            .all(|n| group(n).0.0 != "pop")
    );
}

#[test]
fn display_list_debug_never_holds_a_pop_up_text() {
    let (session, renderer, _) = typed_bubble("ж", SCREEN);
    assert_eq!(renderer.cat().popup_count(), 1);
    let has_text = fx(renderer.display_list())
        .iter()
        .any(|n| matches!(&group(n).3[1], Node::Text(run) if run.text == "ж"));
    assert!(has_text, "the bubble holds the typed text");
    let shown = format!("{:?} {session:?}", renderer.display_list());
    assert!(!shown.contains('ж'), "typed text in Debug output");
    assert!(shown.contains("<redacted>"));
}

#[test]
fn parity_frames_carry_no_bubble() {
    let (_, renderer, _) = typed_bubble("a", PARITY);
    assert!(fx(renderer.display_list()).is_empty());
    // The state advanced all the same.
    assert_eq!(renderer.cat().popup_count(), 1);
}

// MARK: - Odd clocks

#[test]
fn odd_clocks_neither_panic_nor_grow() {
    let mut r = cat_renderer(SCREEN);
    let mut pose = catav_core::animation::pose::Pose::new(&CatLayout::standard());
    pose.zzz = true;
    let popups: Vec<Popup> = [-3.0, -1.0, 0.0, 1e7, 5.0]
        .iter()
        .map(|&at| popup(KeyCode::A, "a", at))
        .collect();
    for now in [
        -1e7,
        -5.0,
        -1.0,
        0.0,
        0.5,
        3.0,
        1.0,
        -2.0,
        1e7,
        1e7,
        2.0,
        1e7 + 1.0,
        f64::MAX,
        -f64::MAX,
    ] {
        r.set_clock(now);
        r.apply(&pose);
        r.apply_popups(&popups);
        r.set_key(KeyCode::A, true);
        r.set_key(KeyCode::A, false);
        assert!(r.popup_count() <= popups.len());
        assert!(fx(r.display_list()).len() <= popups.len() + 2, "at {now}");
    }
    let mut track = ZzzTrack::new();
    for i in 0..10_000 {
        let now = if i % 3 == 0 {
            -(i as f64)
        } else {
            i as f64 * 0.7
        };
        track.advance(now, true, Vector::ZERO, RGBA::white(1.0, 1.0));
        assert!(track.count() <= 2);
    }
    track.advance(f64::NAN, true, Vector::ZERO, RGBA::white(1.0, 1.0));
    assert_eq!(track.count(), 0);
}

// MARK: - Paused

/// The text of every run in the list, walking all of it.
fn run_texts(n: &Node, out: &mut Vec<String>) {
    match n {
        Node::Text(run) => out.push(run.text.clone()),
        Node::Group { children, .. } => children.iter().for_each(|c| run_texts(c, out)),
        Node::Shape { .. } => {}
    }
}

/// `pausedViewDoesNotQueueOrPopKeys` and `mirroringPausedKeepsNoPopupText` for the renderer: a
/// paused session clears its pop-ups, and the renderer's bubbles and text go with them.
#[test]
fn pausing_leaves_no_bubble_or_text_in_the_renderer() {
    let (mut session, mut renderer, at) = typed_bubble("ж", SCREEN);
    let mut texts = Vec::new();
    run_texts(&renderer.display_list().root, &mut texts);
    assert!(texts.iter().any(|t| t == "ж"), "the bubble holds the text");

    session.set_paused(true);
    renderer.clear_popups();
    assert_eq!(renderer.cat().popup_count(), 0);
    let mut texts = Vec::new();
    run_texts(&renderer.display_list().root, &mut texts);
    assert!(!texts.iter().any(|t| t == "ж"), "text left in the list");
    assert!(!format!("{:?}", renderer.display_list()).contains('ж'));
    assert!(fx(renderer.display_list()).is_empty());

    // Resumed at the same clock: nothing comes back.
    session.set_paused(false);
    let frame = session.step_to(at + 0.1);
    renderer.apply(&frame, &session, SCREEN);
    assert_eq!(renderer.cat().popup_count(), 0);
    assert!(fx(renderer.display_list()).is_empty());
}

/// A shell that forgets `clear_popups` still loses the bubble at the next frame: the session no
/// longer lists it.
#[test]
fn a_bubble_the_session_no_longer_lists_is_dropped() {
    let mut track = PopupTrack::new();
    advance(&mut track, 1.0, &[popup(KeyCode::A, "a", 1.0)]);
    assert_eq!(track.count(), 1);
    advance(&mut track, 1.1, &[]);
    assert_eq!(track.count(), 0);
    assert!(track.nodes(true).is_empty());
}

/// A release fades from the step at which the key went up, which only holds when each frame is
/// applied right after its own step. Applying the frames of one multi-step `advance` afterwards
/// stamps every release with the batch's end.
#[test]
fn a_release_fade_starts_at_the_step_the_key_went_up() {
    let palette = CatTheme::INK.palette();
    let (down, rest) = (palette.key_down, palette.kb_key);
    let make = || {
        let catalog = BehaviorCatalog::standard();
        let mut session = CatSession::new(geometry(), BrainConfig::new(), None, catalog.clone());
        let mut renderer = Renderer::new(CatTheme::INK, geometry(), &catalog);
        renderer.set_fonts(Arc::new(NoText));
        renderer.layout(Rect::new(0.0, 0.0, 200.0, 172.0), 2.0);
        for _ in 0..18 {
            step_and_apply(&mut session, &mut renderer, SCREEN);
        }
        let mut e = KeyEvent::new(KeyEventKind::Down, KeyCode::A, 0.0);
        e.characters = "a".into();
        session.handle(e);
        (session, renderer)
    };
    let i = key_index(KeyCode::A);
    let fill = |r: &Renderer| key_fill(r.display_list(), i);

    // Per displayed frame: find the step at which A comes up.
    let (mut session, mut renderer) = make();
    let (mut was_down, mut released) = (false, None);
    for _ in 0..120 {
        let t = step_and_apply(&mut session, &mut renderer, SCREEN);
        let is_down = renderer.cat().down_keys().contains(&KeyCode::A);
        if was_down && !is_down {
            released = Some(t);
            break;
        }
        was_down = is_down;
    }
    let released = released.expect("the key went down and came up");
    assert_color(fill(&renderer), down, "the fade starts at the release step");
    let mut t = released;
    while t < released + 0.12 {
        t = step_and_apply(&mut session, &mut renderer, SCREEN);
    }
    let mid = fill(&renderer);
    assert!(mid != down && mid != rest, "half-way through at +0.12 s");
    while t < released + 0.3 {
        t = step_and_apply(&mut session, &mut renderer, SCREEN);
    }
    assert_color(fill(&renderer), rest, "done 0.3 s after the release");

    // Misuse: the same run, its frames applied after the batch. The release is stamped with the
    // batch's end, so at that clock the key is only starting to fade, not settled.
    let (mut session, mut renderer) = make();
    let frames = session.advance(released + 0.3 - session.now(), 60.0);
    for frame in &frames {
        renderer.apply(frame, &session, SCREEN);
    }
    assert_color(
        fill(&renderer),
        down,
        "a batch stamps the release with its end",
    );
}
