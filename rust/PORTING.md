# Porting ledger

One row per Swift file in `CatKitTests/`. Each task fills its rows: the Rust file, the number of ported tests, and each unported test with its owning phase (2 or 3).

| Swift file | Rust file | Ported | Unported (owning phase) |
|---|---|---|---|
| `CatKitTests/AnimationLayerTests.swift` | | | |
| `CatKitTests/AnimatorTests.swift` | | | |
| `CatKitTests/AttentionBudgetTests.swift` | | | |
| `CatKitTests/BacklightTests.swift` | | | |
| `CatKitTests/BatteryTests.swift` | | | |
| `CatKitTests/BehaviorGolden/BehaviorGoldenTests.swift` | | | |
| `CatKitTests/BehaviorGolden/GoldenScenarios.swift` | | | |
| `CatKitTests/BehaviorStrategyTests.swift` | | | |
| `CatKitTests/CalendarTests.swift` | | | |
| `CatKitTests/CapsLockTests.swift` | | | |
| `CatKitTests/CatBrainTests.swift` | | | |
| `CatKitTests/CatViewWindowTests.swift` | | | |
| `CatKitTests/CatalogBuilderTests.swift` | | | |
| `CatKitTests/CatalogTests.swift` | | | |
| `CatKitTests/ChristmasTests.swift` | | | |
| `CatKitTests/ClipEventTests.swift` | | | |
| `CatKitTests/DecisionTraceTests.swift` | | | |
| `CatKitTests/DozingTests.swift` | | | |
| `CatKitTests/DuckTests.swift` | | | |
| `CatKitTests/ExtensibilityTests.swift` | | | |
| `CatKitTests/FactTests.swift` | | | |
| `CatKitTests/ForelegTests.swift` | `tests/foreleg.rs` | 3 | `clipsMatchTodayOnStandardLayoutAndFollowAMovedFace` and `waveKneadAndStretchKeepTodaysPoints` (need `Activity.groom/wave/stretch` and `ClipSpec.knead`; port in Task 8, `wave` lands in Task 5). `Clip::stretch_clip`'s peak point is covered by `tests/leaf_types.rs` |
| `CatKitTests/HeadphonesTests.swift` | | | |
| `CatKitTests/KeyboardGeometryTests.swift` | `tests/keyboard_geometry.rs` | 12 | none |
| `CatKitTests/KeyboardLightingTests.swift` | | | |
| `CatKitTests/LayoutLabelTests.swift` |  | 0 | all 7 (Carbon `LayoutLabels`, Mac shell; phase 3) |
| `CatKitTests/ModeTreeTests.swift` | | | |
| `CatKitTests/ModuleSettingsStoreTests.swift` | | | |
| `CatKitTests/MusicTests.swift` | | | |
| `CatKitTests/NewYearTests.swift` | | | |
| `CatKitTests/NightTests.swift` | | | |
| `CatKitTests/PawPlannerTests.swift` | | | |
| `CatKitTests/PlacementTests.swift` | `tests/placement.rs` | 7 | none (plus 2 new: `target_frame_falls_back_to_default_and_lowest_display`, `json_matches_swifts_codable`) |
| `CatKitTests/PopcornTests.swift` | | | |
| `CatKitTests/PreviewContractTests.swift` | | | |
| `CatKitTests/PreviewTests.swift` | | | |
| `CatKitTests/PropsTests.swift` | | | |
| `CatKitTests/RandomnessTests.swift` | | | |
| `CatKitTests/RankTests.swift` | | | |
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
| `CatKitTests/StimulusTests.swift` | | | |
| `CatKitTests/StrokeDetectorTests.swift` | | | |
| `CatKitTests/SunTests.swift` | | | |
| `CatKitTests/Support/TestCat.swift` | | | |
| `CatKitTests/SwitchesTests.swift` | | | |
| `CatKitTests/TeaTests.swift` | | | |
| `CatKitTests/TraitTests.swift` | | | |
| `CatKitTests/TypingMetricsTests.swift` | | | |
| `CatKitTests/VideoDetectionTests.swift` | | | |
| `CatKitTests/WakeCallTests.swift` | | | |
| `CatKitTests/WelcomeBackTests.swift` | | | |
