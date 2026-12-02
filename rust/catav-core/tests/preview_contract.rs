//! `CatKitTests/PreviewContractTests.swift`: every feature's Settings previews, held to what they
//! say they show.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::behavior_preview::BehaviorPreview;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::{ModuleSettings, SettingKind, SettingValue};
use catav_core::behavior::preview_player::PreviewPlayer;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::break_reminders::break_reminders_module::BreakRemindersModule;
use catav_core::modules::dozing::dozing_module::DozingModule;
use catav_core::modules::sleep::sleep_module::SleepModule;
use std::collections::{BTreeSet, HashMap};

/// Plays `preview` as the stage would: the skip, then `length` seconds at `fps`.
fn play(
    preview: &BehaviorPreview,
    module: ModuleID,
    options: &ModuleSettings,
    fps: f64,
    reduce_motion: bool,
) -> PreviewPlayer {
    let mut player = PreviewPlayer::new(
        preview.clone(),
        module,
        options.clone(),
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        BehaviorCatalog::standard(),
    );
    player.set_reduce_motion(reduce_motion);
    assert_eq!(player.reduce_motion(), reduce_motion);
    player.skip();
    player.advance(preview.length, fps);
    player
}

/// Swift's `"\(player.reached) of \(preview.shows)"`.
fn reached(player: &PreviewPlayer) -> String {
    let shows: Vec<String> = player
        .preview()
        .shows
        .iter()
        .map(|s| s.to_string())
        .collect();
    format!("{} of {:?}", player.reached(), shows)
}

#[test]
fn the_scenes_each_feature_offers() {
    let expected: HashMap<ModuleID, Vec<&str>> = HashMap::from([
        (ModuleID::SLEEP, vec!["fallAsleep", "wake"]),
        (
            ModuleID::ROUTINES,
            vec!["eat", "wash", "paperClip", "litter"],
        ),
        (ModuleID::WELCOME_BACK, vec!["back"]),
        (ModuleID::NIGHT_EYES, vec!["nightfall", "night"]),
        (ModuleID::BATTERY, vec!["low", "flat", "pluggedIn"]),
        (ModuleID::MUSIC, vec!["music", "headphones"]),
        (
            ModuleID::IDLE_LIFE,
            vec![
                "stretch",
                "yawn",
                "groom",
                "slowBlink",
                "lookAround",
                "earTwitch",
                "tailCurl",
                "sitShift",
            ],
        ),
        (ModuleID::PETTING, vec!["stroke"]),
        (
            ModuleID::REACTIONS,
            vec![
                "zone",
                "deleteSpree",
                "enterTap",
                "copyPaste",
                "save",
                "heldKey",
                "capsLock",
            ],
        ),
        (ModuleID::DOZING, vec!["nodOff", "caught"]),
        (ModuleID::BREAK_REMINDERS, vec!["nudge"]),
        (ModuleID::POPCORN, vec!["popcorn", "tea"]),
        (ModuleID::HEADPHONES, vec!["putOn"]),
        (ModuleID::KEYBOARD_BACKLIGHT, vec!["glow"]),
        (ModuleID::CHRISTMAS, vec!["hatAndSnow", "shake"]),
        (ModuleID::NEW_YEAR, vec!["garland", "fireworks", "midnight"]),
    ]);
    for m in BehaviorCatalog::standard().modules() {
        let Some(ids) = expected.get(&m.id()) else {
            continue;
        };
        let got: Vec<&str> = m.previews().iter().map(|p| p.id).collect();
        assert_eq!(&got, ids, "{}", m.id());
    }
}

#[test]
fn every_feature_in_settings_has_a_preview() {
    for m in BehaviorCatalog::standard().settings_order() {
        assert!(!m.previews().is_empty(), "{} has no preview", m.id());
    }
}

/// The person's own long timings don't stall the scenes that stage a wait (Review Focus 3).
#[test]
fn scenes_stage_their_own_timings() {
    let mut options = ModuleSettings::new();
    options.set(SleepModule::FALL_ASLEEP_AFTER, 900.0);
    options.set(DozingModule::AFTER, 5400.0);
    options.set(BreakRemindersModule::EVERY, 5400.0);
    let staged: BTreeSet<ModuleID> =
        BTreeSet::from([ModuleID::SLEEP, ModuleID::DOZING, ModuleID::BREAK_REMINDERS]);
    let mut played = 0;
    for module in BehaviorCatalog::standard().modules() {
        if !staged.contains(&module.id()) {
            continue;
        }
        for preview in module.previews() {
            let player = play(&preview, module.id(), &options, 60.0, false);
            assert!(
                player.is_done(),
                "{}.{} reached {}",
                module.id(),
                preview.id,
                reached(&player)
            );
            played += 1;
        }
    }
    assert_eq!(played, 5);
}

/// A scene shows its subject even when the person switched that part off (spec §5: whatever a
/// scene must have on to show itself is forced on, in the sandbox only).
#[test]
fn every_preview_shows_its_subject_with_its_toggles_off() {
    for module in BehaviorCatalog::standard().modules() {
        let mut options = ModuleSettings::new();
        for spec in module.settings() {
            if spec.kind == SettingKind::Toggle {
                options.set_spec(&spec, SettingValue::Bool(false));
            }
        }
        for preview in module.previews() {
            let player = play(&preview, module.id(), &options, 30.0, false);
            assert!(
                player.is_done(),
                "{}.{} with toggles off reached {}",
                module.id(),
                preview.id,
                reached(&player)
            );
        }
    }
}

/// With Reduce Motion on (the stage follows the system, as the desktop cat does), every scene
/// still reaches what it shows.
#[test]
fn every_preview_shows_what_it_promises_with_reduced_motion() {
    for module in BehaviorCatalog::standard().modules() {
        for preview in module.previews() {
            let player = play(&preview, module.id(), &ModuleSettings::new(), 30.0, true);
            assert!(
                player.is_done(),
                "{}.{} with Reduce Motion reached {}",
                module.id(),
                preview.id,
                reached(&player)
            );
        }
    }
}

/// Plays every preview as the stage would (default options, the fixed seed) at a display rate.
/// Swift's `@Test(arguments: [30.0, 60.0])`.
#[test]
fn every_preview_shows_what_it_promises() {
    for fps in [30.0, 60.0] {
        for module in BehaviorCatalog::standard().modules() {
            for preview in module.previews() {
                let player = play(&preview, module.id(), &ModuleSettings::new(), fps, false);
                assert!(
                    player.is_done(),
                    "{}.{} at {fps} fps reached {}",
                    module.id(),
                    preview.id,
                    reached(&player)
                );
            }
        }
    }
}
