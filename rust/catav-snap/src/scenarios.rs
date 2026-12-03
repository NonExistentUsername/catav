//! `catsnap/Scenarios.swift`: the scripted scenes catsnap renders, event for event and capture for
//! capture, plus the names `--list` prints.

use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::behavior::senses::stimulus::{
    ActivityReport, ActivityRequested, SecureInputChanged,
};
use catav_core::geom::Point;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::modules::christmas::christmas_module::ChristmasModule;
use catav_core::modules::dozing::dozing_module::DozingModule;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::modules::new_year::fireworks_schedule::FireworksSchedule;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use catav_core::session::CatSession;
use catav_draw::theme::{Accessory, CatTheme, EyeColor, FurColor, KeyboardFinish};
use std::cmp::Ordering;

/// Something that happens to the cat during a scene.
#[derive(Clone)]
pub enum Ev {
    Key(KeyEvent),
    Play(Activity),
    Pointer(Point),
    Secure(bool),
    Activity,
    Video(bool),
    Headphones(bool),
    LocalTime { month: i64, day: i64 },
    Clock { month: i64, day: i64, seconds: f64 },
}

impl Ev {
    pub fn apply(&self, v: &mut CatSession) {
        match self {
            Ev::Key(e) => v.handle(e.clone()),
            Ev::Play(a) => v.receive(&ActivityRequested {
                activity: a.clone(),
            }),
            Ev::Pointer(p) => v.pointer(Some(*p)),
            Ev::Secure(on) => v.receive(&SecureInputChanged { on: *on }),
            Ev::Activity => v.receive(&ActivityReport {
                since_any_input: 0.0,
                since_keyboard: 0.0,
            }),
            Ev::Video(on) => v.receive(&VideoPlayingChanged { on: *on }),
            Ev::Headphones(on) => v.receive(&HeadphonesChanged { on: *on }),
            Ev::LocalTime { month, day } => {
                v.receive(&LocalTime::new(*month, *day, 43200.0, false))
            }
            Ev::Clock {
                month,
                day,
                seconds,
            } => v.receive(&LocalTime::new(*month, *day, *seconds, false)),
        }
    }
}

/// An event at a scene time (Swift's `TimedEv`).
#[derive(Clone)]
pub struct TimedEv {
    pub t: f64,
    pub ev: Ev,
}

fn at(t: f64, ev: Ev) -> TimedEv {
    TimedEv { t, ev }
}

/// A scripted scene: events at times, frames captured at times.
#[derive(Clone)]
pub struct Scenario {
    pub name: String,
    pub events: Vec<TimedEv>,
    pub captures: Vec<f64>,
    pub fps: f64,
    pub config: BrainConfig,
    pub theme: Option<CatTheme>,
}

impl Scenario {
    /// Swift's memberwise initializer with its defaults: no events, 60 fps, the default config
    /// and catsnap's `--theme`.
    pub fn new(name: &str, captures: Vec<f64>) -> Scenario {
        Scenario {
            name: name.to_string(),
            events: vec![],
            captures,
            fps: 60.0,
            config: BrainConfig::new(),
            theme: None,
        }
    }

    /// `sc.events.sorted { $0.t < $1.t }` (stable, as Swift's sort is).
    pub fn sorted_events(&self) -> Vec<TimedEv> {
        let mut events = self.events.clone();
        events.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(Ordering::Equal));
        events
    }
}

/// The names `named` knows, in `Scenarios.swift`'s order.
pub const NAMES: [&str; 31] = [
    "idle",
    "typing",
    "shortcut",
    "enter",
    "deleteSpree",
    "fallAsleep",
    "wake",
    "petting",
    "secure",
    "breakNudge",
    "popcorn",
    "popcornRefill",
    "headphones",
    "headphonesThemed",
    "tea",
    "teaRefill",
    "christmas",
    "christmasShake",
    "newYearFireworks",
    "newYearFinale",
    "holidaySeason",
    "routineEat",
    "routineWash",
    "routineLitter",
    "backlight",
    "backlightLow",
    "dozing",
    "newYearMidnight",
    "newYearGarland",
    "newYearGarlandWarm",
    "popcornEnd",
];

/// Every scene catsnap renders frame by frame: the named ones, `action:<activity>` for each of the
/// standard catalog's activities, and `preview:<module>.<id>` for each preview. (`gallery` writes
/// only a contact sheet and `icon` isn't the cat.)
pub fn list(catalog: &BehaviorCatalog) -> Vec<String> {
    let mut out: Vec<String> = NAMES.iter().map(|n| n.to_string()).collect();
    out.extend(
        catalog
            .activities()
            .iter()
            .map(|a| format!("action:{}", a.name)),
    );
    for module in catalog.modules() {
        for preview in module.previews() {
            out.push(format!("preview:{}.{}", module.id(), preview.id));
        }
    }
    out
}

/// `Scenarios.galleryThemes()`: each fur, each accessory but none, each other eye color, and
/// each other keyboard on ginger, with catsnap's labels. `catav-snap --list-gallery` prints them
/// (as `--theme` arguments) for `scripts/snap-parity.sh`'s `THEMES=gallery`.
pub fn gallery_themes() -> Vec<(String, CatTheme)> {
    let mut out = vec![];
    for fur in FurColor::ALL {
        out.push((
            fur.display_name().to_string(),
            CatTheme {
                fur,
                ..CatTheme::INK
            },
        ));
    }
    for accessory in Accessory::ALL.into_iter().filter(|a| *a != Accessory::None) {
        let theme = CatTheme {
            accessory,
            ..CatTheme::INK
        };
        out.push((accessory.display_name().to_string(), theme));
    }
    for eyes in EyeColor::ALL.into_iter().filter(|e| *e != EyeColor::Gold) {
        out.push((
            format!("{} eyes", eyes.display_name()),
            CatTheme {
                eyes,
                ..CatTheme::INK
            },
        ));
    }
    for keyboard in KeyboardFinish::ALL
        .into_iter()
        .filter(|k| *k != KeyboardFinish::SpaceGray)
    {
        let theme = CatTheme {
            fur: FurColor::Ginger,
            keyboard,
            ..CatTheme::INK
        };
        out.push((keyboard.display_name().to_string(), theme));
    }
    out
}

/// `theme` as catsnap's `--theme fur:eyes:accessory:keyboard` names it.
pub fn theme_arg(theme: &CatTheme) -> String {
    format!(
        "{}:{}:{}:{}",
        theme.fur.raw_value(),
        theme.eyes.raw_value(),
        theme.accessory.raw_value(),
        theme.keyboard.raw_value()
    )
}

/// `KeyEvent(kind:code:characters:time: 0)`.
fn event(kind: KeyEventKind, code: KeyCode, chars: &str, modifiers: ModifierSet) -> KeyEvent {
    KeyEvent {
        characters: chars.to_string(),
        modifiers,
        ..KeyEvent::new(kind, code, 0.0)
    }
}

/// A key down at `t`, up 0.07 s later.
pub fn key(code: KeyCode, chars: &str, t: f64) -> Vec<TimedEv> {
    key_held(code, chars, t, 0.07)
}

pub fn key_held(code: KeyCode, chars: &str, t: f64, hold: f64) -> Vec<TimedEv> {
    vec![
        at(
            t,
            Ev::Key(event(KeyEventKind::Down, code, chars, ModifierSet::EMPTY)),
        ),
        at(
            t + hold,
            Ev::Key(event(KeyEventKind::Up, code, chars, ModifierSet::EMPTY)),
        ),
    ]
}

/// Swift's `type(_:from:every:)`: each character a key, `every` seconds apart (characters without
/// a key still take their time).
pub fn type_text(text: &str, start: f64, every: f64) -> Vec<TimedEv> {
    let mut out = vec![];
    let mut t = start;
    for ch in text.chars() {
        if let Some(code) = DemoKeys::code(ch) {
            out.extend(key(code, &ch.to_string(), t));
        }
        t += every;
    }
    out
}

/// `Swift.stride(from:through:by:)` over doubles. Swift computes the i-th value as one fused
/// multiply-add, `from.addingProduct(Double(i), by)`, rather than adding `by` up, so this does too
/// (the porting rules' "no `mul_add`" is for Swift's plain `a * b + c`, which doesn't fuse).
#[allow(clippy::disallowed_methods)]
pub fn stride_through(from: f64, through: f64, by: f64) -> Vec<f64> {
    let mut out = vec![];
    let mut i = 0u32;
    loop {
        let value = if i == 0 {
            from
        } else {
            f64::from(i).mul_add(by, from)
        };
        let past = if by > 0.0 {
            value >= through
        } else {
            value <= through
        };
        if past {
            if value == through {
                out.push(value);
            }
            return out;
        }
        out.push(value);
        i += 1;
    }
}

/// `Scenarios.stride(_:_:_:)`: `from` to `to` inclusive, give or take rounding.
pub fn stride(from: f64, to: f64, by: f64) -> Vec<f64> {
    stride_through(from, to + 1e-9, by)
}

fn config(edit: impl FnOnce(&mut BrainConfig)) -> BrainConfig {
    let mut c = BrainConfig::new();
    edit(&mut c);
    c
}

fn sleep_delay(seconds: f64) -> BrainConfig {
    config(|c| c.set_sleep_delay(seconds))
}

fn concat(a: Vec<f64>, b: Vec<f64>) -> Vec<f64> {
    a.into_iter().chain(b).collect()
}

/// The scene called `name`, or `None`.
pub fn named(name: &str, catalog: &BehaviorCatalog) -> Option<Scenario> {
    if let Some(activity) = name.strip_prefix("action:")
        && let Some(a) = catalog.activities().iter().find(|a| a.name == activity)
    {
        let d = a.duration + 0.4;
        return Some(Scenario {
            events: vec![at(0.3, Ev::Play(a.clone()))],
            ..Scenario::new(
                name,
                (0..12).map(|i| 0.3 + d * f64::from(i) / 11.0).collect(),
            )
        });
    }
    let sc = Scenario::new;
    let s = match name {
        "idle" => sc(name, stride(0.5, 6.0, 0.5)),
        "typing" => Scenario {
            events: type_text("hello world", 0.5, 0.15),
            ..sc(name, stride(0.5, 2.0, 0.1))
        },
        "shortcut" => Scenario {
            events: vec![
                at(
                    0.5,
                    Ev::Key(KeyEvent::new(
                        KeyEventKind::FlagsChanged { is_down: true },
                        KeyCode::COMMAND,
                        0.0,
                    )),
                ),
                at(
                    1.1,
                    Ev::Key(KeyEvent::new(
                        KeyEventKind::FlagsChanged { is_down: false },
                        KeyCode::COMMAND,
                        0.0,
                    )),
                ),
                at(
                    0.75,
                    Ev::Key(event(
                        KeyEventKind::Down,
                        KeyCode::C,
                        "c",
                        ModifierSet::COMMAND,
                    )),
                ),
                at(
                    0.87,
                    Ev::Key(event(
                        KeyEventKind::Up,
                        KeyCode::C,
                        "c",
                        ModifierSet::COMMAND,
                    )),
                ),
            ],
            ..sc(name, stride(0.4, 1.5, 0.1))
        },
        "enter" => Scenario {
            events: type_text("ok", 0.5, 0.18)
                .into_iter()
                .chain(key(KeyCode::RETURN, "\r", 1.0))
                .collect(),
            ..sc(name, stride(0.9, 1.65, 0.05))
        },
        "deleteSpree" => Scenario {
            events: (0..6)
                .flat_map(|i| key(KeyCode::DELETE, "\u{7f}", 0.5 + f64::from(i) * 0.22))
                .collect(),
            ..sc(name, stride(0.4, 2.6, 0.2))
        },
        "fallAsleep" => Scenario {
            fps: 30.0,
            ..sc(
                name,
                vec![
                    5.0, 40.0, 61.0, 75.0, 100.0, 119.0, 120.6, 121.2, 122.0, 124.0, 128.0, 131.0,
                ],
            )
        },
        "wake" => Scenario {
            events: key(KeyCode::J, "j", 125.5),
            fps: 30.0,
            ..sc(
                name,
                vec![
                    124.0, 125.52, 125.58, 125.64, 125.7, 125.8, 125.95, 126.2, 126.5, 127.0,
                    127.5, 128.0,
                ],
            )
        },
        "petting" => {
            let mut ev = vec![];
            let (mut t, mut i) = (1.0, 0);
            while t < 6.0 {
                let x = if i % 2 == 0 { 86.0 } else { 114.0 };
                ev.push(at(t, Ev::Pointer(Point::new(x, 52.0))));
                t += 0.14;
                i += 1;
            }
            Scenario {
                events: ev,
                ..sc(name, stride(0.5, 6.0, 0.5))
            }
        }
        "secure" => {
            let mut ev = vec![at(0.9, Ev::Secure(true))];
            for t in stride(1.0, 3.0, 0.1) {
                ev.push(at(t, Ev::Activity));
            }
            Scenario {
                events: ev,
                ..sc(name, stride(0.5, 6.5, 0.5))
            }
        }
        "breakNudge" => Scenario {
            events: stride_through(0.5, 6.0, 0.5)
                .into_iter()
                .flat_map(|t| key(KeyCode::A, "a", t))
                .collect(),
            config: config(|c| c.set_break_reminder(Some(3.0))),
            ..sc(name, stride(2.5, 8.0, 0.5))
        },
        // The bucket pops in, then the first bites (the video covers the bites).
        "popcorn" => Scenario {
            events: vec![at(0.5, Ev::Video(true))],
            fps: 30.0,
            ..sc(
                name,
                concat(vec![3.2, 3.5, 3.6, 3.7, 3.8, 4.2], stride(30.5, 32.1, 0.2)),
            )
        },
        // A refill: down behind the keyboard, back up full.
        "popcornRefill" => Scenario {
            events: vec![
                at(0.5, Ev::Video(true)),
                at(6.0, Ev::Play(Activity::refill_popcorn())),
            ],
            fps: 30.0,
            ..sc(name, stride(5.9, 7.3, 0.1))
        },
        // On while idle (the put-on gesture), then off (lift and fade).
        "headphones" | "headphonesThemed" => Scenario {
            events: vec![
                at(1.0, Ev::Headphones(true)),
                at(3.0, Ev::Headphones(false)),
            ],
            fps: 30.0,
            theme: (name == "headphonesThemed").then(|| CatTheme {
                accessory: Accessory::Headphones,
                ..CatTheme::default()
            }),
            ..sc(name, concat(stride(0.9, 2.1, 0.1), stride(3.0, 3.4, 0.1)))
        },
        // A winter date: the mug pops in, then the first sip (the video covers the sip).
        "tea" => Scenario {
            events: vec![
                at(0.1, Ev::LocalTime { month: 12, day: 15 }),
                at(0.5, Ev::Video(true)),
            ],
            fps: 30.0,
            ..sc(
                name,
                concat(vec![3.2, 3.5, 3.6, 3.7, 3.8, 4.2], stride(30.5, 32.7, 0.15)),
            )
        },
        // A refill: down behind the keyboard, back up full.
        "teaRefill" => Scenario {
            events: vec![
                at(0.1, Ev::LocalTime { month: 12, day: 15 }),
                at(0.5, Ev::Video(true)),
                at(6.0, Ev::Play(Activity::refill_tea())),
            ],
            fps: 30.0,
            ..sc(name, stride(5.9, 7.3, 0.1))
        },
        // Christmas Eve: the hat pops on, snow falls and settles.
        "christmas" => Scenario {
            events: vec![at(0.1, Ev::LocalTime { month: 12, day: 24 })],
            fps: 30.0,
            ..sc(name, vec![0.3, 0.45, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
        },
        // The ear caps fill over 10 minutes, then the cat shakes them off.
        "christmasShake" => Scenario {
            fps: 30.0,
            config: config(|c| {
                c.set_sleep_delay(900.0);
                c.modules.set(ChristmasModule::WHEN, 2.0);
            }),
            ..sc(
                name,
                concat(vec![599.5, 599.9], stride(600.05, 600.65, 0.075)),
            )
        },
        // Dec 31 evening: a burst blooms (at 1.5 s), the cat glances up.
        "newYearFireworks" => {
            let night = FireworksSchedule::night(1231);
            let b = night.iter().find(|b| b.time > -14400.0)?;
            Scenario {
                events: vec![at(
                    0.1,
                    Ev::Clock {
                        month: 12,
                        day: 31,
                        seconds: 86400.0 + b.time - 1.4,
                    },
                )],
                fps: 30.0,
                config: sleep_delay(900.0),
                ..sc(name, vec![0.9, 1.3, 1.6, 1.9, 2.3, 2.8, 3.3, 3.9])
            }
        }
        // The last seconds of the year and the first of the next.
        "newYearFinale" => Scenario {
            events: vec![at(
                0.1,
                Ev::Clock {
                    month: 12,
                    day: 31,
                    seconds: 86400.0 - 12.0,
                },
            )],
            fps: 30.0,
            config: sleep_delay(900.0),
            ..sc(name, vec![2.6, 7.6, 10.6, 12.2, 12.9, 13.6, 15.5, 19.0])
        },
        // Christmas and New Year both up (Holiday season): hat, scarf, snow, garland.
        "holidaySeason" => Scenario {
            events: vec![at(0.1, Ev::LocalTime { month: 12, day: 22 })],
            fps: 30.0,
            config: config(|c| {
                c.modules.set(ChristmasModule::WHEN, 1.0);
                c.modules.set(NewYearModule::WHEN, 1.0);
                c.modules.set(NewYearModule::COLORS, 1.0);
            }),
            ..sc(name, vec![1.0, 3.0])
        },
        // A meal from the bowl: looks down, munches, chews and glances up, licks its lips.
        "routineEat" => Scenario {
            events: vec![at(0.5, Ev::Play(Activity::eat_meal()))],
            fps: 30.0,
            config: sleep_delay(3600.0),
            ..sc(name, vec![1.3, 2.3, 4.0, 4.2, 11.0, 12.0, 28.3, 30.2])
        },
        // A thorough wash, both sides, the chest, a slow blink.
        "routineWash" => Scenario {
            events: vec![at(0.5, Ev::Play(Activity::wash()))],
            fps: 30.0,
            config: sleep_delay(3600.0),
            ..sc(name, vec![1.6, 3.4, 3.8, 11.6, 13.4, 21.2, 23.3, 24.7])
        },
        // Glances around, hops down, ear tips peek, puffs of litter, pops up proud.
        "routineLitter" => Scenario {
            events: vec![at(0.5, Ev::Play(Activity::litter_trip()))],
            fps: 30.0,
            config: sleep_delay(3600.0),
            ..sc(name, vec![1.0, 2.3, 4.5, 5.85, 6.0, 6.2, 7.6, 12.0])
        },
        // The keyboard backlight, full or at a quarter (Custom).
        "backlight" | "backlightLow" => Scenario {
            events: type_text("glow", 1.5, 0.3),
            fps: 30.0,
            config: config(|c| {
                c.modules.set(KeyboardBacklightModule::MODE, 2.0);
                c.modules.set(
                    KeyboardBacklightModule::BRIGHTNESS,
                    if name == "backlight" { 1.0 } else { 0.25 },
                );
            }),
            ..sc(name, vec![0.4, 1.0, 1.65, 2.5])
        },
        // After a (shortened) long stretch of typing, nodding off at the keys, then caught napping.
        "dozing" => Scenario {
            events: type_text(&"the quick brown fox ".repeat(15), 1.0, 0.25),
            fps: 30.0,
            config: config(|c| {
                c.modules.set(DozingModule::AFTER, 60.0);
                c.set_break_reminder(None);
            }),
            ..sc(name, vec![58.0, 61.5, 63.0, 64.5, 66.0, 68.0, 76.6, 77.2])
        },
        // The countdown on the number row, then the finale and the sparkler.
        "newYearMidnight" => Scenario {
            events: vec![at(
                0.1,
                Ev::Clock {
                    month: 12,
                    day: 31,
                    seconds: 86400.0 - 14.0,
                },
            )],
            fps: 30.0,
            config: sleep_delay(900.0),
            ..sc(name, vec![4.6, 8.1, 13.6, 14.6, 15.4, 16.6, 19.0, 22.5])
        },
        // Dec 28: classic chase, or warm white twinkle.
        "newYearGarland" | "newYearGarlandWarm" => {
            let classic = name == "newYearGarland";
            Scenario {
                events: vec![at(0.1, Ev::LocalTime { month: 12, day: 28 })],
                fps: 30.0,
                config: config(|c| {
                    c.modules
                        .set(NewYearModule::COLORS, if classic { 0.0 } else { 1.0 });
                    c.modules
                        .set(NewYearModule::LIGHT_MODE, if classic { 4.0 } else { 2.0 });
                }),
                ..sc(name, vec![0.5, 0.65, 0.8, 0.95, 1.1, 1.25, 1.4, 1.55])
            }
        }
        // The video stops; 20 s later the bucket slides away.
        "popcornEnd" => Scenario {
            events: vec![at(0.5, Ev::Video(true)), at(5.0, Ev::Video(false))],
            fps: 30.0,
            ..sc(name, stride(24.8, 25.6, 0.1))
        },
        _ => return None,
    };
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_a_scenario_and_list_starts_with_them() {
        let catalog = BehaviorCatalog::standard();
        for name in NAMES {
            let s = named(name, &catalog).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(s.name, name);
            assert!(!s.captures.is_empty(), "{name}");
        }
        assert!(named("action:nope", &catalog).is_none());
        assert!(named("gallery", &catalog).is_none());
        let list = list(&catalog);
        assert_eq!(&list[..31], &NAMES.map(String::from)[..]);
        assert_eq!(list.len(), 31 + 18 + 42);
    }

    /// Values printed by Swift's `Array(stride(from:through:by:))` (bit patterns), where adding
    /// `by` up or a plain `from + i * by` would differ in the last place.
    #[test]
    fn stride_fuses_like_swift() {
        let s = stride(0.5, 2.0, 0.1);
        assert_eq!(s.len(), 16);
        assert_eq!(s[7].to_bits(), 4608083138725491507);
        assert_eq!(s[9].to_bits(), 4608983858650965607);
        let s = stride(1.0, 3.0, 0.1);
        assert_eq!(s.len(), 21);
        assert_eq!(s[14].to_bits(), 4612586738352862003);
        assert_eq!(s[19].to_bits(), 4613712638259704627);
        assert_eq!(stride(600.05, 600.65, 0.075).len(), 9);
        assert_eq!(stride_through(0.5, 6.0, 0.5).len(), 12);
        assert_eq!(stride(0.5, 6.0, 0.5).last(), Some(&6.0));
    }

    #[test]
    fn actions_capture_twelve_frames_over_the_activity() {
        let catalog = BehaviorCatalog::standard();
        let s = named("action:wave", &catalog).unwrap();
        let wave = catalog
            .activities()
            .iter()
            .find(|a| a.name == "wave")
            .unwrap();
        assert_eq!(s.captures.len(), 12);
        assert_eq!(s.captures[0], 0.3);
        assert_eq!(s.captures[11], 0.3 + (wave.duration + 0.4) * 11.0 / 11.0);
        assert_eq!(s.events.len(), 1);
        assert_eq!(s.events[0].t, 0.3);
    }

    #[test]
    fn events_sort_stably_by_time() {
        let catalog = BehaviorCatalog::standard();
        let s = named("shortcut", &catalog).unwrap();
        let times: Vec<f64> = s.sorted_events().iter().map(|e| e.t).collect();
        assert_eq!(times, [0.5, 0.75, 0.87, 1.1]);
        // No scene has two events at once, so the sort's stability never decides an order.
        for name in NAMES {
            let s = named(name, &catalog).unwrap();
            let times: Vec<f64> = s.sorted_events().iter().map(|e| e.t).collect();
            assert!(times.windows(2).all(|w| w[0] < w[1]), "{name}: {times:?}");
        }
    }
}
