//! `CatKitTests/AnimationLayerTests.swift`.

mod support;

use catav_core::animation::animation_layer::{
    AnimationContext, AnimationFrame, AnimationLayer, LayerSpec, PawLanding,
};
use catav_core::animation::cat_animator::CatAnimator;
use catav_core::animation::clips::ClipSpec;
use catav_core::animation::layers::blink_layer::{BlinkLayer, Blinking};
use catav_core::animation::layers::breathing_layer::{Breathing, BreathingLayer};
use catav_core::animation::layers::ear_flick_layer::{EarFlickLayer, EarFlicks};
use catav_core::animation::layers::land_bump_layer::LandBumpLayer;
use catav_core::animation::layers::tail_layer::TailLayer;
use catav_core::animation::layers::zzz_layer::{Zzz, ZzzLayer};
use catav_core::animation::pose::Pose;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainOutput, Gaze};
use catav_core::behavior::key_mirror::PawCommand;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_tree::ResolvedMode;
use catav_core::behavior::modes::r#trait::{AnyTrait, Traits};
use catav_core::behavior::paw_planner::Paw;
use catav_core::geom::Point;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use std::sync::Arc;
use support::test_cat::TestCat;

fn geometry() -> KeyboardGeometry {
    KeyboardGeometry::make(PhysicalLayout::Ansi)
}

fn layout() -> CatLayout {
    CatLayout::standard()
}

fn mode(traits: &[AnyTrait]) -> ResolvedMode {
    ResolvedMode {
        path: vec![Mode::IDLE],
        traits: Traits::new(traits),
    }
}

fn context(now: f64, dt: f64) -> AnimationContext {
    let mut ctx = AnimationContext::new(layout(), geometry());
    ctx.now = now;
    ctx.dt = dt;
    ctx
}

fn new_frame() -> AnimationFrame {
    AnimationFrame::new(Pose::new(&layout()))
}

fn brain_output(mode: Mode, commands: Vec<PawCommand>) -> BrainOutput {
    BrainOutput {
        mode,
        started_activity: None,
        gestures: vec![],
        paw_commands: commands,
        gaze: Gaze::None,
        in_zone: false,
        purring: false,
        decisions: vec![],
        props: vec![],
    }
}

/// `BehaviorCatalog(modes:activities:clips:layers:)` from the standard catalog's parts, with
/// Swift's defaults: the standard projections and reactions, no props.
fn standard_parts_with(layers: Vec<LayerSpec>) -> Arc<BehaviorCatalog> {
    let std = BehaviorCatalog::standard();
    let clips: Vec<ClipSpec> = std.clips().values().cloned().collect();
    Arc::new(BehaviorCatalog::from_parts(
        std.modes().clone(),
        std.activities().to_vec(),
        clips,
        layers,
        BehaviorCatalog::standard_projections(),
        std.reactions().to_vec(),
        vec![],
    ))
}

#[test]
#[ignore = "needs dozing, music, popcorn, headphones, christmas (Task 10)"]
fn standard_layer_order() {
    let names: Vec<&str> = BehaviorCatalog::standard()
        .layers()
        .iter()
        .map(|l| l.name)
        .collect();
    assert_eq!(
        names,
        [
            "modePose",
            "dozeBob",
            "musicBob",
            "clips",
            "breathing",
            "earFlicks",
            "purr",
            "gaze",
            "landBump",
            "blink",
            "limits",
            "posture",
            "tail",
            "zzz",
            "paws",
            "props",
            "popcornMotion",
            "teaMotion",
            "headphonesMotion",
            "snowShake",
        ]
    );
}

#[test]
fn breathing_follows_its_trait() {
    let mut layer = BreathingLayer::default();
    let mut ctx = context(1.0, 1.0 / 60.0);
    ctx.reduce_motion = false;
    let m = mode(&[AnyTrait::new(Breathing::new(2.0, 4.0, false))]);
    layer.enter(&m, &m, &mut ctx);
    let mut frame = new_frame();
    layer.apply(&mut frame, &mut ctx);
    assert!((frame.pose.breath - 2.0).abs() < 1e-9);
}

#[test]
fn zzz_shows_after_its_delay() {
    let mut layer = ZzzLayer::default();
    let mut ctx = context(0.0, 1.0 / 60.0);
    ctx.mode_since = 0.0;
    let m = mode(&[AnyTrait::new(Zzz::new(Some(1.0)))]);
    layer.enter(&m, &m, &mut ctx);
    let mut zzz = |t: f64| -> bool {
        ctx.now = t;
        let mut frame = new_frame();
        layer.apply(&mut frame, &mut ctx);
        frame.pose.zzz
    };
    assert!(!zzz(0.9));
    assert!(zzz(1.1));
}

#[test]
fn blinking_off_never_blinks() {
    let mut layer = BlinkLayer::default();
    let mut ctx = context(0.0, 1.0 / 30.0);
    let m = mode(&[AnyTrait::new(Blinking::new(false))]);
    layer.enter(&m, &m, &mut ctx);
    for k in 0..=300 {
        ctx.now = (k as f64) / 30.0;
        let mut frame = new_frame();
        frame.pose.eye_open = 1.0;
        layer.apply(&mut frame, &mut ctx);
        assert_eq!(frame.pose.eye_open, 1.0, "t = {}", ctx.now);
    }
}

#[test]
fn blinks_do_not_depend_on_clip_mirroring() {
    let mut plain = TestCat::new();
    let mut mirrored = TestCat::new();
    mirrored.play(&Activity::look_around(), 0.5);
    let a = plain.run(10.0);
    let b = mirrored.run(10.0);
    assert_eq!(a.len(), b.len());
    assert!(
        a.iter().any(|f| f.pose.eye_open < 0.5),
        "a blink happened in the window"
    );
    for (x, y) in a.iter().zip(&b) {
        assert!(
            (x.pose.eye_open - y.pose.eye_open).abs() < 1e-9,
            "t = {}",
            x.t
        );
    }
}

#[test]
fn landing_bumps_the_head_and_kicks_the_tail() {
    let idle = mode(&[]);
    let landing = PawLanding::new(Paw::Left, KeyCode::A);

    let mut bump = LandBumpLayer::default();
    let mut ctx = context(0.0, 1.0 / 60.0);
    bump.enter(&idle, &idle, &mut ctx);
    bump.paw_landed(&landing, &mut ctx);
    let mut frame = new_frame();
    bump.apply(&mut frame, &mut ctx);
    assert!(frame.land_bump[Paw::Left] > 0.9);
    assert!(frame.pose.head_offset.dy > 0.3);

    let mut kicked = TailLayer::new(&layout());
    let mut still = TailLayer::new(&layout());
    kicked.enter(&idle, &idle, &mut ctx);
    still.enter(&idle, &idle, &mut ctx);
    kicked.paw_landed(&landing, &mut ctx);
    let mut a = new_frame();
    let mut b = new_frame();
    kicked.apply(&mut a, &mut ctx);
    still.apply(&mut b, &mut ctx);
    assert_ne!(a.pose.tail_angles, b.pose.tail_angles);
}

#[test]
fn a_catalog_without_paws_still_animates() {
    let layers: Vec<LayerSpec> = LayerSpec::standard()
        .into_iter()
        .filter(|l| l.name != "paws")
        .collect();
    let mut a = CatAnimator::new(
        CatLayout::standard(),
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        standard_parts_with(layers),
    );
    let cap = geometry().cap(KeyCode::A).unwrap();
    let target = Point::new(cap.rect.mid_x(), cap.rect.min_y() + 0.25);
    let mut breaths: Vec<f64> = vec![];
    for k in 0..90 {
        let commands = if k % 10 == 0 {
            vec![PawCommand::Press {
                paw: Paw::Left,
                target,
                hold: false,
                is_return: false,
                code: KeyCode::A,
            }]
        } else {
            vec![]
        };
        let out = brain_output(Mode::TYPING, commands);
        breaths.push(a.step(&out, 1.0 / 30.0, (k as f64) / 30.0).breath);
        assert!(a.pressed_keys().is_empty());
        assert!(a.landed_keys().is_empty());
    }
    let most = breaths
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, |m, b| if b > m { b } else { m });
    let least = breaths
        .iter()
        .copied()
        .fold(f64::INFINITY, |m, b| if b < m { b } else { m });
    assert!(most - least > 0.1);
}

/// Times (s) at which `signal` is true, applying `layer` every 1/30 s for 60 s.
fn times<L: AnimationLayer>(
    mut layer: L,
    m: &ResolvedMode,
    signal: impl Fn(&AnimationFrame, &AnimationContext) -> bool,
) -> Vec<f64> {
    let mut ctx = context(0.0, 1.0 / 60.0);
    layer.enter(m, m, &mut ctx);
    let mut out: Vec<f64> = vec![];
    for k in 0..1800 {
        ctx.now = (k as f64) / 30.0;
        let mut frame = new_frame();
        layer.apply(&mut frame, &mut ctx);
        if signal(&frame, &ctx) {
            out.push(ctx.now);
        }
    }
    out
}

/// How many separate stretches the times fall into (a gap over 2 s starts a new one).
fn stretches(ts: &[f64]) -> usize {
    let first = if ts.is_empty() { 0 } else { 1 };
    ts.iter()
        .zip(ts.iter().skip(1))
        .fold(first, |n, (a, b)| n + if b - a > 2.0 { 1 } else { 0 })
}

#[test]
fn sighs_recur_while_sighs_are_on() {
    let sigh_times = |on: bool| {
        times(
            BreathingLayer::default(),
            &mode(&[AnyTrait::new(Breathing::new(1.0, 4.3, on))]),
            |f, c| f.pose.breath.abs() > 1.0 * c.motion() + 0.01,
        )
    };
    assert!(stretches(&sigh_times(true)) >= 2);
    assert!(sigh_times(false).is_empty());
}

#[test]
fn ear_flicks_recur_while_on() {
    let flick_times = |on: bool| {
        times(
            EarFlickLayer::default(),
            &mode(&[AnyTrait::new(EarFlicks::new(on))]),
            |f, _| f.pose.ear_r > 0.0,
        )
    };
    assert!(stretches(&flick_times(true)) >= 2);
    assert!(flick_times(false).is_empty());
}

#[test]
fn a_catalog_without_mode_pose_still_animates() {
    let layers: Vec<LayerSpec> = LayerSpec::standard()
        .into_iter()
        .filter(|l| l.name != "modePose")
        .collect();
    let mut a = CatAnimator::new(
        CatLayout::standard(),
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        standard_parts_with(layers),
    );
    let mut last = Pose::new(&layout());
    for k in 0..90 {
        let out = brain_output(Mode::IDLE, vec![]);
        last = a.step(&out, 1.0 / 30.0, (k as f64) / 30.0);
    }
    assert!(last.paw_l.target.x.is_finite() && last.paw_l.target.y.is_finite());
    assert!(last.paw_r.target.x.is_finite() && last.paw_r.target.y.is_finite());
}

#[test]
fn duplicate_layer_names_are_a_problem() {
    let std = BehaviorCatalog::standard();
    let clips: Vec<ClipSpec> = std.clips().values().cloned().collect();
    assert!(
        BehaviorCatalog::problems(
            Some(std.modes()),
            std.activities(),
            &clips,
            &LayerSpec::standard(),
            std.reactions(),
            &[],
        )
        .is_empty()
    );
    let mut doubled = LayerSpec::standard();
    doubled.push(LayerSpec::standard()[0].clone());
    assert!(
        !BehaviorCatalog::problems(
            Some(std.modes()),
            std.activities(),
            &clips,
            &doubled,
            std.reactions(),
            &[],
        )
        .is_empty()
    );
}
