//! The CPU probe's command line and presets (`make energy`'s, as the Mac's energy probe has them).

use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::modules::christmas::christmas_module::ChristmasModule;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use catav_desktop::probe::{
    Command, CycleReading, MEASURE, PAGES, PageTour, Preset, ProbeArgs, TYPING_INTERVAL, USAGE,
    WARM_UP, energy_line, parse_args, probe_day, raster_line,
};
use catav_desktop::ui::Surface;
use std::path::PathBuf;

fn parse(args: &[&str]) -> Result<Command, String> {
    parse_args(args.iter().map(|s| s.to_string()))
}

#[test]
fn the_command_line() {
    assert_eq!(parse(&[]), Ok(Command::Run));
    assert_eq!(parse(&["--help"]), Ok(Command::Help));
    assert_eq!(
        parse(&["--probe", "idle"]),
        Ok(Command::Probe(ProbeArgs {
            preset: Preset::Idle,
            seconds: MEASURE,
            screenshot: None,
            open: None,
            keep_open: false,
            preview: None,
        }))
    );
    assert_eq!(
        parse(&[
            "--probe",
            "typing",
            "--seconds",
            "5",
            "--screenshot",
            "out.png"
        ]),
        Ok(Command::Probe(ProbeArgs {
            preset: Preset::Typing,
            seconds: 5.0,
            screenshot: Some(PathBuf::from("out.png")),
            open: None,
            keep_open: false,
            preview: None,
        }))
    );
    assert_eq!(
        parse(&["--screenshot", "a.png", "--probe", "idle-christmas"]),
        Ok(Command::Probe(ProbeArgs {
            preset: Preset::IdleChristmas,
            seconds: MEASURE,
            screenshot: Some(PathBuf::from("a.png")),
            open: None,
            keep_open: false,
            preview: None,
        }))
    );
    // The smoke run's hook: Settings open through the warm-up, closed as the measurement starts.
    assert_eq!(
        parse(&["--probe", "idle", "--open", "settings", "--seconds", "5"]),
        Ok(Command::Probe(ProbeArgs {
            preset: Preset::Idle,
            seconds: 5.0,
            screenshot: None,
            open: Some(Surface::Settings),
            keep_open: false,
            preview: None,
        }))
    );
    // The first-run window, the same way (and kept open for the measurement).
    assert_eq!(
        parse(&["--probe", "idle", "--open", "welcome", "--keep-open"]),
        Ok(Command::Probe(ProbeArgs {
            preset: Preset::Idle,
            seconds: MEASURE,
            screenshot: None,
            open: Some(Surface::Welcome),
            keep_open: true,
            preview: None,
        }))
    );
    for bad in [
        &["--probe"][..],
        &["--probe", "nap"],
        &["--probe", "idle", "--seconds", "0"],
        &["--probe", "idle", "--seconds", "nan"],
        &["--probe", "idle", "--seconds", "1e9"],
        &["--screenshot", "a.png"],
        &["--seconds", "5"],
        &["--open", "settings"],
        &["--probe", "idle", "--open"],
        &["--probe", "idle", "--open", "preferences"],
        &["--frobnicate"],
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
}

/// The CPU measurements with Settings open: `--keep-open` keeps it open and untouched through
/// the measurement; `--preview <feature>` opens it on Behavior with the feature's first ▶ scene
/// playing, kept open.
#[test]
fn settings_stays_open_for_the_measurement() {
    assert_eq!(
        parse(&["--probe", "idle", "--open", "settings", "--keep-open"]),
        Ok(Command::Probe(ProbeArgs {
            preset: Preset::Idle,
            seconds: MEASURE,
            screenshot: None,
            open: Some(Surface::Settings),
            keep_open: true,
            preview: None,
        }))
    );
    assert_eq!(
        parse(&["--probe", "idle", "--preview", "reactions"]),
        Ok(Command::Probe(ProbeArgs {
            preset: Preset::Idle,
            seconds: MEASURE,
            screenshot: None,
            open: Some(Surface::Settings),
            keep_open: true,
            preview: Some(ModuleID::REACTIONS),
        }))
    );
    for bad in [
        &["--probe", "idle", "--keep-open"][..],
        &["--keep-open"],
        &["--probe", "idle", "--preview"],
        &["--probe", "idle", "--preview", "naps"],
        // Not a feature with a switch in Settings.
        &["--probe", "idle", "--preview", "core"],
        &["--preview", "sleep"],
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
    assert!(USAGE.contains("--keep-open") && USAGE.contains("--preview"));
}

/// The smoke run's tour of Settings through the warm-up: every tab shown in turn, a second
/// each, and each saved beside the screenshot before the next is shown.
#[test]
fn the_tour_shows_every_tab() {
    let mut tour = PageTour::new();
    assert_eq!(tour.step(0.5), None);
    assert_eq!(tour.step(1.0), Some((PAGES[0], Some(PAGES[1]))));
    assert_eq!(tour.step(1.5), None);
    assert_eq!(tour.step(2.2), Some((PAGES[1], Some(PAGES[2]))));
    assert_eq!(tour.step(3.0), Some((PAGES[2], Some(PAGES[3]))));
    assert_eq!(tour.step(4.0), Some((PAGES[3], Some(PAGES[4]))));
    assert_eq!(tour.step(5.0), Some((PAGES[4], None)));
    assert_eq!(tour.step(9.0), None);
    assert_eq!(PAGES, ["general", "cat", "behavior", "privacy", "about"]);
}

/// The presets set what `EnergyProbe.run` sets; the measurement is the Mac's 10 s + 30 s.
#[test]
fn presets_are_make_energys() {
    assert_eq!((WARM_UP, MEASURE), (10.0, 30.0));
    for p in Preset::ALL {
        assert_eq!(Preset::parse(p.name()), Some(p));
        let mut modules = ModuleSettings::new();
        p.configure(&mut modules);
        let c = BrainConfig {
            modules,
            ..BrainConfig::new()
        };
        assert_eq!(c.modules.get(ChristmasModule::WHEN), 2.0);
        assert_eq!(
            c.modules.is_on_id(ModuleID::CHRISTMAS, false),
            p == Preset::IdleChristmas
        );
        assert!(!c.modules.is_on_id(ModuleID::NEW_YEAR, true));
        assert_eq!(c.modules.get(NewYearModule::LIGHT_MODE), 5.0);
        let default_delay = BrainConfig::new().sleep_delay();
        assert_eq!(
            c.sleep_delay(),
            if p == Preset::Asleep {
                3.0
            } else {
                default_delay
            }
        );
        assert_eq!(p.typing_text().is_some(), p == Preset::Typing);
    }
    // Typing: every character a key press, and one pass outlasts warm-up and measurement at
    // 8 keys a second.
    let text = Preset::Typing.typing_text().unwrap();
    assert!(text.chars().all(|c| DemoKeys::code(c).is_some()));
    assert!(text.chars().count() as f64 * TYPING_INTERVAL > WARM_UP + MEASURE);
    assert_eq!(TYPING_INTERVAL, 0.125);
    // December 28, noon.
    let day = probe_day();
    assert_eq!(
        (day.month, day.day, day.seconds_into_day),
        (12, 28, 43200.0)
    );
}

/// `PROBE <preset> raster X%`: the raster's time over the measured wall time, % of one core.
#[test]
fn the_raster_line() {
    assert_eq!(
        raster_line(Preset::Idle, 0.3, 30.0),
        "PROBE idle raster 1.00%"
    );
    assert_eq!(
        raster_line(Preset::Typing, 1.2345, 30.0),
        "PROBE typing raster 4.12%"
    );
}

/// `ENERGY <preset> catav X%`, then where the cycles were read (Windows x86-64) `cycles Y%`:
/// the process's cycles over the time-stamp counter's ticks in the same time.
#[test]
fn the_energy_line() {
    assert_eq!(
        energy_line(Preset::Idle, 0.6, 30.0, None),
        "ENERGY idle catav 2.00%"
    );
    assert_eq!(
        energy_line(Preset::IdleChristmas, 1.2345, 30.0, None),
        "ENERGY idle-christmas catav 4.12%"
    );
    assert_eq!(
        energy_line(Preset::Idle, 0.63, 30.0, Some(0.034)),
        "ENERGY idle catav 2.10% cycles 3.40%"
    );
    let from = CycleReading {
        cycles: 1_000,
        ticks: 10_000,
    };
    let to = CycleReading {
        cycles: 35_000,
        ticks: 1_010_000,
    };
    assert_eq!(from.share_until(&to), Some(0.034));
    assert_eq!(from.share_until(&from), None, "the counter didn't move");
    // The usage tells Windows users how to wait for the probe's output.
    assert!(USAGE.contains("start /wait catav-desktop.exe --probe idle"));
    assert!(USAGE.contains("| Out-Default"));
}
