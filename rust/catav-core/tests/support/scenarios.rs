//! `GoldenScenarios.all`: the 20 scripted scenes, same names, order, configs, durations, fps and
//! events as the Swift harness.

use super::events::{GoldenEvent, GoldenScenarios, Timed};
use super::standard_activity;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::geom::Point;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::key_code::KeyCode;

/// A scripted scene played through the brain and animator with fixed seeds.
pub struct GoldenScenario {
    pub name: &'static str,
    pub config: BrainConfig,
    pub duration: f64,
    pub fps: f64,
    pub events: Vec<Timed>,
}

impl GoldenScenario {
    /// Swift's memberwise initializer with `config: BrainConfig()`, `fps: 30`, `events: []`.
    fn new(name: &'static str, duration: f64) -> GoldenScenario {
        GoldenScenario {
            name,
            config: BrainConfig::new(),
            duration,
            fps: 30.0,
            events: vec![],
        }
    }

    fn with_config(mut self, config: BrainConfig) -> GoldenScenario {
        self.config = config;
        self
    }

    fn with_fps(mut self, fps: f64) -> GoldenScenario {
        self.fps = fps;
        self
    }

    fn with_events(mut self, events: Vec<Timed>) -> GoldenScenario {
        self.events = events;
        self
    }

    /// The scenarios' names, in `GoldenScenarios.all`'s order, without building any of them.
    pub fn names() -> Vec<&'static str> {
        TABLE.iter().map(|(n, _)| *n).collect()
    }

    /// Builds one scenario. Some need activities from modules not ported yet, so they are built
    /// on demand, not all at once.
    pub fn by_name(name: &str) -> GoldenScenario {
        let (_, build) = TABLE
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap_or_else(|| panic!("no scenario {name}"));
        build()
    }

    /// `GoldenScenarios.all`.
    pub fn all() -> Vec<GoldenScenario> {
        TABLE.iter().map(|(_, build)| build()).collect()
    }
}

type Builder = fn() -> GoldenScenario;

const TABLE: [(&str, Builder); 20] = [
    ("typing", typing),
    ("zone", zone),
    ("deleteAndReturn", delete_and_return),
    ("shortcutHold", shortcut_hold),
    ("sleepAndKeyWake", sleep_and_key_wake),
    ("sleepAndPointerWake", sleep_and_pointer_wake),
    ("napNow", nap_now),
    ("petting", petting),
    ("secureInput", secure_input),
    ("breakReminder", break_reminder),
    ("drag", drag),
    ("forcedWave", forced_wave),
    ("forcedWhileAsleep", forced_while_asleep),
    ("bedtimeIdle", bedtime_idle),
    ("drowsyActions", drowsy_actions),
    ("reactionsOffPaused", reactions_off_paused),
    ("interruptions", interruptions),
    ("togglesMidState", toggles_mid_state),
    ("idleLong", idle_long),
    ("resetTransient", reset_transient),
];

fn key(kind: KeyEventKind, code: KeyCode, chars: &str, mods: ModifierSet, t: f64) -> GoldenEvent {
    let mut e = KeyEvent::new(kind, code, t);
    e.characters = chars.to_string();
    e.modifiers = mods;
    GoldenEvent::Key(e)
}

fn key_repeat(
    code: KeyCode,
    is_repeat: bool,
    chars: &str,
    mods: ModifierSet,
    t: f64,
) -> GoldenEvent {
    let mut e = KeyEvent::new(KeyEventKind::Down, code, t);
    e.is_repeat = is_repeat;
    e.characters = chars.to_string();
    e.modifiers = mods;
    GoldenEvent::Key(e)
}

fn pointer(x: f64, y: f64, over_cat: bool) -> GoldenEvent {
    GoldenEvent::Pointer {
        point: Some(Point::new(x, y)),
        over_cat,
    }
}

fn typing() -> GoldenScenario {
    GoldenScenario::new("typing", 4.0).with_events(GoldenScenarios::r#type(
        "hello world",
        0.5,
        0.12,
    ))
}

fn zone() -> GoldenScenario {
    let mut out: Vec<Timed> = vec![];
    let letters: Vec<char> = "abcdefghijklmnopqrstuvwxyz".chars().collect();
    let mut k = 0usize;
    while 0.2 + (k as f64) * 0.1 <= 8.0 + 1e-9 {
        let ch = letters[k % letters.len()];
        out.extend(GoldenScenarios::tap_held(
            DemoKeys::code(ch).unwrap(),
            &ch.to_string(),
            0.2 + (k as f64) * 0.1,
            0.05,
        ));
        k += 1;
    }
    GoldenScenario::new("zone", 10.0).with_events(out)
}

fn delete_and_return() -> GoldenScenario {
    let mut out: Vec<Timed> = vec![];
    for i in 0..6 {
        out.extend(GoldenScenarios::tap(
            KeyCode::DELETE,
            "\u{7f}",
            0.5 + (i as f64) * 0.2,
        ));
    }
    out.extend(GoldenScenarios::tap(KeyCode::RETURN, "\r", 2.0));
    GoldenScenario::new("deleteAndReturn", 4.0).with_events(out)
}

fn shortcut_hold() -> GoldenScenario {
    let cmd = ModifierSet::COMMAND;
    let shift = ModifierSet::SHIFT;
    let none = ModifierSet::EMPTY;
    GoldenScenario::new("shortcutHold", 3.0).with_events(vec![
        GoldenScenarios::flags(KeyCode::COMMAND, true, cmd, 0.5),
        (0.7, key(KeyEventKind::Down, KeyCode::C, "c", cmd, 0.7)),
        (0.8, key(KeyEventKind::Up, KeyCode::C, "c", cmd, 0.8)),
        GoldenScenarios::flags(KeyCode::COMMAND, false, none, 1.1),
        GoldenScenarios::flags(KeyCode::LEFT_SHIFT, true, shift, 1.5),
        (1.6, key_repeat(KeyCode::A, false, "A", shift, 1.6)),
        (1.7, key_repeat(KeyCode::A, true, "A", shift, 1.7)),
        (1.8, key_repeat(KeyCode::A, true, "A", shift, 1.8)),
        (2.0, GoldenEvent::Reconcile(none)),
    ])
}

fn sleep_and_key_wake() -> GoldenScenario {
    GoldenScenario::new("sleepAndKeyWake", 24.0)
        .with_config(GoldenScenarios::config(|c| c.set_sleep_delay(12.0)))
        .with_events(GoldenScenarios::tap(KeyCode::J, "j", 20.0))
}

fn sleep_and_pointer_wake() -> GoldenScenario {
    let events = (0..=10)
        .map(|i| {
            let i = i as f64;
            (18.0 + i * 0.1, pointer(90.0 + i * 2.0, 50.0, true))
        })
        .collect();
    GoldenScenario::new("sleepAndPointerWake", 22.0)
        .with_config(GoldenScenarios::config(|c| c.set_sleep_delay(12.0)))
        .with_events(events)
}

fn nap_now() -> GoldenScenario {
    let mut out: Vec<Timed> = vec![(1.0, GoldenEvent::Nap)];
    out.extend((0..=10).map(|i| {
        let i = i as f64;
        (2.0 + i * 0.1, pointer(10.0 + i * 3.0, 160.0, false))
    }));
    out.extend(GoldenScenarios::tap(KeyCode::K, "k", 5.0));
    GoldenScenario::new("napNow", 7.0).with_events(out)
}

fn petting() -> GoldenScenario {
    GoldenScenario::new("petting", 8.0).with_events(GoldenScenarios::strokes(1.0, 5.0))
}

fn secure_input() -> GoldenScenario {
    let mut out: Vec<Timed> = vec![
        GoldenScenarios::flags(KeyCode::LEFT_SHIFT, true, ModifierSet::SHIFT, 0.5),
        (1.0, GoldenEvent::Secure(true)),
    ];
    out.extend(GoldenScenarios::every(
        0.25,
        1.0,
        3.0,
        GoldenEvent::Activity {
            any: 0.0,
            keyboard: 0.0,
        },
    ));
    out.push((4.0, GoldenEvent::Secure(false)));
    GoldenScenario::new("secureInput", 6.0).with_events(out)
}

fn break_reminder() -> GoldenScenario {
    let mut out: Vec<Timed> = vec![];
    let mut k = 0;
    while 0.5 + (k as f64) * 0.5 <= 6.0 + 1e-9 {
        out.extend(GoldenScenarios::tap(
            KeyCode::A,
            "a",
            0.5 + (k as f64) * 0.5,
        ));
        k += 1;
    }
    GoldenScenario::new("breakReminder", 40.0)
        .with_config(GoldenScenarios::config(|c| c.set_break_reminder(Some(3.0))))
        .with_events(out)
}

fn drag() -> GoldenScenario {
    GoldenScenario::new("drag", 4.0).with_events(vec![
        (0.5, GoldenEvent::Grab(true)),
        (1.0, GoldenEvent::DragBegan),
        (1.1, GoldenEvent::Grab(false)),
        (2.5, GoldenEvent::DragEnded),
    ])
}

fn forced_wave() -> GoldenScenario {
    GoldenScenario::new("forcedWave", 4.0)
        .with_events(vec![(1.0, GoldenEvent::Force(standard_activity("wave")))])
}

fn forced_while_asleep() -> GoldenScenario {
    GoldenScenario::new("forcedWhileAsleep", 20.0)
        .with_config(GoldenScenarios::config(|c| c.set_sleep_delay(6.0)))
        .with_events(vec![
            (6.0, GoldenEvent::Force(standard_activity("wave"))),
            (10.0, GoldenEvent::Nap),
            (11.0, GoldenEvent::Force(standard_activity("groom"))),
            (16.0, GoldenEvent::Force(standard_activity("wave"))),
        ])
}

fn bedtime_idle() -> GoldenScenario {
    // Bedtime halves the idle-activity interval and the sleep delays (drowsy 30 s, asleep 60 s).
    GoldenScenario::new("bedtimeIdle", 65.0)
        .with_fps(10.0)
        .with_events(vec![(0.0, GoldenEvent::Bedtime(true))])
}

fn drowsy_actions() -> GoldenScenario {
    // Idle actions picked while drowsy (sleepy weighting): drowsy from 40 s, asleep at 80 s.
    GoldenScenario::new("drowsyActions", 70.0)
        .with_config(GoldenScenarios::config(|c| c.set_sleep_delay(80.0)))
        .with_fps(10.0)
}

fn reactions_off_paused() -> GoldenScenario {
    let mut out: Vec<Timed> = vec![];
    for i in 0..6 {
        out.extend(GoldenScenarios::tap(
            KeyCode::DELETE,
            "\u{7f}",
            0.5 + (i as f64) * 0.2,
        ));
    }
    out.extend(GoldenScenarios::r#type("abc", 2.0, 0.15));
    GoldenScenario::new("reactionsOffPaused", 4.0)
        .with_config(GoldenScenarios::config(|c| {
            c.set_reactions_enabled(false);
            c.mirroring_paused = true;
        }))
        .with_events(out)
}

fn interruptions() -> GoldenScenario {
    // A key lands during the first idle activity (tailCurl, 4.0-6.4 s); strokes land during the
    // second (stretch, from 17.13 s).
    let mut out = GoldenScenarios::tap(KeyCode::A, "a", 5.0);
    out.extend(GoldenScenarios::strokes(17.5, 17.5 + 2.0));
    out.extend(GoldenScenarios::tap(KeyCode::J, "j", 17.5 + 2.5));
    GoldenScenario::new("interruptions", 30.0).with_events(out)
}

fn toggles_mid_state() -> GoldenScenario {
    let mut out = GoldenScenarios::strokes(1.0, 3.0);
    out.extend([
        (2.0, GoldenEvent::ReduceMotion(true)),
        (4.0, GoldenEvent::Bedtime(true)),
        (12.0, GoldenEvent::ReduceMotion(false)),
    ]);
    GoldenScenario::new("togglesMidState", 16.0)
        .with_config(GoldenScenarios::config(|c| c.set_sleep_delay(10.0)))
        .with_events(out)
}

fn idle_long() -> GoldenScenario {
    GoldenScenario::new("idleLong", 40.0)
}

fn reset_transient() -> GoldenScenario {
    GoldenScenario::new("resetTransient", 2.0).with_events(vec![
        GoldenScenarios::flags(KeyCode::LEFT_SHIFT, true, ModifierSet::SHIFT, 0.5),
        (1.0, GoldenEvent::ResetTransient),
    ])
}
