# Porting ledger

One row per Swift file in `CatKitTests/`. Each task fills its rows: the Rust file, the number of ported tests, and each unported test with its owning phase (2 or 3).

| Swift file | Rust file | Ported | Unported (owning phase) |
|---|---|---|---|
| `CatKitTests/AnimationLayerTests.swift` | `tests/animation_layer.rs` | 11 | none |
| `CatKitTests/AnimatorTests.swift` | `tests/animator.rs` | 12 | none |
| `CatKitTests/AttentionBudgetTests.swift` | `tests/attention_budget.rs` | 5 | none. `NudgeEveryTick` and `nudgingCat` (also used by `DecisionTraceTests` and `CatalogBuilderTests`) live in `tests/support/mod.rs`; Swift's unused `tracing:` parameter of `nudgingCat` is dropped |
| `CatKitTests/BacklightTests.swift` | `tests/backlight.rs` | 8 | `lightingFollowsTheLevelSmoothly`, `lightingSettlesAtZero`, `lightingFadesWithThePropsPopInAndLeave` (`KeyboardBacklightDrawing`; phase 2) |
| `CatKitTests/BatteryTests.swift` | `tests/battery.rs` | 5 | none |
| `CatKitTests/BehaviorGolden/BehaviorGoldenTests.swift` | `tests/golden.rs` | 3 harness self-tests (`num_matches_c_printf`, `trace_is_deterministic`, `every_fixture_has_a_scenario`) + 20 `golden_*` | none. The 20 `golden_*` run by default (the phase 1 gate, Task 12): 20/20 byte-identical on macOS, 1e-9 token rule elsewhere |
| `CatKitTests/BehaviorGolden/GoldenScenarios.swift` | `tests/support/{events,scenarios,trace}.rs` | support (no tests) | `GoldenEvent`, the event helpers and `GoldenRunner.apply` (`events.rs`); the 20 scenarios, built by name, one per test (`scenarios.rs`); `num`, `line`, `trace` and `GoldenFormat` (`trace.rs`) |
| `CatKitTests/BehaviorStrategyTests.swift` | `tests/behavior_strategy.rs` | 21 | none. Swift's `type(of:) ==` checks are `support::is` (a downcast) |
| `CatKitTests/CalendarTests.swift` | `tests/calendar.rs` | 7 | none |
| `CatKitTests/CapsLockTests.swift` | `tests/caps_lock.rs` | 3 | `theSystemFlagMapsToCapsLock` (`EventTapLogic`, Mac shell; phase 3), `theLightSitsOnTheCapsLockKey` (`CapsLockLight`'s drawing; phase 2) |
| `CatKitTests/CatBrainTests.swift` | `tests/cat_brain.rs` | 27 | none |
| `CatKitTests/CatViewWindowTests.swift` |  | 0 | `leavingTheWindowStopsThePurr` (`CatView` in an `NSWindow`; Mac shell, phase 3) |
| `CatKitTests/CatalogBuilderTests.swift` | `tests/catalog_builder.rs` | 12 | none. New: `tests/standard_catalog.rs::standard_modules_in_swift_order` and `settings_order_matches_swift` (Review Focus 3: the standard module ids and Settings' order, in Swift's order) |
| `CatKitTests/CatalogTests.swift` | `tests/catalog.rs` | 12 | none. Its `stubClip` is `support::stub_clip`; `problems(modes:activities:clips:)`'s defaults (`LayerSpec.standard`, the standard reactions, no props) are passed explicitly |
| `CatKitTests/ChristmasTests.swift` | `tests/christmas.rs` | 8 | `hatDrawsOverHeadphones`, `hatStaysOverHeadphonesPutOnLater` (`CatRenderer`; phase 2); `snowFalls`, `nearFlakesNeverReachTheKeyboard` (`FallingSnowDrawing`; phase 2); `settledSnowGrows`, `settledSnowFadesInWithTheOthers` (`SettledSnowDrawing`; phase 2). `ChristmasTests` and `ChristmasMotionTests` |
| `CatKitTests/ClipEventTests.swift` | `tests/clip_event.rs` | 3 | none |
| `CatKitTests/DecisionTraceTests.swift` | `tests/decision_trace.rs` | 5 | none |
| `CatKitTests/DozingTests.swift` | `tests/dozing.rs` | 12 | none |
| `CatKitTests/DuckTests.swift` | `tests/duck.rs` (1), `../catav-draw/tests/duck.rs` (4) | 5 | `fullDuckHidesTheSantaHat` (the Santa hat's art; phase 2, Task 7). `duckKeepsTheKeyboardShadow` walks the display list from the canvas to `shadowGroup` for a mask; `cutMatchesTheDisplayScale` (Swift: the cut's `contentsScale` is 4) renders `upper` at 4 px per unit and checks the head ends at the cut in one pixel row, since a display-list mask is drawn at the target's own resolution |
| `CatKitTests/ExtensibilityTests.swift` | `tests/extensibility.rs` | 7 | none. `PointerInRightEdge`, `HeadDip` and `HeadDipLayer` live in `tests/support/mod.rs` |
| `CatKitTests/FactTests.swift` | `tests/fact.rs` | 1 | none |
| `CatKitTests/ForelegTests.swift` | `tests/foreleg.rs` | 5 | none. `tests/leaf_types.rs` also checks `Clip::stretch_clip`'s peak point on the builder itself, and its slow-blink variant's length |
| `CatKitTests/HeadphonesTests.swift` | `tests/headphones.rs` | 6 | `detectionTable` (`HeadphonesDetection`, the Mac's audio devices; phase 3); `theThemeAccessoryUsesTheSharedArt`, `HeadphonesLookTests.headphonesUseTheHeadphonesLook`, `HeadphonesLookTests.noSecondPairWhenTheThemeWearsHeadphones` (`HeadphonesArt`, `CatRenderer`; phase 2) |
| `CatKitTests/KeyboardGeometryTests.swift` | `tests/keyboard_geometry.rs` | 12 | none |
| `CatKitTests/KeyboardLightingTests.swift` | `../catav-draw/tests/keyboard.rs` | 4 | none. `LightProp`'s drawing is a `PropArt` registered for `testLight`. `underglowHasShadowPath` reads the underglow node's shadow: its own path on screen, none under `render(in:)` (which ignores shadow paths); `labelShadowOpacity` is "no key label node casts a shadow" |
| `CatKitTests/LayoutLabelTests.swift` |  | 0 | all 7 (Carbon `LayoutLabels`, Mac shell; phase 3) |
| `CatKitTests/ModeTreeTests.swift` | `tests/mode_tree.rs` | 13 | none |
| `CatKitTests/ModuleSettingsStoreTests.swift` | `tests/module_settings_store.rs` | 6 | none. UserDefaults became an in-memory `SettingsStorage`. New: `settings_keys_match_swift` (Review Focus 4; loads through the standard modules), `memory_storage_coerces_as_user_defaults_does` |
| `CatKitTests/MusicTests.swift` | `tests/music.rs` | 8 | none. `classifyTheApps` checks `AudioActivity::classify` (the Mac sensor's pure classification, kept in the core); `videoIsWatchedForMusicToo` checks `VideoSense` (`modules/popcorn/video_playing_changed.rs`) |
| `CatKitTests/NewYearTests.swift` | `tests/new_year.rs` | 25 | `garlandFollowsTheKeyboard` (`GarlandDrawing`; phase 2), `scarfStandsInForABowTie` (`CatRenderer`; phase 2). `countdownLightsZeroThenOne` is ported for the prop's state; its `CountdownDrawing` half (which key lights) is phase 2. `NewYearWindowTests`, `GarlandTests`, `HolidayScarfTests`, `FireworksTests` and `MidnightTests` |
| `CatKitTests/NightTests.swift` | `tests/night.rs` | 5 | `rendererDimsButEyesAndLitKeysStay` (`CatRenderer`; phase 2) |
| `CatKitTests/PawPlannerTests.swift` | `tests/paw_planner.rs` | 12 | none |
| `CatKitTests/PlacementTests.swift` | `tests/placement.rs` | 7 | none (plus 2 new: `target_frame_falls_back_to_default_and_lowest_display`, `json_matches_swifts_codable`) |
| `CatKitTests/PopcornTests.swift` | `tests/popcorn.rs` | 14 | none. `heapLowersInThreeStages` checks `PopcornBucket::stage` (Swift's `PopcornBucketDrawing.stage`: a pure helper, ported with the prop's logic) |
| `CatKitTests/PreviewContractTests.swift` | `tests/preview_contract.rs` | 6 | none. `everyPreviewShowsWhatItPromises(fps:)` runs both of its arguments (30, 60) in one test |
| `CatKitTests/PreviewTests.swift` | `tests/preview.rs` (11), `tests/session.rs` (2) | 13 | `playerIsReleasedWithItsView` (ARC: the player and its view free each other; phase 3); the live-clock half of `liveSkipContinuesFromTheSkippedTime` (the display's time; Mac shell, phase 3). `PreviewTests`, `PreviewPlayerTests` and `PreviewOptionFollowUpTests`. `liveSkipContinuesFromTheSkippedTime` (its manual-clock part) and `hooksSeeEveryStep` check `CatSession`. The player runs on a `CatSession`, as Swift's on a `CatView`: `skipAdvancesTheBrainBySeconds` checks `PreviewPlayer::skip` (`CatView.skip`) and `aFixedSeedPlaysTheSame` replays the player's fixed seed; Swift's `onFrame` probes read the frame `advance` returns |
| `CatKitTests/PropsTests.swift` | `tests/props.rs` | 5 | `drawingsSeeTheKeyboard`, `neckPartStandsInForTheThemeAccessory`, `anchorsDrawAtTheirDepth`, `earPartsRotateWithTheEars`, `rendererRethemesPropDrawings`, `rendererDrawsAndHidesProps`, `rendererPlacesPartsAtTheirAnchors` (`CatRenderer`; phase 2), `bucketLeavesAsBefore` (`PopcornBucketDrawing`; phase 2). The test props are all kept (the drawing-only `Rig`, `Depths` and `NeckProp` as `NeverShown`), so the catalog is Swift's |
| `CatKitTests/RandomnessTests.swift` | `tests/randomness.rs` | 3 | none |
| `CatKitTests/RankTests.swift` | `tests/rank.rs` | 8 | none |
| `CatKitTests/ReactionTests.swift` | `tests/reaction.rs` | 4 | none |
| `CatKitTests/RendererBenchmark.swift` |  | 0 | `newYearPropsStayWithinTheEnergyBudget`, `christmasPropsStayWithinTheEnergyBudget` (`CatRenderer`; phase 2) |
| `CatKitTests/RendererTests.swift` | `../catav-draw/tests/renderer.rs` (4), `../catav-draw/tests/theme.rs` | 4 | none. Snapshots rasterize the renderer's display list at 200 × 172 pt, scale 2; `themeChangeRecolorsFur` is also covered as palette values by `theme.rs::theme_change_recolors_fur`. New in `renderer.rs`: `iso_and_jis_draw_every_cap` (Review Focus 3), `a_new_renderer_shows_the_resting_cat`, `every_standard_prop_has_art` (ignored until Task 8). New: `../catav-draw/tests/union.rs` (6: `union_outline`'s domain, the raised paw's `taperedLimb ∪ mitten` across its range, and the checker caught failing) |
| `CatKitTests/ReviewFixTests.swift` | `tests/review_fix.rs` (8), `src/behavior/cat_brain.rs`'s tests (2), `tests/session.rs` (2) | 12 | `revokeThenRegrant`, `grantWhoseTapFailsNeedsRelaunch` (`PermissionTracker`; phase 3), `purrRendersOnBackgroundThread` (`PurrGenerator`, `AVAudioEngine`; phase 3). `pendingCommandsAreCapped` and `pendingGesturesAreCapped` read crate-private caps (rule 8). `ReviewFixViewTests` (`pausedViewDoesNotQueueOrPopKeys`, `mirroringPausedKeepsNoPopupText`) check `CatSession`: `renderer.activePopupCount` is `popups().len()`, `renderer.downKeys` the last frame's `pressed_keys`; `mirroring_paused_keeps_no_popup_text` also checks (in `Debug`) that no text was kept. New in `tests/session.rs`: `popup_text_expires_and_is_redacted` (Review Focus 4), `skip_draws_only_its_last_step`, `popups_go_over_the_canonical_key`, `frame_rate_and_status_text_follow_the_mode` |
| `CatKitTests/RigTests.swift` | `tests/rig.rs` | 8 | none |
| `CatKitTests/RoutinesTests.swift` | `tests/routines.rs` | 23 | none (`RoutinesTests` and `RoutineArtTests`) |
| `CatKitTests/ScaleBenchmark.swift` | `tests/scale_benchmark.rs` | 1 | none. Runs only with `CATAV_BENCH=1` (Swift's `.enabled(if:)`), in release: `CATAV_BENCH=1 cargo test --release --test scale_benchmark -- --nocapture` |
| `CatKitTests/SenseLoopTests.swift` |  | 0 | all 5: `readsOnlyWhileWanted`, `sendsOnlyChanges`, `becomingWantedReadsAtOnce`, `hidingTheCatSendsTheOffReadingOnce`, `comingBackReportsTheFirstReadingEvenIfUnchanged` (`SenseLoop`, the app's polled sensors; Mac shell, phase 3) |
| `CatKitTests/ShortcutReactionsTests.swift` | `tests/shortcut_reactions.rs` | 10 | none |
| `CatKitTests/StatsStoreTests.swift` | `tests/stats.rs` | 13 | none. File tests became `from_json`/`to_json` round trips; `streakAcrossDSTChange` keeps its intent with plain `LocalDay`s (the shell owns time zones). New: `reads_the_swift_stats_file`, `local_day_arithmetic`, `local_day_weekday_is_calendar_numbered`, `rejects_files_missing_required_keys` |
| `CatKitTests/StimulusTests.swift` | `tests/stimulus.rs` (5), `tests/session.rs` (1) | 6 | none. `theViewSendsBedtimeChangedOnlyOnAChange` checks `CatSession::set_bedtime`; `SeenStimuli` and `RecordingProjection` live in `tests/support/mod.rs`. `stimuli_carry_no_text` checks `Debug` for quoted text (`"` for a string, `'` for a `char`) instead of reflecting, over all 16 of Swift's samples |
| `CatKitTests/StrokeDetectorTests.swift` | `tests/stroke_detector.rs` | 4 | none |
| `CatKitTests/SunTests.swift` | `tests/sun.rs` | 3 | `zoneCoordinates` (`ZoneCoordinates` reads the Mac's `zone.tab` for `LocalTime.make`; Mac shell, phase 3) |
| `CatKitTests/Support/TestCat.swift` | `tests/support/test_cat.rs` | support (no tests) | none |
| `CatKitTests/SwitchesTests.swift` | `tests/switches.rs` | 14 | none (`SwitchesTests` and `FrictionTests`). `everyPoseChannelIsInTheTraceFormat` marks each `Pose::SCALAR_CHANNELS` entry with a value of its own and finds it once in `support::trace::columns`/`added` (Swift compares key paths) |
| `CatKitTests/TeaTests.swift` | `tests/tea.rs` | 8 | `TeaMotionTests.steamDrifts` (`TeaMugDrawing`'s steam; phase 2), `TeaReviewFixTests.localTimeIsGregorian` (`LocalTime.make`, the Mac shell's calendar; phase 3). `mugDoesNotJumpWhenTakenOrSetDown` measures with `TeaMug::CX` and `TeaMug::GRIP` (Swift's `TeaMugDrawing.cx`/`grip`) |
| `CatKitTests/TraitTests.swift` | `tests/trait_set.rs` | 4 | none |
| `CatKitTests/TypingMetricsTests.swift` | `tests/typing_metrics.rs` | 7 | none |
| `CatKitTests/VideoDetectionTests.swift` |  | 0 | `videoDetectionIgnoresCallsPresentationsAndCatav`, `keepAwakeToolsAreNotVideos` (`VideoDetection`, the Mac's power assertions; Mac shell, phase 3) |
| `CatKitTests/WakeCallTests.swift` | `tests/wake_call.rs` | 3 | none |
| `CatKitTests/WelcomeBackTests.swift` | `tests/welcome_back.rs` | 7 | none (`WelcomeBackTests` and `WelcomeBackReviewTests`) |
