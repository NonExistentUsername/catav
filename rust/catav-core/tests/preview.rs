//! `CatKitTests/PreviewTests.swift`: `PreviewTests`, `PreviewPlayerTests` and
//! `PreviewOptionFollowUpTests`. Swift's player drives a `CatView`; the Rust `PreviewPlayer` does
//! the view's part itself (its manual clock, `skip(_:)` and `advance(by:fps:)`), so the view's
//! skip is checked on the player.

use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::catalog_builder::CatalogBuilder;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::{BehaviorModule, ModuleID};
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::preview_player::PreviewPlayer;
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::behavior::senses::stimulus::NapRequested;
use catav_core::cat::{Cat, CatFrame};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::christmas::christmas_module::ChristmasModule;
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use catav_core::modules::routines::routines_fact::Routines;
use catav_core::modules::routines::routines_module::RoutinesModule;
use catav_core::modules::sleep::sleep_module::SleepModule;
use std::sync::Arc;

/// Test-only: a module that declares `previews` and registers nothing.
struct TestPreviewModule {
    previews: Vec<BehaviorPreview>,
}

impl BehaviorModule for TestPreviewModule {
    fn id(&self) -> ModuleID {
        ModuleID::new("previewTest")
    }

    fn title(&self) -> &'static str {
        "Preview test"
    }

    fn summary(&self) -> &'static str {
        "Test-only."
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        self.previews.clone()
    }

    fn register(&self, _catalog: &mut CatalogBuilder) {}
}

fn ansi() -> KeyboardGeometry {
    KeyboardGeometry::make(PhysicalLayout::Ansi)
}

// MARK: - PreviewTests

/// `CatView.skip(_:)` is the player's `skip()`: the brain runs that many seconds at once.
#[test]
fn skip_advances_the_brain_by_seconds() {
    let p = BehaviorPreview::new("skip", "", "", 5.0, vec![PreviewTarget::mode(Mode::IDLE)])
        .with_setup(|c| c.set_sleep_delay(20.0))
        .with_skip(30.0);
    let mut pl = PreviewPlayer::new(
        p,
        ModuleID::SLEEP,
        ModuleSettings::new(),
        ansi(),
        BehaviorCatalog::standard(),
    );
    let t0 = pl.scene_time();
    pl.skip();
    assert!((pl.scene_time() - t0 - 30.0).abs() < 1e-6);
    assert_eq!(pl.cat().brain.mode(), Mode::ASLEEP);
}

/// Swift's seeded live view replaying itself: here the player's fixed seed, at the skip's 10 fps.
#[test]
fn a_fixed_seed_plays_the_same() {
    fn run() -> Vec<&'static str> {
        let p = BehaviorPreview::new("seed", "", "", 600.0, vec![PreviewTarget::mode(Mode::IDLE)]);
        let mut pl = PreviewPlayer::new(
            p,
            ModuleID::IDLE_LIFE,
            ModuleSettings::new(),
            ansi(),
            BehaviorCatalog::standard(),
        );
        let mut started: Vec<&'static str> = vec![];
        for _ in 0..6000 {
            if let Some(a) = pl.step(0.1).output.started_activity {
                started.push(a.name);
            }
        }
        started
    }
    let a = run();
    let b = run();
    assert!(!a.is_empty());
    assert_eq!(a, b);
    for _ in 0..4 {
        assert_eq!(run(), a);
    }
}

#[test]
fn preview_problems_are_caught() {
    fn scene(
        id: &'static str,
        skip: f64,
        length: f64,
        shows: Vec<PreviewTarget>,
    ) -> BehaviorPreview {
        BehaviorPreview::new(id, id, "", length, shows).with_skip(skip)
    }
    fn idle() -> Vec<PreviewTarget> {
        vec![PreviewTarget::mode(Mode::IDLE)]
    }
    fn problems(previews: Vec<BehaviorPreview>) -> Vec<String> {
        let module: Arc<dyn BehaviorModule> = Arc::new(TestPreviewModule { previews });
        CatalogBuilder::problems(&[module])
    }
    let duplicate = problems(vec![
        scene("x", 0.0, 5.0, idle()),
        scene("x", 0.0, 5.0, idle()),
    ]);
    assert!(duplicate.contains(&"duplicate preview x".to_string()));
    let long = problems(vec![scene("x", 901.0, 5.0, idle())]);
    assert!(long.contains(&"preview x: skip over 15 minutes".to_string()));
    let short = problems(vec![scene("x", 0.0, 0.0, idle())]);
    assert!(short.contains(&"preview x: no length".to_string()));
    let empty = problems(vec![scene("x", 0.0, 5.0, vec![])]);
    assert!(empty.contains(&"preview x: shows nothing".to_string()));
    let standard = CatalogBuilder::problems(&BehaviorCatalog::standard_modules());
    assert!(!standard.iter().any(|p| p.contains("preview")));
}

// MARK: - PreviewPlayerTests

fn player(p: BehaviorPreview, module: ModuleID, options: ModuleSettings) -> PreviewPlayer {
    PreviewPlayer::new(p, module, options, ansi(), BehaviorCatalog::standard())
}

/// Advances the player to scene time `t` at 30 fps.
fn run(player: &mut PreviewPlayer, t: f64) {
    let d = t - player.scene_time();
    if d > 0.0 {
        player.advance(d, 30.0);
    }
}

#[test]
fn sandbox_runs_only_the_previewed_feature() {
    let mut options = ModuleSettings::new();
    options.set_on(ModuleID::CHRISTMAS, true);
    options.set(ChristmasModule::WHEN, 2.0);
    options.set(RoutinesModule::OFTEN, 2.0);
    options.set_on(ModuleID::SLEEP, true);
    let p = BehaviorPreview::new("eat", "", "", 5.0, vec![PreviewTarget::mode(Mode::IDLE)]);
    let standard = BehaviorCatalog::standard();
    let c = PreviewPlayer::config(&p, ModuleID::ROUTINES, &options, &standard);
    assert!(c.modules.is_on(&RoutinesModule));
    assert_eq!(c.modules.get(RoutinesModule::OFTEN), 2.0);
    for m in standard.modules() {
        if m.switchable() && m.id() != ModuleID::ROUTINES {
            assert!(
                !c.modules.is_on_id(m.id(), m.enabled_by_default()),
                "{} should be off",
                m.id()
            );
        }
    }
}

#[test]
fn scene_setup_goes_on_top_of_the_options() {
    let mut options = ModuleSettings::new();
    options.set(SleepModule::FALL_ASLEEP_AFTER, 900.0);
    let p = BehaviorPreview::new("nap", "", "", 5.0, vec![PreviewTarget::mode(Mode::IDLE)])
        .with_setup(|c| c.set_sleep_delay(30.0));
    let c = PreviewPlayer::config(&p, ModuleID::SLEEP, &options, &BehaviorCatalog::standard());
    assert_eq!(c.sleep_delay(), 30.0);
}

#[test]
fn player_fires_steps_at_their_times() {
    let p = BehaviorPreview::new("nap", "", "", 5.0, vec![PreviewTarget::mode(Mode::ASLEEP)])
        .with_steps(vec![PreviewStep::send(NapRequested, 2.0)]);
    let mut pl = player(p, ModuleID::SLEEP, ModuleSettings::new());
    pl.skip();
    run(&mut pl, 1.9);
    assert_ne!(pl.cat().brain.mode(), Mode::ASLEEP);
    run(&mut pl, 2.5);
    assert_eq!(pl.cat().brain.mode(), Mode::ASLEEP);
    assert_eq!(pl.reached(), 1);
    assert!(pl.is_done());
}

#[test]
fn targets_are_met_in_order() {
    let mut steps = vec![PreviewStep::send(NapRequested, 2.0)];
    steps.extend(PreviewStep::key(KeyCode::J, "j", 4.0));
    let p = BehaviorPreview::new(
        "napAndWake",
        "",
        "",
        6.0,
        vec![
            PreviewTarget::mode(Mode::ASLEEP),
            PreviewTarget::mode(Mode::TYPING),
        ],
    )
    .with_steps(steps);
    let mut pl = player(p, ModuleID::SLEEP, ModuleSettings::new());
    pl.skip();
    run(&mut pl, 1.9);
    assert_eq!(pl.reached(), 0); // nothing counts before asleep, the first target
    run(&mut pl, 5.0);
    assert_eq!(pl.reached(), 2);
}

fn garland() -> BehaviorPreview {
    BehaviorPreview::new(
        "garland",
        "",
        "",
        10.0,
        vec![PreviewTarget::prop(PropID::GARLAND, None)],
    )
    .with_steps(vec![PreviewStep::send(
        LocalTime::new(12, 28, 43200.0, false),
        0.1,
    )])
}

#[test]
fn options_change_without_restart() {
    let mut pl = player(garland(), ModuleID::NEW_YEAR, ModuleSettings::new());
    pl.skip();
    run(&mut pl, 3.0);
    assert_eq!(pl.reached(), 1);
    let mut options = ModuleSettings::new();
    options.set(NewYearModule::COLORS, 1.0);
    pl.set_options(options);
    assert!(pl.scene_time() >= 3.0 - 1e-9);
    run(&mut pl, 4.0);
    assert_eq!(pl.reached(), 1);
    assert_eq!(
        pl.cat().brain.config().modules.get(NewYearModule::COLORS),
        1.0
    );
    assert!(pl.scene_time() >= 4.0 - 1e-9);
}

#[test]
fn an_option_can_take_away_what_the_scene_shows() {
    let mut pl = player(garland(), ModuleID::NEW_YEAR, ModuleSettings::new());
    pl.skip();
    run(&mut pl, 3.0);
    let mut options = ModuleSettings::new();
    options.set(NewYearModule::GARLANDS, false);
    pl.set_options(options);
    // Swift's `onFrame` hook kept the last frame's answer; `advance` returns the last frame.
    let d = 5.0 - pl.scene_time();
    let last = pl.advance(d, 30.0).expect("the scene ran on");
    let last_has_garland = last.output.props.iter().any(|p| p.id == PropID::GARLAND);
    assert!(!last_has_garland);
}

#[test]
fn preview_leaves_the_real_cat_alone() {
    // The desktop cat: a manual `CatView`'s cat (seed 42), 1 s at 30 fps.
    let mut real = Cat::new(
        ansi(),
        BrainConfig::new(),
        42,
        0.0,
        BehaviorCatalog::standard(),
    );
    for k in 1..=30 {
        real.step(1.0 / 30.0, k as f64 / 30.0);
    }
    let mode_before = real.brain.mode();
    let p = BehaviorPreview::new(
        "eat",
        "",
        "",
        31.0,
        vec![PreviewTarget::activity(Activity::eat_meal())],
    )
    .with_steps(vec![PreviewStep::play(Activity::eat_meal(), 0.5)]);
    let mut pl = player(p, ModuleID::ROUTINES, ModuleSettings::new());
    pl.skip();
    run(&mut pl, 31.0);
    assert!(pl.is_done());
    assert!(real.brain.facts().fact::<Routines>().last.is_empty());
    assert_eq!(real.brain.mode(), mode_before);
}

// MARK: - PreviewOptionFollowUpTests

/// Custom → Sync while the glow plays: Sync follows the scene's (still running) readings, so the
/// keyboard keeps glowing instead of going dark (the app sends a fresh reading on entering Sync).
#[test]
fn switching_the_backlight_to_sync_keeps_the_glow() {
    let module = KeyboardBacklightModule;
    let glow = module
        .previews()
        .into_iter()
        .find(|p| p.id == "glow")
        .expect("the glow scene");
    let mut options = ModuleSettings::new();
    options.set(KeyboardBacklightModule::MODE, 2.0);
    options.set(KeyboardBacklightModule::BRIGHTNESS, 0.5);
    let mut pl = PreviewPlayer::new(
        glow,
        module.id(),
        options.clone(),
        ansi(),
        BehaviorCatalog::standard(),
    );
    pl.skip();
    pl.advance(6.0, 30.0);
    options.set(KeyboardBacklightModule::MODE, 0.0);
    pl.set_options(options);
    let glowing = |f: Option<CatFrame>| {
        f.expect("frames")
            .output
            .props
            .iter()
            .any(|p| p.id == PropID::KEYBOARD_BACKLIGHT)
    };
    assert!(glowing(pl.advance(2.0, 30.0)));
    assert!(glowing(pl.advance(60.0, 10.0))); // and still a minute later
}
