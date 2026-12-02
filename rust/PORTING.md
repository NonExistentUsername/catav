# Porting ledger

One row per Swift file in `CatKitTests/`. Each task fills its rows: the Rust file, the number of ported tests, and each unported test with its owning phase (2 or 3).

| Swift file | Rust file | Ported | Unported (owning phase) |
|---|---|---|---|
| `CatKitTests/AnimationLayerTests.swift` | `tests/animation_layer.rs` | 11 | none |
| `CatKitTests/AnimatorTests.swift` | `tests/animator.rs` | 12 | none |
| `CatKitTests/AttentionBudgetTests.swift` | `tests/attention_budget.rs` | 5 | none. `NudgeEveryTick` and `nudgingCat` (also used by `DecisionTraceTests` and `CatalogBuilderTests`) live in `tests/support/mod.rs`; Swift's unused `tracing:` parameter of `nudgingCat` is dropped |
| `CatKitTests/BacklightTests.swift` | `tests/backlight.rs` | 8 | `lightingFollowsTheLevelSmoothly`, `lightingSettlesAtZero`, `lightingFadesWithThePropsPopInAndLeave` (`KeyboardBacklightDrawing`; phase 2) |
| `CatKitTests/BatteryTests.swift` | `tests/battery.rs` | 5 | none |
| `CatKitTests/BehaviorGolden/BehaviorGoldenTests.swift` | `tests/golden.rs` | 3 harness self-tests (`num_matches_c_printf`, `trace_is_deterministic`, `every_fixture_has_a_scenario`) + 20 `golden_*` | none. The 20 `golden_*` are `#[ignore = "phase gate (Task 12)"]`; Task 12 removes the markers. Exact text on macOS, 1e-9 token rule elsewhere. `--ignored` on macOS: 7/20 after Task 7, 20/20 after Tasks 8, 9 and 10 |
| `CatKitTests/BehaviorGolden/GoldenScenarios.swift` | `tests/support/{events,scenarios,trace}.rs` | support (no tests) | `GoldenEvent`, the event helpers and `GoldenRunner.apply` (`events.rs`); the 20 scenarios, built by name, one per test (`scenarios.rs`); `num`, `line`, `trace` and `GoldenFormat` (`trace.rs`) |
| `CatKitTests/BehaviorStrategyTests.swift` | | | |
| `CatKitTests/CalendarTests.swift` | `tests/calendar.rs` | 7 | none |
| `CatKitTests/CapsLockTests.swift` | `tests/caps_lock.rs` | 3 | `theSystemFlagMapsToCapsLock` (`EventTapLogic`, Mac shell; phase 3), `theLightSitsOnTheCapsLockKey` (`CapsLockLight`'s drawing; phase 2) |
| `CatKitTests/CatBrainTests.swift` | | | |
| `CatKitTests/CatViewWindowTests.swift` | | | |
| `CatKitTests/CatalogBuilderTests.swift` | `tests/catalog_builder.rs` | 12 | none. New: `tests/standard_catalog.rs::standard_modules_in_swift_order` (Review Focus 3: the standard module ids, in Swift's order) |
| `CatKitTests/CatalogTests.swift` | | | |
| `CatKitTests/ChristmasTests.swift` | `tests/christmas.rs` | 8 | `hatDrawsOverHeadphones`, `hatStaysOverHeadphonesPutOnLater` (`CatRenderer`; phase 2); `snowFalls`, `nearFlakesNeverReachTheKeyboard` (`FallingSnowDrawing`; phase 2); `settledSnowGrows`, `settledSnowFadesInWithTheOthers` (`SettledSnowDrawing`; phase 2). `ChristmasTests` and `ChristmasMotionTests` |
| `CatKitTests/ClipEventTests.swift` | `tests/clip_event.rs` | 3 | none |
| `CatKitTests/DecisionTraceTests.swift` | | | |
| `CatKitTests/DozingTests.swift` | `tests/dozing.rs` | 12 | none |
| `CatKitTests/DuckTests.swift` | `tests/duck.rs` | 1 | `duckHidesTheCatBehindTheKeyboard`, `duckKeepsTheKeyboardShadow`, `aSlightDuckDoesntCutTheRestingPaws`, `cutMatchesTheDisplayScale`, `fullDuckHidesTheSantaHat` (`CatRenderer`; phase 2) |
| `CatKitTests/ExtensibilityTests.swift` | | | |
| `CatKitTests/FactTests.swift` | `tests/fact.rs` | 1 | none |
| `CatKitTests/ForelegTests.swift` | `tests/foreleg.rs` | 5 | none. `tests/leaf_types.rs` also checks `Clip::stretch_clip`'s peak point on the builder itself, and its slow-blink variant's length |
| `CatKitTests/HeadphonesTests.swift` | `tests/headphones.rs` | 6 | `detectionTable` (`HeadphonesDetection`, the Mac's audio devices; phase 3); `theThemeAccessoryUsesTheSharedArt`, `HeadphonesLookTests.headphonesUseTheHeadphonesLook`, `HeadphonesLookTests.noSecondPairWhenTheThemeWearsHeadphones` (`HeadphonesArt`, `CatRenderer`; phase 2) |
| `CatKitTests/KeyboardGeometryTests.swift` | `tests/keyboard_geometry.rs` | 12 | none |
| `CatKitTests/KeyboardLightingTests.swift` | | | |
| `CatKitTests/LayoutLabelTests.swift` |  | 0 | all 7 (Carbon `LayoutLabels`, Mac shell; phase 3) |
| `CatKitTests/ModeTreeTests.swift` | `tests/mode_tree.rs` | 13 | none |
| `CatKitTests/ModuleSettingsStoreTests.swift` | `tests/module_settings_store.rs` | 6 | none. UserDefaults became an in-memory `SettingsStorage`. New: `settings_keys_match_swift` (Review Focus 4; loads through the standard modules), `memory_storage_coerces_as_user_defaults_does` |
| `CatKitTests/MusicTests.swift` | `tests/music.rs` | 8 | none. `classifyTheApps` checks `AudioActivity::classify` (the Mac sensor's pure classification, kept in the core); `videoIsWatchedForMusicToo` checks `VideoSense` (`modules/popcorn/video_playing_changed.rs`) |
| `CatKitTests/NewYearTests.swift` | `tests/new_year.rs` | 25 | `garlandFollowsTheKeyboard` (`GarlandDrawing`; phase 2), `scarfStandsInForABowTie` (`CatRenderer`; phase 2). `countdownLightsZeroThenOne` is ported for the prop's state; its `CountdownDrawing` half (which key lights) is phase 2. `NewYearWindowTests`, `GarlandTests`, `HolidayScarfTests`, `FireworksTests` and `MidnightTests` |
| `CatKitTests/NightTests.swift` | `tests/night.rs` | 5 | `rendererDimsButEyesAndLitKeysStay` (`CatRenderer`; phase 2) |
| `CatKitTests/PawPlannerTests.swift` | `tests/paw_planner.rs` | 12 | none |
| `CatKitTests/PlacementTests.swift` | `tests/placement.rs` | 7 | none (plus 2 new: `target_frame_falls_back_to_default_and_lowest_display`, `json_matches_swifts_codable`) |
| `CatKitTests/PopcornTests.swift` | `tests/popcorn.rs` | 14 | none. `heapLowersInThreeStages` checks `PopcornBucket::stage` (Swift's `PopcornBucketDrawing.stage`: a pure helper, ported with the prop's logic) |
| `CatKitTests/PreviewContractTests.swift` | | | |
| `CatKitTests/PreviewTests.swift` | | | |
| `CatKitTests/PropsTests.swift` | | | |
| `CatKitTests/RandomnessTests.swift` | | | |
| `CatKitTests/RankTests.swift` | `tests/rank.rs` | 8 | none |
| `CatKitTests/ReactionTests.swift` | `tests/reaction.rs` | 4 | none |
| `CatKitTests/RendererBenchmark.swift` | | | |
| `CatKitTests/RendererTests.swift` | | | |
| `CatKitTests/ReviewFixTests.swift` | | | |
| `CatKitTests/RigTests.swift` | `tests/rig.rs` | 8 | none |
| `CatKitTests/RoutinesTests.swift` | `tests/routines.rs` | 23 | none (`RoutinesTests` and `RoutineArtTests`) |
| `CatKitTests/ScaleBenchmark.swift` | | | |
| `CatKitTests/SenseLoopTests.swift` | | | |
| `CatKitTests/ShortcutReactionsTests.swift` | `tests/shortcut_reactions.rs` | 10 | none |
| `CatKitTests/StatsStoreTests.swift` | `tests/stats.rs` | 14 | none. File tests became `from_json`/`to_json` round trips; `streakAcrossDSTChange` keeps its intent with plain `LocalDay`s (the shell owns time zones). New: `reads_the_swift_stats_file`, `local_day_arithmetic`, `local_day_weekday_is_calendar_numbered`, `rejects_files_missing_required_keys` |
| `CatKitTests/StimulusTests.swift` | `tests/stimulus.rs` | 5 | `theViewSendsBedtimeChangedOnlyOnAChange` (`CatView`; phase 2). `stimuli_carry_no_text` checks `Debug` for quoted text (`"` for a string, `'` for a `char`) instead of reflecting, over all 16 of Swift's samples |
| `CatKitTests/StrokeDetectorTests.swift` | `tests/stroke_detector.rs` | 4 | none |
| `CatKitTests/SunTests.swift` | `tests/sun.rs` | 3 | `zoneCoordinates` (`ZoneCoordinates` reads the Mac's `zone.tab` for `LocalTime.make`; Mac shell, phase 3) |
| `CatKitTests/Support/TestCat.swift` | `tests/support/test_cat.rs` | support (no tests) | none |
| `CatKitTests/SwitchesTests.swift` | | | |
| `CatKitTests/TeaTests.swift` | `tests/tea.rs` | 8 | `TeaMotionTests.steamDrifts` (`TeaMugDrawing`'s steam; phase 2), `TeaReviewFixTests.localTimeIsGregorian` (`LocalTime.make`, the Mac shell's calendar; phase 3). `mugDoesNotJumpWhenTakenOrSetDown` measures with `TeaMug::CX` and `TeaMug::GRIP` (Swift's `TeaMugDrawing.cx`/`grip`) |
| `CatKitTests/TraitTests.swift` | `tests/trait_set.rs` | 4 | none |
| `CatKitTests/TypingMetricsTests.swift` | `tests/typing_metrics.rs` | 7 | none |
| `CatKitTests/VideoDetectionTests.swift` | | | |
| `CatKitTests/WakeCallTests.swift` | | | |
| `CatKitTests/WelcomeBackTests.swift` | `tests/welcome_back.rs` | 7 | none (`WelcomeBackTests` and `WelcomeBackReviewTests`) |
