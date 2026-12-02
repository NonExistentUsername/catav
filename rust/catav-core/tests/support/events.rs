//! `CatKitTests/BehaviorGolden/GoldenScenarios.swift`'s events: `GoldenEvent`, the event helpers
//! of `GoldenScenarios` and `GoldenRunner.apply`. The scenarios and the trace format come with
//! the golden traces.

use catav_core::behavior::activity::Activity;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::senses::stimulus::{
    ActivityReport, ActivityRequested, BedtimeChanged, DragBegan, DragEnded, KeyInput,
    ModifiersReported, NapRequested, PointerMoved, SecureInputChanged, Stimulus,
    TransientInputReset,
};
use catav_core::cat::Cat;
use catav_core::geom::Point;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::key_code::KeyCode;
use std::sync::Arc;

/// Something that happens to the cat during a golden scenario.
#[derive(Clone, Debug)]
pub enum GoldenEvent {
    Key(KeyEvent),
    Pointer {
        point: Option<Point>,
        over_cat: bool,
    },
    Activity {
        any: f64,
        keyboard: f64,
    },
    Secure(bool),
    Bedtime(bool),
    Nap,
    DragBegan,
    DragEnded,
    Force(Activity),
    Reconcile(ModifierSet),
    ResetTransient,
    Grab(bool),
    ReduceMotion(bool),
    Stimulus(Arc<dyn Stimulus>),
    /// The person changes a setting (a module switch or option).
    Config(BrainConfig),
}

/// Swift's `[(t: Double, e: GoldenEvent)]`.
pub type Timed = (f64, GoldenEvent);

/// `GoldenScenarios`' event helpers.
pub struct GoldenScenarios;

impl GoldenScenarios {
    /// `tap(code, chars, at: t)`: a key held for 0.07 s.
    pub fn tap(code: KeyCode, chars: &str, t: f64) -> Vec<Timed> {
        Self::tap_held(code, chars, t, 0.07)
    }

    /// `tap(code, chars, at: t, hold: hold)`.
    pub fn tap_held(code: KeyCode, chars: &str, t: f64, hold: f64) -> Vec<Timed> {
        let key = |kind: KeyEventKind, time: f64| {
            let mut e = KeyEvent::new(kind, code, time);
            e.characters = chars.to_string();
            GoldenEvent::Key(e)
        };
        vec![
            (t, key(KeyEventKind::Down, t)),
            (t + hold, key(KeyEventKind::Up, t + hold)),
        ]
    }

    pub fn r#type(text: &str, start: f64, dt: f64) -> Vec<Timed> {
        let mut out: Vec<Timed> = vec![];
        for (i, ch) in text.chars().enumerate() {
            if let Some(code) = DemoKeys::code(ch) {
                out.extend(Self::tap(code, &ch.to_string(), start + (i as f64) * dt));
            }
        }
        out
    }

    pub fn flags(code: KeyCode, down: bool, mods: ModifierSet, t: f64) -> Timed {
        let mut e = KeyEvent::new(KeyEventKind::FlagsChanged { is_down: down }, code, t);
        e.modifiers = mods;
        (t, GoldenEvent::Key(e))
    }

    pub fn strokes(from: f64, to: f64) -> Vec<Timed> {
        let mut out: Vec<Timed> = vec![];
        let mut t = from;
        let mut i = 0;
        while t <= to + 1e-9 {
            let x = if i % 2 == 0 { 86.0 } else { 114.0 };
            out.push((
                t,
                GoldenEvent::Pointer {
                    point: Some(Point::new(x, 52.0)),
                    over_cat: true,
                },
            ));
            t += 0.14;
            i += 1;
        }
        out
    }

    pub fn every(step: f64, from: f64, to: f64, e: GoldenEvent) -> Vec<Timed> {
        let mut out: Vec<Timed> = vec![];
        let mut k = 0;
        while from + (k as f64) * step <= to + 1e-9 {
            out.push((from + (k as f64) * step, e.clone()));
            k += 1;
        }
        out
    }

    pub fn config(change: impl FnOnce(&mut BrainConfig)) -> BrainConfig {
        let mut c = BrainConfig::new();
        change(&mut c);
        c
    }
}

/// `GoldenRunner`'s `apply`.
pub struct GoldenRunner;

impl GoldenRunner {
    pub fn apply(e: &GoldenEvent, t: f64, cat: &mut Cat) {
        match e {
            GoldenEvent::Key(k) => cat.receive(&KeyInput::from_event(k), k.time),
            GoldenEvent::Pointer { point, over_cat } => cat.receive(
                &PointerMoved {
                    point: *point,
                    over_cat: *over_cat,
                },
                t,
            ),
            GoldenEvent::Activity { any, keyboard } => cat.receive(
                &ActivityReport {
                    since_any_input: *any,
                    since_keyboard: *keyboard,
                },
                t,
            ),
            GoldenEvent::Secure(on) => cat.receive(&SecureInputChanged { on: *on }, t),
            GoldenEvent::Bedtime(on) => cat.receive(&BedtimeChanged { on: *on }, t),
            GoldenEvent::Nap => cat.receive(&NapRequested, t),
            GoldenEvent::DragBegan => cat.receive(&DragBegan, t),
            GoldenEvent::DragEnded => cat.receive(&DragEnded, t),
            GoldenEvent::Force(a) => cat.receive(
                &ActivityRequested {
                    activity: a.clone(),
                },
                t,
            ),
            GoldenEvent::Reconcile(m) => cat.receive(&ModifiersReported { modifiers: *m }, t),
            GoldenEvent::ResetTransient => cat.receive(&TransientInputReset, t),
            GoldenEvent::Grab(on) => cat.set_anticipating_grab(*on),
            GoldenEvent::ReduceMotion(on) => cat.set_reduce_motion(*on),
            GoldenEvent::Stimulus(s) => cat.receive(s.as_ref(), t),
            GoldenEvent::Config(c) => cat.brain.set_config(c.clone()),
        }
    }
}
