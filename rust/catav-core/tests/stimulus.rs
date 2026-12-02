//! `CatKitTests/StimulusTests.swift`.

use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, BrainOutput, CatBrain};
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::key_mirror::PawCommand;
use catav_core::behavior::modes::brain_facts::{BrainFacts, Fact};
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::behavior::senses::projection::Projection;
use catav_core::behavior::senses::stimulus::{
    ActivityReport, ActivityRequested, ActivityStarted, BedtimeChanged, DragBegan, DragEnded,
    KeyInput, ModifiersReported, NapRequested, PointerMoved, SecureInputChanged, Stimulus,
    TransientInputReset,
};
use catav_core::geom::Point;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::modules::keyboard_backlight::keyboard_backlight_changed::KeyboardBacklightChanged;
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use std::sync::Arc;

/// A module fact: the type names of the stimuli a test projection saw, in order.
#[derive(Clone)]
struct SeenStimuli {
    names: Vec<String>,
}

impl Fact for SeenStimuli {
    fn initial() -> SeenStimuli {
        SeenStimuli { names: vec![] }
    }
}

/// Swift's `String(describing: type(of: stimulus))`: the type name that leads the stimulus's `Debug`.
fn type_name(s: &dyn Stimulus) -> String {
    let debug = format!("{s:?}");
    debug
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .next()
        .unwrap_or_default()
        .to_string()
}

#[derive(Clone)]
struct RecordingProjection;

impl Projection for RecordingProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, _t: f64) {
        let mut seen = facts.fact::<SeenStimuli>();
        seen.names.push(type_name(stimulus));
        facts.set_fact(seen);
    }
}

fn brain(catalog: Arc<BehaviorCatalog>) -> CatBrain {
    CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        BrainConfig::new(),
        42,
        0.0,
        catalog,
    )
}

fn key_event(
    kind: KeyEventKind,
    code: KeyCode,
    characters: &str,
    modifiers: ModifierSet,
    time: f64,
) -> KeyEvent {
    let mut e = KeyEvent::new(kind, code, time);
    e.characters = characters.to_string();
    e.modifiers = modifiers;
    e
}

/// Review Focus 5. Swift reflects each stimulus for `String` fields; here a `String` (or `&str`)
/// field would show up quoted in the stimulus's `Debug`, and a `char` field in single quotes.
#[test]
fn stimuli_carry_no_text() {
    let samples: Vec<Box<dyn Stimulus>> = vec![
        Box::new(KeyInput::from_event(&key_event(
            KeyEventKind::Down,
            KeyCode::A,
            "a",
            ModifierSet::EMPTY,
            0.0,
        ))),
        Box::new(PointerMoved {
            point: Some(Point::new(1.0, 2.0)),
            over_cat: true,
        }),
        Box::new(ActivityReport {
            since_any_input: 1.0,
            since_keyboard: 2.0,
        }),
        Box::new(SecureInputChanged { on: true }),
        Box::new(BedtimeChanged { on: true }),
        Box::new(NapRequested),
        Box::new(ModifiersReported {
            modifiers: ModifierSet::SHIFT,
        }),
        Box::new(TransientInputReset),
        Box::new(DragBegan),
        Box::new(DragEnded),
        Box::new(ActivityRequested {
            activity: Activity::wave(),
        }),
        Box::new(VideoPlayingChanged { on: true }),
        Box::new(HeadphonesChanged { on: true }),
        Box::new(KeyboardBacklightChanged { level: Some(0.4) }),
        Box::new(LocalTime::new(12, 24, 0.0, false)),
        Box::new(ActivityStarted {
            activity: Activity::groom(),
        }),
    ];
    for s in &samples {
        let debug = format!("{s:?}");
        assert!(
            !debug.contains('"') && !debug.contains('\''),
            "{} carries text: {debug}",
            type_name(&**s)
        );
    }
}

#[test]
fn key_input_knows_whether_it_types_text() {
    let down = |code, chars, mods| {
        KeyInput::from_event(&key_event(KeyEventKind::Down, code, chars, mods, 0.0))
    };
    assert!(down(KeyCode::A, "a", ModifierSet::EMPTY).types_text);
    assert!(!down(KeyCode::A, "a", ModifierSet::COMMAND).types_text);
    assert!(!down(KeyCode::RETURN, "\r", ModifierSet::EMPTY).types_text);
}

#[test]
fn landing_only_after_a_real_drag() {
    // Review Focus 2
    let mut b = brain(BehaviorCatalog::standard());
    b.tick(1.0);
    b.receive(&DragEnded, 1.1);
    assert!(!b.tick(1.2).gestures.contains(&Gesture::landing()));
    b.receive(&DragBegan, 1.3);
    b.tick(1.4);
    b.receive(&DragEnded, 1.5);
    let landings = b
        .tick(1.6)
        .gestures
        .iter()
        .filter(|g| **g == Gesture::landing())
        .count();
    assert_eq!(landings, 1);
}

#[test]
fn secure_input_releases_holds_only_on_the_rising_edge() {
    // Review Focus 2
    let mut b = brain(BehaviorCatalog::standard());
    let shift_down = KeyInput::from_event(&key_event(
        KeyEventKind::FlagsChanged { is_down: true },
        KeyCode::LEFT_SHIFT,
        "",
        ModifierSet::SHIFT,
        0.0,
    ));
    fn shift_releases(out: &BrainOutput) -> usize {
        out.paw_commands
            .iter()
            .filter(
                |c| matches!(c, PawCommand::Release { code, .. } if *code == KeyCode::LEFT_SHIFT),
            )
            .count()
    }
    b.receive(&shift_down, 1.0);
    b.tick(1.01);
    b.receive(&SecureInputChanged { on: true }, 1.1);
    assert_eq!(shift_releases(&b.tick(1.11)), 1);
    b.receive(&shift_down, 1.15); // ⇧ held again, so a repeated "on" would have something to release
    b.tick(1.16);
    b.receive(&SecureInputChanged { on: true }, 1.2);
    assert_eq!(shift_releases(&b.tick(1.21)), 0);
}

#[test]
fn a_custom_projection_sees_every_stimulus() {
    let mut b = brain(Arc::new(
        BehaviorCatalog::standard().adding_projection(RecordingProjection),
    ));
    b.receive(
        &KeyInput::from_event(&key_event(
            KeyEventKind::Down,
            KeyCode::A,
            "a",
            ModifierSet::EMPTY,
            1.0,
        )),
        1.0,
    );
    b.receive(
        &PointerMoved {
            point: Some(Point::new(10.0, 10.0)),
            over_cat: false,
        },
        1.1,
    );
    assert_eq!(
        b.facts().fact::<SeenStimuli>().names,
        vec!["KeyInput", "PointerMoved"]
    );
}
