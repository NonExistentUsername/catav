//! A module-trace scenario: what it plays, and the subjects its trace must and must not show.

use super::support::events::{GoldenEvent, GoldenScenarios, Timed};
use super::support::trace::module_trace;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::behavior::senses::stimulus::Stimulus;
use catav_core::cat::Cat;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::music::music_fact::{AudioActivity, AudioActivityChanged};
use std::fmt;
use std::sync::Arc;

/// Something a trace line can show.
pub enum Subject {
    Mode(Mode),
    Activity(Activity),
    Gesture(Gesture),
    Prop(PropID),
    Why(&'static str),
    Redirect(Activity),
    /// Any one of these.
    Any(Vec<Subject>),
    /// The subject, on lines whose time is after `from` and before `to` (both exclusive).
    Between(f64, f64, Box<Subject>),
}

impl Subject {
    /// Whether `line` shows this subject, in the place the line format puts it.
    pub fn found_in(&self, line: &str) -> bool {
        let (golden, suffix) = line.split_once(" | ").unwrap_or((line, ""));
        let tokens: Vec<&str> = golden.split(' ').collect();
        let words: Vec<&str> = suffix.split(' ').collect();
        let follows =
            |word: &str, name: &str| words.windows(2).any(|w| w[0] == word && w[1] == name);
        match self {
            Subject::Mode(m) => tokens.get(1) == Some(&m.to_string().as_str()),
            Subject::Activity(a) => tokens.get(2) == Some(&a.to_string().as_str()),
            Subject::Gesture(g) => tokens
                .get(3)
                .is_some_and(|t| t.split(',').any(|n| n == g.to_string())),
            Subject::Prop(id) => {
                let start = format!("{id}=");
                words.iter().any(|w| w.starts_with(&start))
            }
            Subject::Why(c) => follows("why", c),
            Subject::Redirect(a) => follows("redirect", &a.to_string()),
            Subject::Any(all) => all.iter().any(|s| s.found_in(line)),
            Subject::Between(from, to, s) => {
                let t: f64 = tokens[0].parse().unwrap_or(f64::NAN);
                *from < t && t < *to && s.found_in(line)
            }
        }
    }
}

impl fmt::Display for Subject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Subject::Mode(m) => write!(f, "mode {m}"),
            Subject::Activity(a) => write!(f, "activity {a}"),
            Subject::Gesture(g) => write!(f, "gesture {g}"),
            Subject::Prop(id) => write!(f, "prop {id}"),
            Subject::Why(c) => write!(f, "why {c}"),
            Subject::Redirect(a) => write!(f, "redirect {a}"),
            Subject::Any(all) => {
                let names: Vec<String> = all.iter().map(|s| s.to_string()).collect();
                write!(f, "any of ({})", names.join(", "))
            }
            Subject::Between(from, to, s) => write!(f, "{s} between {from} s and {to} s"),
        }
    }
}

/// A module stimulus as a golden event.
pub fn sense(stimulus: impl Stimulus) -> GoldenEvent {
    GoldenEvent::Stimulus(Arc::new(stimulus))
}

/// Fixed text to type, at a steady pace, without ever typing anyone's words.
pub const PANGRAM: &str = "the quick brown fox jumps over the lazy dog ";

/// A music app starts playing.
pub fn music_app() -> GoldenEvent {
    sense(AudioActivityChanged {
        activity: AudioActivity {
            music_app: true,
            browser: false,
            microphone: false,
        },
    })
}

/// A shortcut: the modifier goes down at `t`, `code` is pressed and released at `t + 0.1` and
/// `t + 0.2`, and the modifier goes up at `t + 0.3`.
pub fn shortcut(
    modifier_key: KeyCode,
    modifiers: ModifierSet,
    code: KeyCode,
    chars: &str,
    t: f64,
) -> Vec<Timed> {
    let key = |kind: KeyEventKind, time: f64| {
        let mut e = KeyEvent::new(kind, code, time);
        e.characters = chars.to_string();
        e.modifiers = modifiers;
        (time, GoldenEvent::Key(e))
    };
    vec![
        GoldenScenarios::flags(modifier_key, true, modifiers, t),
        key(KeyEventKind::Down, t + 0.1),
        key(KeyEventKind::Up, t + 0.2),
        GoldenScenarios::flags(modifier_key, false, ModifierSet::EMPTY, t + 0.3),
    ]
}

/// Amsterdam on June 21, at `seconds_into_day`.
pub fn amsterdam(seconds_into_day: f64) -> LocalTime {
    LocalTime {
        month: 6,
        day: 21,
        seconds_into_day,
        southern: false,
        utc_offset: 7200.0,
        zone_latitude: Some(52.37),
        zone_longitude: Some(4.90),
        daylight_saving: true,
    }
}

/// A tap of `code` at `from`, then every `step` seconds while the time is at most `to`.
pub fn taps_every(code: KeyCode, chars: &str, from: f64, to: f64, step: f64) -> Vec<Timed> {
    let mut out: Vec<Timed> = vec![];
    let mut k = 0;
    while from + (k as f64) * step <= to + 1e-9 {
        out.extend(GoldenScenarios::tap(code, chars, from + (k as f64) * step));
        k += 1;
    }
    out
}

pub struct ModuleScenario {
    pub catalog: Arc<BehaviorCatalog>,
    pub layout: PhysicalLayout,
    pub config: BrainConfig,
    pub duration: f64,
    pub fps: f64,
    pub events: Vec<Timed>,
    /// What the trace must show.
    pub shows: Vec<Subject>,
    /// What the trace must not show.
    pub lacks: Vec<Subject>,
    /// What the scene is expected to show but does not today, each with its reason.
    pub exceptions: Vec<&'static str>,
}

impl ModuleScenario {
    pub fn new(duration: f64, fps: f64) -> ModuleScenario {
        ModuleScenario {
            catalog: BehaviorCatalog::standard(),
            layout: PhysicalLayout::Ansi,
            config: BrainConfig::new(),
            duration,
            fps,
            events: vec![],
            shows: vec![],
            lacks: vec![],
            exceptions: vec![],
        }
    }

    pub fn with_events(mut self, events: Vec<Timed>) -> ModuleScenario {
        self.events = events;
        self
    }

    pub fn with_config(mut self, config: BrainConfig) -> ModuleScenario {
        self.config = config;
        self
    }

    pub fn showing(mut self, shows: Vec<Subject>) -> ModuleScenario {
        self.shows.extend(shows);
        self
    }

    pub fn lacking(mut self, lacks: Vec<Subject>) -> ModuleScenario {
        self.lacks.extend(lacks);
        self
    }

    /// Declares that the scene does not show something it would be expected to, and why.
    pub fn excepting(mut self, reason: &'static str) -> ModuleScenario {
        self.exceptions.push(reason);
        self
    }

    pub fn trace(&self) -> String {
        module_trace(
            Cat::new(
                KeyboardGeometry::make(self.layout),
                self.config.clone(),
                42,
                0.0,
                self.catalog.clone(),
            ),
            &self.events,
            self.fps,
            self.duration,
        )
    }

    /// What is wrong with `trace`: a subject it must show but doesn't, then one it must not
    /// show but does (with the time of the first line that has it).
    pub fn problems(&self, trace: &str) -> Vec<String> {
        let mut out = vec![];
        for s in &self.shows {
            if !trace.split('\n').any(|l| s.found_in(l)) {
                out.push(format!("never shows {s}"));
            }
        }
        for s in &self.lacks {
            if let Some(l) = trace.split('\n').find(|l| s.found_in(l)) {
                let t = l.split(' ').next().unwrap_or_default();
                out.push(format!("shows {s} at {t}"));
            }
        }
        out
    }
}

/// `base` with `module` switched on or off and every other setting kept, as a whole config.
pub fn switched(base: &BrainConfig, module: ModuleID, on: bool) -> BrainConfig {
    let mut config = base.clone();
    config.modules.set_on(module, on);
    config
}
