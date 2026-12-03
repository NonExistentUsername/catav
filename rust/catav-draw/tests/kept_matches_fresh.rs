//! A renderer kept for a long run and one made fresh at the same state draw equal display lists.
//!
//! The app keeps one `Renderer` for as long as the cat is shown, and the renderer keeps parts of
//! its display list from frame to frame: `CatRenderer`'s kept parts (the look, the shadows, the
//! eyes and lids, the shared child lists), `KeyboardLayers`' container by its version and each
//! cap by its look, and the props' own (the garland's bulbs and strand, the settled snow's drift,
//! the headphones' look, the Z's nodes). Each run here changes what is drawn mid-run, as the
//! person does in Settings and as the day does: the theme (furs, eyes, accessories, finishes,
//! Increase Contrast), the key labels, the width, ANSI/ISO/JIS, the local time (night, Christmas,
//! New Year), the backlight's level, headphones, and the three option sets (parity, on screen,
//! on screen with Core Animation). At sampled frames a renderer made at the start already looking
//! as the kept one looks at that frame, fed the same frames, and asked for its display list there
//! for the first time, must give a list equal to the kept one's.
//!
//! What "the same state" takes. Drawing state that is history by design follows the frames, not
//! the look, so the fresh renderer sees every frame from the start (the same session, the same
//! pop-ups) and each keyboard change the kept one sees (a new keyboard drops the props' drawings:
//! the settled snow's drift starts over, the backlight's easing too), as a change to the keyboard
//! it already has. So the backlight's smoothing is not left out: both renderers ease through the
//! same levels, and the keyboard's hysteresis on them is compared too. A width change is history
//! too: it sets every key's label to the width's opacity, a held key's as well (1.0.0's
//! `setLabelOpacity`; a key pressed after it shows its label whole), so the fresh renderers are
//! laid out again, at their own width, where the kept one is. What is left out:
//! - On screen, a pop-up bubble, a Z and a key's release fade keep the colors, size and place
//!   they were made with, as Core Animation's layers do, and the fresh renderer made them in its
//!   look from the start: frames within [`SETTLE`] of a theme, width or keyboard change aren't
//!   sampled on screen. Under `render(in:)` (parity) none of them is drawn, and those frames are.
//! - Before a keyboard change the fresh renderer draws the session's keys on the keyboard it is
//!   made with. Only letters and the space are typed, which every layout has, so each pop-up
//!   pops (and numbers its bubble) in both renderers.
//!
//! Debug builds check every memo hit against a fresh build (`Memo::get`); these tests compare the
//! outputs, so they hold, and fail, the same in release builds (`cargo test --release`).

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::geom::Rect;
use catav_core::input::key_event::{KeyEvent, KeyEventKind};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::christmas::christmas_module::ChristmasModule;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::modules::keyboard_backlight::keyboard_backlight_changed::KeyboardBacklightChanged;
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use catav_core::modules::night_eyes::night_eyes_module::NightEyesModule;
use catav_core::session::CatSession;
use catav_draw::display_list::Node;
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::{Accessory, CatTheme, EyeColor, FurColor, KeyboardFinish};
use std::collections::{BTreeMap, BTreeSet};

const FPS: f64 = 30.0;

/// On screen, how long after a theme, width or keyboard change what was made before it (a Z
/// lasts 2.6 s, a bubble 0.9 s, a fade 0.22 s) is gone.
const SETTLE: f64 = 3.0;

/// `render(in:)`'s picture: `catav-snap` and the parity reference.
const PARITY: RenderOptions = RenderOptions {
    on_screen: false,
    text: true,
    core_animation: false,
};

/// On screen, every frame posed: a rasterizer's (phase 4).
const ON_SCREEN: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: false,
};

/// On screen with Core Animation running the Z's: the Mac app's.
const APP: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: true,
};

/// The key labels of an input source.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Labels {
    Us,
    Azerty,
    Qwertz,
}

impl Labels {
    fn map(self) -> BTreeMap<KeyCode, String> {
        let pairs: &[(KeyCode, &str)] = match self {
            Labels::Us => &[],
            Labels::Azerty => &[
                (KeyCode::Q, "A"),
                (KeyCode::A, "Q"),
                (KeyCode::W, "Z"),
                (KeyCode::Z, "W"),
                (KeyCode::M, ","),
                (KeyCode::SEMICOLON, "M"),
            ],
            Labels::Qwertz => &[(KeyCode::Y, "Z"), (KeyCode::Z, "Y"), (KeyCode::MINUS, "ß")],
        };
        pairs.iter().map(|(k, s)| (*k, s.to_string())).collect()
    }
}

/// What the shell sets on the renderer.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Look {
    theme: CatTheme,
    labels: Labels,
    /// The view's width in points (the height follows the canvas).
    width: f64,
    layout: PhysicalLayout,
    options: RenderOptions,
}

impl Look {
    const START: Look = Look {
        theme: CatTheme::INK,
        labels: Labels::Us,
        width: 240.0,
        layout: PhysicalLayout::Ansi,
        options: PARITY,
    };

    fn renderer(&self, catalog: &BehaviorCatalog) -> Renderer {
        let mut r = Renderer::new(self.theme, KeyboardGeometry::make(self.layout), catalog);
        r.set_labels(self.labels.map());
        r.layout(bounds(self.width), 2.0);
        r
    }
}

fn bounds(width: f64) -> Rect {
    Rect::new(0.0, 0.0, width, width * 172.0 / 200.0)
}

fn theme(
    fur: FurColor,
    eyes: EyeColor,
    accessory: Accessory,
    keyboard: KeyboardFinish,
    increase_contrast: bool,
) -> CatTheme {
    CatTheme {
        fur,
        eyes,
        accessory,
        keyboard,
        increase_contrast,
    }
}

/// Something that happens during a run.
#[derive(Clone, Copy)]
enum Ev {
    // The look.
    Theme(CatTheme),
    Labels(Labels),
    Width(f64),
    Layout(PhysicalLayout),
    Options(RenderOptions),
    // The session.
    Key(KeyEventKind, KeyCode, char),
    /// Month, day, seconds into the day.
    Clock(i64, i64, f64),
    Backlight(Option<f64>),
    Headphones(bool),
    Settings(fn(&mut BrainConfig)),
}

impl Ev {
    /// Whether it changes how a bubble, a Z or a fade is made on screen.
    fn unsettles(&self) -> bool {
        matches!(self, Ev::Theme(_) | Ev::Width(_) | Ev::Layout(_))
    }
}

/// Each character a key, `every` seconds apart, held 0.07 s.
fn typing(text: &str, start: f64, every: f64) -> Vec<(f64, Ev)> {
    let mut out = vec![];
    for (i, ch) in text.chars().enumerate() {
        let code = DemoKeys::code(ch).expect("a key");
        assert!(
            ch == ' ' || ch.is_ascii_lowercase(),
            "only keys every layout has"
        );
        let t = start + every * i as f64;
        out.push((t, Ev::Key(KeyEventKind::Down, code, ch)));
        out.push((t + 0.07, Ev::Key(KeyEventKind::Up, code, ch)));
    }
    out
}

struct Script {
    config: BrainConfig,
    start: Look,
    events: Vec<(f64, Ev)>,
    end: f64,
    /// Seconds sampled besides the first frames after each event that isn't a key, and the
    /// frame [`SETTLE`] after it.
    samples: Vec<f64>,
}

/// `from`, `from + by`, … up to `to`.
fn stride(from: f64, to: f64, by: f64) -> Vec<f64> {
    (0..)
        .map(|i| from + by * f64::from(i))
        .take_while(|&t| t <= to)
        .collect()
}

/// The first frame at or after `t` (events at `t` happen before it is stepped).
fn frame_of(t: f64) -> usize {
    (t * FPS - 1e-9).ceil() as usize
}

/// What a run compared, and what the frames it compared showed.
#[derive(Debug, Default)]
struct Compared {
    frames: usize,
    /// On screen, frames left out for being within `SETTLE` of a theme, width or keyboard change.
    unsettled: usize,
    /// Frames compared by option set (`on_screen`, `core_animation`).
    by_options: BTreeMap<(bool, bool), usize>,
    /// The names of the nodes drawn, and what the kept renderer showed: `night`, `backlight`,
    /// `lit keys`, `key down`, `theme neck hidden`.
    seen: BTreeSet<&'static str>,
}

impl Compared {
    /// Each option set was compared, and each of `shown` was in a compared frame.
    fn covered(&self, shown: &[&str]) {
        for options in [(false, false), (true, false), (true, true)] {
            let n = self.by_options.get(&options).copied().unwrap_or(0);
            assert!(
                n >= 10,
                "only {n} frames compared with {options:?}: {self:?}"
            );
        }
        for name in shown {
            assert!(self.seen.contains(name), "no compared frame shows {name}");
        }
    }

    fn observe(&mut self, kept: &Renderer, options: RenderOptions) {
        self.frames += 1;
        *self
            .by_options
            .entry((options.on_screen, options.core_animation))
            .or_default() += 1;
        names(&kept.display_list().root, &mut self.seen);
        let cat = kept.cat();
        for (shown, name) in [
            (cat.night_amount() > 0.0, "night"),
            (cat.keyboard_backlight() > 0.0, "backlight"),
            (!cat.lit_keys().is_empty(), "lit keys"),
            (!cat.down_keys().is_empty(), "key down"),
            (!cat.theme_neck_shown(), "theme neck hidden"),
        ] {
            if shown {
                self.seen.insert(name);
            }
        }
    }
}

fn names(node: &Node, out: &mut BTreeSet<&'static str>) {
    out.insert(node.id().0);
    if let Node::Group { children, .. } = node {
        for c in children.iter() {
            names(c, out);
        }
    }
}

/// Runs `script` with a kept renderer, drawn every frame as the app draws it, and compares it at
/// each sampled frame with a fresh one made at the start in the look of that frame.
fn run(script: Script) -> Compared {
    let catalog = BehaviorCatalog::standard();
    let mut events = script.events;
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let last = frame_of(script.end);

    // The look at each frame, and the last frame a theme, width or keyboard change came in.
    let mut looks = Vec::with_capacity(last + 1);
    let mut unsettled_at = Vec::with_capacity(last + 1);
    let (mut look, mut since, mut e) = (script.start, None, 0);
    for i in 0..=last {
        while e < events.len() && frame_of(events[e].0) <= i {
            let ev = &events[e].1;
            change_look(&mut look, ev);
            if ev.unsettles() {
                since = Some(i);
            }
            e += 1;
        }
        looks.push(look);
        unsettled_at.push(since);
    }
    let settle = frame_of(SETTLE);
    let mut samples: BTreeSet<usize> = script.samples.iter().map(|&t| frame_of(t)).collect();
    for (t, ev) in &events {
        if !matches!(ev, Ev::Key(..)) {
            let at = frame_of(*t);
            samples.extend([at, at + 1, at + 2, at + settle]);
        }
    }
    let mut compared = Compared::default();
    samples.retain(|&k| {
        let within = (1..=last).contains(&k);
        let i = k.min(last);
        let settled = !looks[i].options.on_screen
            || unsettled_at[i].is_none_or(|changed: usize| k - changed >= settle);
        if within && !settled {
            compared.unsettled += 1;
        }
        within && settled
    });

    let mut fresh: Vec<(usize, Renderer)> = samples
        .iter()
        .map(|&k| (k, looks[k].renderer(&catalog)))
        .collect();
    let mut kept = script.start.renderer(&catalog);
    let mut session = CatSession::new(
        KeyboardGeometry::make(script.start.layout),
        script.config,
        Some(7),
        catalog.clone(),
    );
    let mut look = script.start;
    let mut e = 0;
    for i in 1..=last {
        while e < events.len() && frame_of(events[e].0) <= i {
            let ev = events[e].1;
            change_look(&mut look, &ev);
            match ev {
                Ev::Theme(t) => kept.set_theme(t),
                Ev::Labels(l) => kept.set_labels(l.map()),
                Ev::Width(w) => {
                    kept.layout(bounds(w), 2.0);
                    // A width sets every key's label to its opacity, a held key's too (1.0.0's
                    // `setLabelOpacity`; a key pressed after it shows its label whole).
                    for (k, r) in &mut fresh {
                        r.layout(bounds(looks[*k].width), 2.0);
                    }
                }
                Ev::Layout(l) => {
                    let g = KeyboardGeometry::make(l);
                    session.cat_mut().set_geometry(g.clone());
                    kept.set_geometry(g);
                    // The history a new keyboard ends, ended in the fresh ones too.
                    for (_, r) in &mut fresh {
                        let own = r.geometry().clone();
                        r.set_geometry(own);
                    }
                }
                Ev::Options(_) => {}
                Ev::Key(kind, code, ch) => session.handle(KeyEvent {
                    characters: ch.to_string(),
                    ..KeyEvent::new(kind, code, 0.0)
                }),
                Ev::Clock(month, day, seconds) => {
                    session.receive(&LocalTime::new(month, day, seconds, false))
                }
                Ev::Backlight(level) => session.receive(&KeyboardBacklightChanged { level }),
                Ev::Headphones(on) => session.receive(&HeadphonesChanged { on }),
                Ev::Settings(edit) => {
                    let mut config = session.cat().brain.config().clone();
                    edit(&mut config);
                    session.cat_mut().brain.set_config(config);
                }
            }
            e += 1;
        }
        assert_eq!(look, looks[i]);
        let frame = session.step_to(i as f64 / FPS);
        kept.apply(&frame, &session, look.options);
        // Drawn every frame, as the app draws it: what it keeps is from the frame before.
        kept.display_list();
        for (k, r) in &mut fresh {
            r.apply(&frame, &session, looks[*k].options);
        }
        fresh.retain(|(k, r)| {
            if *k != i {
                return true;
            }
            let (a, b) = (&kept.display_list().root, &r.display_list().root);
            assert!(
                a == b,
                "at {:.3} s ({look:?}) the kept renderer's list isn't the fresh one's: {}",
                i as f64 / FPS,
                difference(a, b)
            );
            compared.observe(&kept, look.options);
            false
        });
    }
    assert!(fresh.is_empty());
    compared
}

fn change_look(look: &mut Look, ev: &Ev) {
    match *ev {
        Ev::Theme(t) => look.theme = t,
        Ev::Labels(l) => look.labels = l,
        Ev::Width(w) => look.width = w,
        Ev::Layout(l) => look.layout = l,
        Ev::Options(o) => look.options = o,
        _ => {}
    }
}

/// Where `kept` and `fresh` first differ: the node ids down to it, and both there.
fn difference(kept: &Node, fresh: &Node) -> String {
    let (mut a, mut b) = (kept, fresh);
    let mut path = vec![];
    loop {
        path.push(format!("{}#{}", a.id().0, a.id().1));
        if let (Node::Group { children: ca, .. }, Node::Group { children: cb, .. }) = (a, b)
            && ca.len() == cb.len()
            && without_children(a) == without_children(b)
            && let Some(i) = (0..ca.len()).find(|&i| ca[i] != cb[i])
        {
            (a, b) = (&ca[i], &cb[i]);
            continue;
        }
        // A group's own fields and its children's ids, or any other node.
        let short = |n: &Node| {
            let mut s = format!("{:?}", without_children(n));
            if let Node::Group { children, .. } = n {
                let ids: Vec<_> = children.iter().map(|c| c.id()).collect();
                s = format!("{s} with children {ids:?}");
            }
            s.chars().take(800).collect::<String>()
        };
        return format!(
            "{}\n  kept:  {}\n  fresh: {}",
            path.join(" > "),
            short(a),
            short(b)
        );
    }
}

/// A group without its children (they are compared one by one); any other node as it is.
fn without_children(n: &Node) -> Node {
    let mut n = n.clone();
    if let Node::Group { children, .. } = &mut n {
        *children = Vec::new().into();
    }
    n
}

/// The run's base settings: the cat stays awake, the backlight follows the Mac's readings, and
/// night, headphones, Christmas and New Year are on.
fn config(edit: impl FnOnce(&mut BrainConfig)) -> BrainConfig {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(900.0);
    c.set_break_reminder(None);
    for id in [
        ModuleID::NIGHT_EYES,
        ModuleID::KEYBOARD_BACKLIGHT,
        ModuleID::HEADPHONES,
        ModuleID::CHRISTMAS,
        ModuleID::NEW_YEAR,
    ] {
        c.modules.set_on(id, true);
    }
    c.modules.set(NightEyesModule::WHEN, 0.0);
    c.modules.set(KeyboardBacklightModule::MODE, 0.0);
    edit(&mut c);
    c
}

const NOON: f64 = 12.0 * 3600.0;
const NIGHT: f64 = 22.0 * 3600.0;

/// A day's typing through every change of look: themes (each fur, eye color, accessory and
/// finish, Increase Contrast), labels, widths, the three keyboards and the three option sets,
/// with the backlight at several levels and off, headphones on (also over a theme wearing its
/// own) and off, and night falling and lifting.
#[test]
fn kept_matches_fresh_through_every_look() {
    let mut events = vec![
        (0.1, Ev::Clock(11, 20, NOON)),
        (0.1, Ev::Backlight(Some(0.8))),
        (
            1.0,
            Ev::Theme(theme(
                FurColor::Ginger,
                EyeColor::Green,
                Accessory::Scarf,
                KeyboardFinish::Silver,
                false,
            )),
        ),
        (1.5, Ev::Labels(Labels::Azerty)),
        (2.0, Ev::Width(140.0)),
        (2.5, Ev::Layout(PhysicalLayout::Iso)),
        (3.0, Ev::Headphones(true)),
        // The theme wears headphones: the prop draws none.
        (
            3.5,
            Ev::Theme(theme(
                FurColor::Calico,
                EyeColor::Blue,
                Accessory::Headphones,
                KeyboardFinish::Midnight,
                true,
            )),
        ),
        (4.0, Ev::Backlight(Some(0.25))),
        (5.0, Ev::Layout(PhysicalLayout::Jis)),
        (5.5, Ev::Width(104.0)),
        (6.0, Ev::Labels(Labels::Qwertz)),
        (6.5, Ev::Options(ON_SCREEN)),
        (10.0, Ev::Options(APP)),
        (10.5, Ev::Labels(Labels::Us)),
        (11.0, Ev::Backlight(Some(1.0))),
        (
            12.0,
            Ev::Theme(theme(
                FurColor::Smoke,
                EyeColor::Gold,
                Accessory::Glasses,
                KeyboardFinish::SpaceGray,
                false,
            )),
        ),
        (13.0, Ev::Headphones(false)),
        (15.5, Ev::Width(190.0)),
        (16.0, Ev::Layout(PhysicalLayout::Ansi)),
        (17.0, Ev::Clock(11, 20, NIGHT)),
        (19.5, Ev::Options(PARITY)),
        (
            20.0,
            Ev::Theme(theme(
                FurColor::Snow,
                EyeColor::Copper,
                Accessory::BowTie,
                KeyboardFinish::Silver,
                true,
            )),
        ),
        (20.5, Ev::Clock(11, 20, NOON)),
        (21.0, Ev::Backlight(None)),
        (23.0, Ev::Options(ON_SCREEN)),
        (24.0, Ev::Labels(Labels::Azerty)),
        (25.5, Ev::Backlight(Some(0.6))),
    ];
    for (start, text) in [
        (0.5, "hello world"),
        (4.5, "quick brown"),
        (9.5, "fox jumps"),
        (12.5, "over the"),
        (17.5, "lazy dog"),
        (22.0, "and back"),
        (25.0, "again"),
    ] {
        events.extend(typing(text, start, 0.14));
    }
    let compared = run(Script {
        config: config(|_| {}),
        start: Look::START,
        events,
        end: 27.0,
        // Five frames a second, and every frame while night falls.
        samples: [stride(0.2, 27.0, 0.2), stride(17.0, 18.0, 1.0 / FPS)].concat(),
    });
    compared.covered(&[
        "night",
        "backlight",
        "underglow",
        "key down",
        "headphones",
        "pop",
        "popText",
        "keyLabel",
    ]);
}

/// A holiday-season night: the Santa hat, falling and settled snow, the holiday scarf over the
/// theme's own and the garland, through theme, garland color, keyboard and width changes, with
/// headphones under the hat, until day breaks and Christmas is switched off.
#[test]
fn kept_matches_fresh_at_night_in_the_holidays() {
    let mut events = vec![
        (0.1, Ev::Clock(12, 22, NIGHT)),
        (0.1, Ev::Backlight(Some(0.6))),
        (
            3.0,
            Ev::Theme(theme(
                FurColor::Calico,
                EyeColor::Green,
                Accessory::Scarf,
                KeyboardFinish::Midnight,
                false,
            )),
        ),
        (
            4.0,
            Ev::Settings(|c| {
                c.modules.set(NewYearModule::COLORS, 0.0);
                c.modules.set(NewYearModule::LIGHT_MODE, 4.0);
            }),
        ),
        (7.0, Ev::Layout(PhysicalLayout::Iso)),
        (7.5, Ev::Backlight(Some(0.3))),
        (11.0, Ev::Width(140.0)),
        (12.0, Ev::Headphones(true)),
        (15.0, Ev::Options(PARITY)),
        (
            15.5,
            Ev::Theme(theme(
                FurColor::Snow,
                EyeColor::Blue,
                Accessory::Headphones,
                KeyboardFinish::SpaceGray,
                true,
            )),
        ),
        (16.0, Ev::Layout(PhysicalLayout::Jis)),
        (16.5, Ev::Width(240.0)),
        (17.0, Ev::Labels(Labels::Azerty)),
        (17.5, Ev::Clock(12, 22, NOON)),
        (18.0, Ev::Options(ON_SCREEN)),
        (21.0, Ev::Headphones(false)),
        (
            22.0,
            Ev::Settings(|c| c.modules.set_on(ModuleID::CHRISTMAS, false)),
        ),
        (
            25.0,
            Ev::Theme(theme(
                FurColor::Ginger,
                EyeColor::Copper,
                Accessory::BowTie,
                KeyboardFinish::Silver,
                false,
            )),
        ),
        (26.0, Ev::Options(APP)),
        (30.0, Ev::Layout(PhysicalLayout::Ansi)),
    ];
    for (start, text) in [
        (1.0, "snow"),
        (8.0, "jingle bells"),
        (19.0, "merry"),
        (27.0, "happy"),
        (31.0, "new year"),
    ] {
        events.extend(typing(text, start, 0.14));
    }
    let compared = run(Script {
        config: config(|c| {
            c.modules.set(ChristmasModule::WHEN, 1.0);
            c.modules.set(NewYearModule::WHEN, 1.0);
            c.modules.set(NewYearModule::COLORS, 1.0);
        }),
        start: Look {
            options: APP,
            ..Look::START
        },
        events,
        end: 34.0,
        // Five frames a second, and every frame while the holidays and night come in.
        samples: [stride(0.2, 34.0, 0.2), stride(0.1, 1.5, 1.0 / FPS)].concat(),
    });
    compared.covered(&[
        "night",
        "backlight",
        "hatCone",
        "nearFlakes",
        "settledSnowDrift",
        "holidayScarf",
        "garlandStrand",
        "bulbGlow",
        "headphones",
        "theme neck hidden",
        "pop",
    ]);
}

/// A cat asleep at night, the Z's drifting up (posed each frame, or handed to Core Animation),
/// through theme, keyboard, width, label and backlight changes, until typing wakes it.
#[test]
fn kept_matches_fresh_while_asleep() {
    let mut events = vec![
        (0.1, Ev::Clock(11, 20, NIGHT)),
        (0.1, Ev::Backlight(Some(0.5))),
        (
            8.0,
            Ev::Theme(theme(
                FurColor::Smoke,
                EyeColor::Blue,
                Accessory::Scarf,
                KeyboardFinish::Midnight,
                false,
            )),
        ),
        (12.0, Ev::Layout(PhysicalLayout::Iso)),
        (16.0, Ev::Options(ON_SCREEN)),
        (17.0, Ev::Width(190.0)),
        (21.0, Ev::Backlight(Some(1.0))),
        (22.0, Ev::Labels(Labels::Qwertz)),
        (23.0, Ev::Options(PARITY)),
        (
            24.0,
            Ev::Theme(theme(
                FurColor::Calico,
                EyeColor::Gold,
                Accessory::Glasses,
                KeyboardFinish::Silver,
                true,
            )),
        ),
        (25.0, Ev::Layout(PhysicalLayout::Jis)),
        (27.0, Ev::Options(APP)),
        (28.0, Ev::Width(104.0)),
        (33.0, Ev::Clock(11, 20, NOON)),
        (36.0, Ev::Options(ON_SCREEN)),
    ];
    events.extend(typing("wake up", 34.0, 0.2));
    let compared = run(Script {
        config: config(|c| c.set_sleep_delay(5.0)),
        start: Look {
            options: APP,
            ..Look::START
        },
        events,
        end: 40.0,
        // Five frames a second, and every frame from falling asleep and as typing wakes it.
        samples: [
            stride(0.2, 40.0, 0.2),
            stride(5.5, 7.5, 1.0 / FPS),
            stride(34.0, 37.0, 1.0 / FPS),
        ]
        .concat(),
    });
    compared.covered(&["night", "backlight", "zzz", "zzzText", "key down", "pop"]);
}

/// New Year's Eve: the countdown lights the number row, then the finale's fireworks and the
/// sparkler, under the garland and the scarf, through theme, keyboard, width and label changes.
#[test]
fn kept_matches_fresh_on_new_years_eve() {
    let events = vec![
        (0.1, Ev::Clock(12, 31, 86400.0 - 14.0)),
        (
            2.0,
            Ev::Theme(theme(
                FurColor::Ginger,
                EyeColor::Green,
                Accessory::BowTie,
                KeyboardFinish::Midnight,
                false,
            )),
        ),
        (4.0, Ev::Layout(PhysicalLayout::Iso)),
        (6.0, Ev::Options(ON_SCREEN)),
        (10.0, Ev::Width(190.0)),
        (11.0, Ev::Options(APP)),
        (13.0, Ev::Labels(Labels::Azerty)),
        (
            16.0,
            Ev::Theme(theme(
                FurColor::Ink,
                EyeColor::Copper,
                Accessory::Glasses,
                KeyboardFinish::Silver,
                true,
            )),
        ),
        (18.0, Ev::Layout(PhysicalLayout::Jis)),
        (20.0, Ev::Options(PARITY)),
        (21.0, Ev::Width(140.0)),
    ];
    let compared = run(Script {
        config: config(|_| {}),
        start: Look::START,
        events,
        end: 24.0,
        samples: stride(0.2, 24.0, 0.2),
    });
    compared.covered(&[
        "night",
        "lit keys",
        "garlandStrand",
        "holidayScarf",
        "rockets",
        "burstHeads",
        "sparkler",
    ]);
}
