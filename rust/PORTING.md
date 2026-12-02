# Porting ledger

One row per Swift file in `CatKitTests/`. Each task fills its rows: the Rust file, the number of ported tests, and each unported test with its owning phase (2 or 3).

| Swift file | Rust file | Ported | Unported (owning phase) |
|---|---|---|---|
| `CatKitTests/AnimationLayerTests.swift` | `tests/animation_layer.rs` | 11 | none. Rule-9 ignores: `standard_layer_order` (Task 10), `blinks_do_not_depend_on_clip_mirroring` (Task 8; takes `lookAround` from the standard catalog by name, `support::standard_activity`, until idle life lands) |
| `CatKitTests/AnimatorTests.swift` | `tests/animator.rs` | 12 | none. Rule-9 ignores: `asleep_pose_has_closed_eyes_and_zzz` (Task 8), `idle_action_clip_changes_pose` (Task 8; takes `yawn` by name, `support::standard_activity`) |
| `CatKitTests/AttentionBudgetTests.swift` | `tests/attention_budget.rs` | 1 | `ambientReactionsAreThrottled`, `ambientReactionsWaitWhileTyping`, `theWholeAmbientBandIsBudgeted`, `onlyAmbientReactionsAreBudgeted` (`TestCat` landed in Task 6; they still need `NudgeEveryTick`'s `Activity.earTwitch` clip, plus `.enterTap`; port in Task 8) |
| `CatKitTests/BacklightTests.swift` | | | |
| `CatKitTests/BatteryTests.swift` | | | |
| `CatKitTests/BehaviorGolden/BehaviorGoldenTests.swift` | `tests/golden.rs` | 3 harness self-tests (`num_matches_c_printf`, `trace_is_deterministic`, `every_fixture_has_a_scenario`) + 20 `golden_*` | none. The 20 `golden_*` are `#[ignore = "phase gate (Task 12)"]`; Task 12 removes the markers. Exact text on macOS, 1e-9 token rule elsewhere |
| `CatKitTests/BehaviorGolden/GoldenScenarios.swift` | `tests/support/{events,scenarios,trace}.rs` | support (no tests) | `GoldenEvent`, the event helpers and `GoldenRunner.apply` (`events.rs`); the 20 scenarios, built on demand by name because `forcedWhileAsleep` needs `groom` (`scenarios.rs`); `num`, `line`, `trace` and `GoldenFormat` (`trace.rs`) |
| `CatKitTests/BehaviorStrategyTests.swift` | | | |
| `CatKitTests/CalendarTests.swift` | `tests/calendar.rs` | 7 | none |
| `CatKitTests/CapsLockTests.swift` | | | |
| `CatKitTests/CatBrainTests.swift` | | | |
| `CatKitTests/CatViewWindowTests.swift` | | | |
| `CatKitTests/CatalogBuilderTests.swift` | `tests/catalog_builder.rs` | 9 | `allProblemsAreReportedTogether` (needs `Activity.groom`; port in Task 8), `standardIsTheFeatureModules` and `addingKeepsOwnersAndGivesNewPartsToCore` (need `Activity.groom`/`.earTwitch`/`.eatPopcorn` and every module; port in Task 10). Rule-9 ignores: `parts_in_any_order_build_the_same_catalog` (Task 10), `gesture_clip_clashes_are_reported` (Task 8), `watching_video_has_its_own_status_text` (Task 9), `standard_keeps_todays_orders` (Task 10) |
| `CatKitTests/CatalogTests.swift` | | | |
| `CatKitTests/ChristmasTests.swift` | | | |
| `CatKitTests/ClipEventTests.swift` | `tests/clip_event.rs` | 3 | none |
| `CatKitTests/DecisionTraceTests.swift` | | | |
| `CatKitTests/DozingTests.swift` | | | |
| `CatKitTests/DuckTests.swift` | `tests/duck.rs` | 1 | `duckHidesTheCatBehindTheKeyboard`, `duckKeepsTheKeyboardShadow`, `aSlightDuckDoesntCutTheRestingPaws`, `cutMatchesTheDisplayScale`, `fullDuckHidesTheSantaHat` (`CatRenderer`; phase 2) |
| `CatKitTests/ExtensibilityTests.swift` | | | |
| `CatKitTests/FactTests.swift` | `tests/fact.rs` | 1 | none |
| `CatKitTests/ForelegTests.swift` | `tests/foreleg.rs` | 3 | `clipsMatchTodayOnStandardLayoutAndFollowAMovedFace` and `waveKneadAndStretchKeepTodaysPoints` (need `Activity.groom/wave/stretch` and `ClipSpec.knead`; port in Task 8; `Activity::wave` landed in Task 5). `Clip::stretch_clip`'s peak point is covered by `tests/leaf_types.rs` |
| `CatKitTests/HeadphonesTests.swift` | | | |
| `CatKitTests/KeyboardGeometryTests.swift` | `tests/keyboard_geometry.rs` | 12 | none |
| `CatKitTests/KeyboardLightingTests.swift` | | | |
| `CatKitTests/LayoutLabelTests.swift` |  | 0 | all 7 (Carbon `LayoutLabels`, Mac shell; phase 3) |
| `CatKitTests/ModeTreeTests.swift` | `tests/mode_tree.rs` | 13 | none. Rule-9 ignore: `adding_a_transition_slots_in_by_priority` (Task 10) |
| `CatKitTests/ModuleSettingsStoreTests.swift` | `tests/module_settings_store.rs` | 2 | `optionsKnowTheirModuleAndKey`, `untypedAccessMatchesTyped`, `bedtimeFollowsSleepOptions` (need `SleepModule`'s settings and `isBedtime`; port in Task 8), `legacyValuesCarryOver` (needs `PopcornModule`; port in Task 9). Rule-9 ignore: `save_then_load_round_trips` (Task 8). UserDefaults became an in-memory `SettingsStorage`. New: `settings_keys_match_swift` (Review Focus 4), `memory_storage_coerces_as_user_defaults_does` |
| `CatKitTests/MusicTests.swift` | | | |
| `CatKitTests/NewYearTests.swift` | | | |
| `CatKitTests/NightTests.swift` | | | |
| `CatKitTests/PawPlannerTests.swift` | `tests/paw_planner.rs` | 12 | none |
| `CatKitTests/PlacementTests.swift` | `tests/placement.rs` | 7 | none (plus 2 new: `target_frame_falls_back_to_default_and_lowest_display`, `json_matches_swifts_codable`) |
| `CatKitTests/PopcornTests.swift` | | | |
| `CatKitTests/PreviewContractTests.swift` | | | |
| `CatKitTests/PreviewTests.swift` | | | |
| `CatKitTests/PropsTests.swift` | | | |
| `CatKitTests/RandomnessTests.swift` | | | |
| `CatKitTests/RankTests.swift` | `tests/rank.rs` | 8 | none. Rule-9 ignore: `the_standard_order_is_kept` (Task 10). `switches_do_not_reorder` holds trivially until Tasks 8–10 add the modes it watches |
| `CatKitTests/ReactionTests.swift` | | | |
| `CatKitTests/RendererBenchmark.swift` | | | |
| `CatKitTests/RendererTests.swift` | | | |
| `CatKitTests/ReviewFixTests.swift` | | | |
| `CatKitTests/RigTests.swift` | `tests/rig.rs` | 8 | none |
| `CatKitTests/RoutinesTests.swift` | | | |
| `CatKitTests/ScaleBenchmark.swift` | | | |
| `CatKitTests/SenseLoopTests.swift` | | | |
| `CatKitTests/ShortcutReactionsTests.swift` | | | |
| `CatKitTests/StatsStoreTests.swift` | `tests/stats.rs` | 14 | none. File tests became `from_json`/`to_json` round trips; `streakAcrossDSTChange` keeps its intent with plain `LocalDay`s (the shell owns time zones). New: `reads_the_swift_stats_file`, `local_day_arithmetic`, `local_day_weekday_is_calendar_numbered`, `rejects_files_missing_required_keys` |
| `CatKitTests/StimulusTests.swift` | `tests/stimulus.rs` | 5 | `theViewSendsBedtimeChangedOnlyOnAChange` (`CatView`; phase 2). `stimuli_carry_no_text` checks `Debug` for quoted text instead of reflecting; Task 9 adds its `VideoPlayingChanged`, `HeadphonesChanged` and `KeyboardBacklightChanged` samples, and its `ActivityStarted` sample uses `wave` until `groom` lands (Task 8) |
| `CatKitTests/StrokeDetectorTests.swift` | `tests/stroke_detector.rs` | 4 | none |
| `CatKitTests/SunTests.swift` | `tests/sun.rs` | 3 | `zoneCoordinates` (`ZoneCoordinates` reads the Mac's `zone.tab` for `LocalTime.make`; Mac shell, phase 3) |
| `CatKitTests/Support/TestCat.swift` | `tests/support/test_cat.rs` | support (no tests) | none |
| `CatKitTests/SwitchesTests.swift` | | | |
| `CatKitTests/TeaTests.swift` | | | |
| `CatKitTests/TraitTests.swift` | `tests/trait_set.rs` | 4 | none. Rule-9 ignore: `animation_traits_match_today` (Task 8) |
| `CatKitTests/TypingMetricsTests.swift` | `tests/typing_metrics.rs` | 7 | none |
| `CatKitTests/VideoDetectionTests.swift` | | | |
| `CatKitTests/WakeCallTests.swift` | | | |
| `CatKitTests/WelcomeBackTests.swift` | | | |
