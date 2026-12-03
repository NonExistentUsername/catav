# Phase 3 map: the Mac shell (2026-12-03)

Read-only survey for the phase 3 plan (spec `docs/superpowers/specs/2026-12-02-rust-core-multiplatform-design.md` §4 "The Mac bridge", §5 item 3; carries in `docs/superpowers/notes/2026-12-03-phase2-handoff.md`). Everything below was checked in code on `main` at 91642f8; `file:line` cites are to that tree. "MISSING" = no Rust equivalent found. `core:` = `rust/catav-core/src/`, `draw:` = `rust/catav-draw/src/`.

Class key: CORE ported to catav-core; DRAW ported to catav-draw; SHELL Mac-native platform code (or pure logic that only the Mac shell uses and that Rust does not have); GLUE ties CatKit together and is replaced by the bridge; APP already in `Catav/`.

## 1. Inventory

Totals: CatKit 205 files / 13,470 lines (Swift; `wc -l`); Catav 28 files / 2,838 lines; catsnap 3 files / 605 lines. CatKit by class: 169 CORE, 7 DRAW, 17 CORE+DRAW (props: logic in core, art in draw), 4 CORE+SHELL, 7 SHELL, 1 GLUE+SHELL (`CatView`). Every other CatKit file already has a Rust twin of the same snake_case name (checked by `find`).

### 1a. CatKit/ (one line per file; Rust twin is the same name unless noted)

| path under CatKit/ | ln | class | Rust twin (core: = rust/catav-core/src/, draw: = rust/catav-draw/src/) and notes |
|---|--:|---|---|
| Animation/AnimationLayer.swift | 127 | CORE | core:animation/animation_layer.rs |
| Animation/CatAnimator.swift | 87 | CORE | core:animation/cat_animator.rs |
| Animation/Clips.swift | 167 | CORE | core:animation/clips.rs |
| Animation/Pose.swift | 104 | CORE | core:animation/pose.rs |
| Animation/Layers/BlinkLayer.swift | 38 | CORE | core:animation/layers/blink_layer.rs |
| Animation/Layers/BreathingLayer.swift | 38 | CORE | core:animation/layers/breathing_layer.rs |
| Animation/Layers/ClipLayer.swift | 116 | CORE | core:animation/layers/clip_layer.rs |
| Animation/Layers/EarFlickLayer.swift | 30 | CORE | core:animation/layers/ear_flick_layer.rs |
| Animation/Layers/GazeLayer.swift | 35 | CORE | core:animation/layers/gaze_layer.rs |
| Animation/Layers/LandBumpLayer.swift | 25 | CORE | core:animation/layers/land_bump_layer.rs |
| Animation/Layers/LimitsLayer.swift | 17 | CORE | core:animation/layers/limits_layer.rs |
| Animation/Layers/ModePoseLayer.swift | 58 | CORE | core:animation/layers/mode_pose_layer.rs |
| Animation/Layers/PawsLayer.swift | 175 | CORE | core:animation/layers/paws_layer.rs |
| Animation/Layers/PostureLayer.swift | 43 | CORE | core:animation/layers/posture_layer.rs |
| Animation/Layers/PropsLayer.swift | 85 | CORE | core:animation/layers/props_layer.rs |
| Animation/Layers/PurrLayer.swift | 23 | CORE | core:animation/layers/purr_layer.rs |
| Animation/Layers/TailLayer.swift | 39 | CORE | core:animation/layers/tail_layer.rs |
| Animation/Layers/ZzzLayer.swift | 21 | CORE | core:animation/layers/zzz_layer.rs |
| Audio/PurrGenerator.swift | 63 | SHELL | AVAudioEngine source node, brown-noise purr (atomics for volume/play); feeds speakers only; used by Catav/Audio/PurrSynth. -> none (Rust only has OnPurrChanged hook) |
| Behavior/Activities/WaveActivity.swift | 20 | CORE | core:behavior/activities/wave_activity.rs |
| Behavior/Activity.swift | 43 | CORE | core:behavior/activity.rs |
| Behavior/ActivityEngine.swift | 39 | CORE | core:behavior/activity_engine.rs |
| Behavior/ActivityPicker.swift | 55 | CORE | core:behavior/activity_picker.rs |
| Behavior/BehaviorCatalog.swift | 161 | CORE | core:behavior/behavior_catalog.rs |
| Behavior/BehaviorPreview.swift | 133 | CORE | core:behavior/behavior_preview.rs |
| Behavior/CapsLockLight.swift | 40 | CORE+DRAW | core:behavior/caps_lock_light.rs + draw:props/caps_lock_light.rs (logic/art split) |
| Behavior/CatalogBuilder.swift | 151 | CORE | core:behavior/catalog_builder.rs |
| Behavior/CatBrain.swift | 241 | CORE | core:behavior/cat_brain.rs |
| Behavior/CoreModule.swift | 30 | CORE | core:behavior/core_module.rs |
| Behavior/Decision.swift | 28 | CORE | core:behavior/decision.rs |
| Behavior/Gesture.swift | 30 | CORE | core:behavior/gesture.rs |
| Behavior/KeyMirror.swift | 121 | CORE | core:behavior/key_mirror.rs |
| Behavior/Module.swift | 35 | CORE | core:behavior/module.rs |
| Behavior/ModuleSettings.swift | 156 | CORE | core:behavior/module_settings.rs |
| Behavior/ModuleSettingsStore.swift | 67 | CORE+SHELL | key scheme + load/save/migrate over UserDefaults; CORE logic takes a SettingsStorage; the UserDefaults adapter is SHELL. -> core:behavior/module_settings_store.rs + settings_storage.rs (trait, MemoryStorage) |
| Behavior/PawPlanner.swift | 72 | CORE | core:behavior/paw_planner.rs |
| Behavior/PreviewPlayer.swift | 80 | CORE | sandbox cat per ▶ preview (CatView-based). -> core:behavior/preview_player.rs |
| Behavior/Props.swift | 100 | CORE | core:behavior/props.rs |
| Behavior/StandardCatalog.swift | 38 | CORE | core:behavior/standard_catalog.rs |
| Behavior/StrokeDetector.swift | 41 | CORE | core:behavior/stroke_detector.rs |
| Behavior/TypingMetrics.swift | 75 | CORE | core:behavior/typing_metrics.rs |
| Behavior/Gestures/LandingGesture.swift | 14 | CORE | core:behavior/gestures/landing_gesture.rs |
| Behavior/Modes/AttendingBranch.swift | 6 | CORE | core:behavior/modes/attending_branch.rs |
| Behavior/Modes/AwakeBranch.swift | 6 | CORE | core:behavior/modes/awake_branch.rs |
| Behavior/Modes/BrainFacts.swift | 121 | CORE | core:behavior/modes/brain_facts.rs |
| Behavior/Modes/CommonStrategies.swift | 83 | CORE | core:behavior/modes/common_strategies.rs |
| Behavior/Modes/Conditions.swift | 28 | CORE | core:behavior/modes/conditions.rs |
| Behavior/Modes/CoveringEyesMode.swift | 31 | CORE | core:behavior/modes/covering_eyes_mode.rs |
| Behavior/Modes/DraggedMode.swift | 29 | CORE | core:behavior/modes/dragged_mode.rs |
| Behavior/Modes/IdleMode.swift | 9 | CORE | core:behavior/modes/idle_mode.rs |
| Behavior/Modes/Mode.swift | 24 | CORE | core:behavior/modes/mode.rs |
| Behavior/Modes/ModeTraits.swift | 61 | CORE | core:behavior/modes/mode_traits.rs |
| Behavior/Modes/ModeTree.swift | 295 | CORE | core:behavior/modes/mode_tree.rs |
| Behavior/Modes/Priority.swift | 81 | CORE | core:behavior/modes/priority.rs |
| Behavior/Modes/RestingBranch.swift | 8 | CORE | core:behavior/modes/resting_branch.rs |
| Behavior/Modes/RootBranch.swift | 6 | CORE | core:behavior/modes/root_branch.rs |
| Behavior/Modes/Strategies.swift | 123 | CORE | core:behavior/modes/strategies.rs |
| Behavior/Modes/Trait.swift | 37 | CORE | core:behavior/modes/trait.rs |
| Behavior/Modes/TypingMode.swift | 29 | CORE | core:behavior/modes/typing_mode.rs |
| Behavior/Reactions/AttentionBudget.swift | 22 | CORE | core:behavior/reactions/attention_budget.rs |
| Behavior/Reactions/LandingRule.swift | 11 | CORE | core:behavior/reactions/landing_rule.rs |
| Behavior/Reactions/ReactionRule.swift | 18 | CORE | core:behavior/reactions/reaction_rule.rs |
| Behavior/Senses/CalendarFact.swift | 62 | CORE | core:behavior/senses/calendar_fact.rs |
| Behavior/Senses/KeyboardProjection.swift | 29 | CORE | core:behavior/senses/keyboard_projection.rs |
| Behavior/Senses/LocalTime.swift | 45 | CORE+SHELL | struct = CORE; LocalTime.make(at:timeZone:region:) uses Calendar/TimeZone/Locale + ZoneCoordinates = SHELL. Feeds LocalTime stimulus (sent every 0.5 s poll). -> core:behavior/senses/local_time.rs (struct only; make() not ported) |
| Behavior/Senses/PointerProjection.swift | 21 | CORE | core:behavior/senses/pointer_projection.rs |
| Behavior/Senses/Projection.swift | 16 | CORE | core:behavior/senses/projection.rs |
| Behavior/Senses/RequestsProjection.swift | 35 | CORE | core:behavior/senses/requests_projection.rs |
| Behavior/Senses/Stimulus.swift | 103 | CORE | core:behavior/senses/stimulus.rs |
| Behavior/Senses/Sun.swift | 72 | CORE+SHELL | Sun.day = CORE; ZoneCoordinates reads /usr/share/zoneinfo/zone.tab = SHELL. -> core:behavior/senses/sun.rs (Sun only) |
| Behavior/Senses/SystemProjection.swift | 20 | CORE | core:behavior/senses/system_projection.rs |
| Cat.swift | 53 | CORE | brain + animator wired once; CatFrame. -> core:cat.rs |
| Input/EventTapLogic.swift | 67 | SHELL | CGEvent -> KeyEvent (keycode, unicode string, device modifier masks); decides re-enable of tap. Feeds KeyInput via CatView.handle. -> builds core:input/key_event.rs KeyEvent; decision logic not ported |
| Input/HeadphonesDetection.swift | 26 | SHELL | pure table: transport/data-source/name -> headphones yes/no. Feeds HeadphonesChanged. -> none (caller side of core:modules/headphones) |
| Input/KeyEvent.swift | 50 | CORE | KeyEvent + ModifierSet + producesCharacter. -> core:input/key_event.rs |
| Input/SenseLoop.swift | 68 | SHELL | polled-sense scheduler (every N ticks, wanted(settings,onScreen), only changes, offReading). Feeds KeyboardBacklightChanged, VideoPlayingChanged, BatteryChanged, AudioActivityChanged. -> none (wants/should_report predicates exist in core) |
| Input/VideoDetection.swift | 36 | SHELL | pure: display-awake power assertions -> "video playing" (ignore list). Feeds VideoPlayingChanged. -> none (core:modules/popcorn/video_playing_changed.rs has VideoSense::wanted only) |
| Keyboard/KeyboardGeometry.swift | 170 | CORE | core:keyboard/keyboard_geometry.rs |
| Keyboard/KeyCode.swift | 56 | CORE | KeyCode + roles. -> core:keyboard/key_code.rs |
| Keyboard/LayoutLabels.swift | 62 | SHELL | Carbon TIS/UCKeyTranslate: physical layout (ANSI/ISO/JIS) + keycap labels. Feeds geometry and renderer labels. -> none (core:keyboard/us_key_labels.rs is the fallback only) |
| Keyboard/USKeyLabels.swift | 15 | CORE | core:keyboard/us_key_labels.rs |
| Modules/Backlight/KeyboardBacklightChanged.swift | 29 | CORE | core:modules/keyboard_backlight/keyboard_backlight_changed.rs |
| Modules/Backlight/KeyboardBacklightModule.swift | 56 | CORE | core:modules/keyboard_backlight/keyboard_backlight_module.rs |
| Modules/Backlight/KeyboardBacklightPreviews.swift | 24 | CORE | core:modules/keyboard_backlight/keyboard_backlight_previews.rs |
| Modules/Backlight/KeyboardBacklightProp.swift | 46 | CORE+DRAW | core:modules/keyboard_backlight/keyboard_backlight_prop.rs + draw:props/keyboard_backlight/keyboard_backlight_prop.rs (logic/art split) |
| Modules/Battery/BatteryFact.swift | 53 | CORE | core:modules/battery/battery_fact.rs |
| Modules/Battery/BatteryGestures.swift | 14 | CORE | core:modules/battery/battery_gestures.rs |
| Modules/Battery/BatteryModes.swift | 45 | CORE | core:modules/battery/battery_modes.rs |
| Modules/Battery/BatteryModule.swift | 23 | CORE | core:modules/battery/battery_module.rs |
| Modules/Battery/BatteryPreviews.swift | 20 | CORE | core:modules/battery/battery_previews.rs |
| Modules/Battery/ChargingBolt.swift | 54 | CORE+DRAW | core:modules/battery/charging_bolt.rs + draw:props/battery/charging_bolt.rs (logic/art split) |
| Modules/BreakReminders/BreakConditions.swift | 9 | CORE | core:modules/break_reminders/break_conditions.rs |
| Modules/BreakReminders/BreakNudgeMode.swift | 35 | CORE | core:modules/break_reminders/break_nudge_mode.rs |
| Modules/BreakReminders/BreakRemindersModule.swift | 32 | CORE | core:modules/break_reminders/break_reminders_module.rs |
| Modules/BreakReminders/BreakRemindersPreviews.swift | 12 | CORE | core:modules/break_reminders/break_reminders_previews.rs |
| Modules/Christmas/ChristmasFact.swift | 18 | CORE | core:modules/christmas/christmas_fact.rs |
| Modules/Christmas/ChristmasModule.swift | 49 | CORE | core:modules/christmas/christmas_module.rs |
| Modules/Christmas/ChristmasPreviews.swift | 25 | CORE | core:modules/christmas/christmas_previews.rs |
| Modules/Christmas/FallingSnow.swift | 81 | CORE+DRAW | core:modules/christmas/falling_snow.rs + draw:props/christmas/falling_snow.rs (logic/art split) |
| Modules/Christmas/SantaHat.swift | 108 | CORE+DRAW | core:modules/christmas/santa_hat.rs + draw:props/christmas/santa_hat.rs (logic/art split) |
| Modules/Christmas/SettledSnow.swift | 108 | CORE+DRAW | core:modules/christmas/settled_snow.rs + draw:props/christmas/settled_snow.rs (logic/art split) |
| Modules/Christmas/SnowShakeLayer.swift | 51 | CORE | core:modules/christmas/snow_shake_layer.rs |
| Modules/Dozing/DozeBobLayer.swift | 25 | CORE | core:modules/dozing/doze_bob_layer.rs |
| Modules/Dozing/DozeFact.swift | 62 | CORE | core:modules/dozing/doze_fact.rs |
| Modules/Dozing/DozingAtKeysMode.swift | 77 | CORE | core:modules/dozing/dozing_at_keys_mode.rs |
| Modules/Dozing/DozingModule.swift | 31 | CORE | core:modules/dozing/dozing_module.rs |
| Modules/Dozing/DozingPreviews.swift | 20 | CORE | core:modules/dozing/dozing_previews.rs |
| Modules/Headphones/HeadphonesChanged.swift | 7 | CORE | core:modules/headphones/headphones_changed.rs |
| Modules/Headphones/HeadphonesFact.swift | 15 | CORE | core:modules/headphones/headphones_fact.rs |
| Modules/Headphones/HeadphonesModule.swift | 21 | CORE | core:modules/headphones/headphones_module.rs |
| Modules/Headphones/HeadphonesMotionLayer.swift | 27 | CORE | core:modules/headphones/headphones_motion_layer.rs |
| Modules/Headphones/HeadphonesPreviews.swift | 9 | CORE | core:modules/headphones/headphones_previews.rs |
| Modules/Headphones/HeadphonesProp.swift | 49 | CORE+DRAW | core:modules/headphones/headphones_prop.rs + draw:props/headphones/headphones_prop.rs (logic/art split) |
| Modules/Headphones/PutOnHeadphones.swift | 31 | CORE | core:modules/headphones/put_on_headphones.rs |
| Modules/IdleLife/EarTwitchActivity.swift | 16 | CORE | core:modules/idle_life/ear_twitch_activity.rs |
| Modules/IdleLife/GroomActivity.swift | 26 | CORE | core:modules/idle_life/groom_activity.rs |
| Modules/IdleLife/IdleLifeModule.swift | 20 | CORE | core:modules/idle_life/idle_life_module.rs |
| Modules/IdleLife/IdleLifePreviews.swift | 20 | CORE | core:modules/idle_life/idle_life_previews.rs |
| Modules/IdleLife/LookAroundActivity.swift | 17 | CORE | core:modules/idle_life/look_around_activity.rs |
| Modules/IdleLife/SitShiftActivity.swift | 15 | CORE | core:modules/idle_life/sit_shift_activity.rs |
| Modules/IdleLife/SlowBlinkActivity.swift | 15 | CORE | core:modules/idle_life/slow_blink_activity.rs |
| Modules/IdleLife/StretchActivity.swift | 10 | CORE | core:modules/idle_life/stretch_activity.rs |
| Modules/IdleLife/TailCurlActivity.swift | 16 | CORE | core:modules/idle_life/tail_curl_activity.rs |
| Modules/IdleLife/YawnActivity.swift | 22 | CORE | core:modules/idle_life/yawn_activity.rs |
| Modules/Music/ListeningModes.swift | 63 | CORE | core:modules/music/listening_modes.rs |
| Modules/Music/MusicFact.swift | 77 | CORE | core:modules/music/music_fact.rs |
| Modules/Music/MusicModule.swift | 22 | CORE | core:modules/music/music_module.rs |
| Modules/Music/MusicPreviews.swift | 17 | CORE | core:modules/music/music_previews.rs |
| Modules/NewYear/Countdown.swift | 40 | CORE+DRAW | core:modules/new_year/countdown.rs + draw:props/new_year/countdown.rs (logic/art split) |
| Modules/NewYear/Fireworks.swift | 242 | CORE+DRAW | core:modules/new_year/fireworks.rs + draw:props/new_year/fireworks.rs (logic/art split) |
| Modules/NewYear/FireworksSchedule.swift | 61 | CORE | core:modules/new_year/fireworks_schedule.rs |
| Modules/NewYear/Garland.swift | 186 | CORE+DRAW | core:modules/new_year/garland.rs + draw:props/new_year/garland.rs (logic/art split) |
| Modules/NewYear/GarlandLights.swift | 67 | CORE | core:modules/new_year/garland_lights.rs |
| Modules/NewYear/GlanceUpRule.swift | 27 | CORE | core:modules/new_year/glance_up_rule.rs |
| Modules/NewYear/HolidayScarf.swift | 160 | CORE+DRAW | core:modules/new_year/holiday_scarf.rs + draw:props/new_year/holiday_scarf.rs (logic/art split) |
| Modules/NewYear/NewYearClock.swift | 37 | CORE | core:modules/new_year/new_year_clock.rs |
| Modules/NewYear/NewYearFact.swift | 47 | CORE | core:modules/new_year/new_year_fact.rs |
| Modules/NewYear/NewYearModule.swift | 73 | CORE | core:modules/new_year/new_year_module.rs |
| Modules/NewYear/NewYearPreviews.swift | 29 | CORE | core:modules/new_year/new_year_previews.rs |
| Modules/NewYear/NewYearsEveMode.swift | 55 | CORE | core:modules/new_year/new_years_eve_mode.rs |
| Modules/NewYear/Sparkler.swift | 122 | CORE+DRAW | core:modules/new_year/sparkler.rs + draw:props/new_year/sparkler.rs (logic/art split) |
| Modules/NightEyes/NightEyesModule.swift | 37 | CORE | core:modules/night_eyes/night_eyes_module.rs |
| Modules/NightEyes/NightEyesPreviews.swift | 26 | CORE | core:modules/night_eyes/night_eyes_previews.rs |
| Modules/NightEyes/NightFact.swift | 45 | CORE | core:modules/night_eyes/night_fact.rs |
| Modules/NightEyes/NightLight.swift | 28 | CORE+DRAW | core:modules/night_eyes/night_light.rs + draw:props/night_eyes/night_light.rs (logic/art split) |
| Modules/Petting/PettingConditions.swift | 7 | CORE | core:modules/petting/petting_conditions.rs |
| Modules/Petting/PettingMode.swift | 45 | CORE | core:modules/petting/petting_mode.rs |
| Modules/Petting/PettingModule.swift | 29 | CORE | core:modules/petting/petting_module.rs |
| Modules/Petting/PettingPreviews.swift | 9 | CORE | core:modules/petting/petting_previews.rs |
| Modules/Popcorn/PopcornActivities.swift | 44 | CORE | core:modules/popcorn/popcorn_activities.rs |
| Modules/Popcorn/PopcornBucket.swift | 220 | CORE+DRAW | core:modules/popcorn/popcorn_bucket.rs + draw:props/popcorn/popcorn_bucket.rs (logic/art split) |
| Modules/Popcorn/PopcornFact.swift | 112 | CORE | core:modules/popcorn/popcorn_fact.rs |
| Modules/Popcorn/PopcornModule.swift | 38 | CORE | core:modules/popcorn/popcorn_module.rs |
| Modules/Popcorn/PopcornPreviews.swift | 16 | CORE | core:modules/popcorn/popcorn_previews.rs |
| Modules/Popcorn/PopcornSnacking.swift | 23 | CORE | core:modules/popcorn/popcorn_snacking.rs |
| Modules/Popcorn/SnackMotionLayer.swift | 81 | CORE | core:modules/popcorn/snack_motion_layer.rs |
| Modules/Popcorn/TeaActivities.swift | 32 | CORE | core:modules/popcorn/tea_activities.rs |
| Modules/Popcorn/TeaMug.swift | 208 | CORE+DRAW | core:modules/popcorn/tea_mug.rs + draw:props/popcorn/tea_mug.rs (logic/art split) |
| Modules/Popcorn/VideoPlayingChanged.swift | 15 | CORE | core:modules/popcorn/video_playing_changed.rs |
| Modules/Popcorn/WatchingVideo.swift | 8 | CORE | core:modules/popcorn/watching_video.rs |
| Modules/Popcorn/WatchingVideoMode.swift | 33 | CORE | core:modules/popcorn/watching_video_mode.rs |
| Modules/Reactions/CopyChip.swift | 81 | CORE+DRAW | core:modules/reactions/copy_chip.rs + draw:props/reactions/copy_chip.rs (logic/art split) |
| Modules/Reactions/DeleteSpreeRule.swift | 11 | CORE | core:modules/reactions/delete_spree_rule.rs |
| Modules/Reactions/EarsFlatGesture.swift | 15 | CORE | core:modules/reactions/ears_flat_gesture.rs |
| Modules/Reactions/EnterTapGesture.swift | 14 | CORE | core:modules/reactions/enter_tap_gesture.rs |
| Modules/Reactions/EnterTapRule.swift | 13 | CORE | core:modules/reactions/enter_tap_rule.rs |
| Modules/Reactions/ReactionsModule.swift | 38 | CORE | core:modules/reactions/reactions_module.rs |
| Modules/Reactions/ReactionsPreviews.swift | 71 | CORE | core:modules/reactions/reactions_previews.rs |
| Modules/Reactions/ShortcutGestures.swift | 69 | CORE | core:modules/reactions/shortcut_gestures.rs |
| Modules/Reactions/ShortcutRules.swift | 48 | CORE | core:modules/reactions/shortcut_rules.rs |
| Modules/Reactions/Shortcuts.swift | 125 | CORE | core:modules/reactions/shortcuts.rs |
| Modules/Routines/RoutineActivities.swift | 140 | CORE | core:modules/routines/routine_activities.rs |
| Modules/Routines/RoutineMode.swift | 54 | CORE | core:modules/routines/routine_mode.rs |
| Modules/Routines/RoutineProps.swift | 298 | CORE+DRAW | core:modules/routines/routine_props.rs + draw:props/routines/routine_props.rs (logic/art split) |
| Modules/Routines/RoutinesFact.swift | 180 | CORE | core:modules/routines/routines_fact.rs |
| Modules/Routines/RoutinesModule.swift | 46 | CORE | core:modules/routines/routines_module.rs |
| Modules/Routines/RoutinesPreviews.swift | 18 | CORE | core:modules/routines/routines_previews.rs |
| Modules/Sleep/AsleepMode.swift | 88 | CORE | core:modules/sleep/asleep_mode.rs |
| Modules/Sleep/DrowsyMode.swift | 24 | CORE | core:modules/sleep/drowsy_mode.rs |
| Modules/Sleep/GentleWakeGesture.swift | 15 | CORE | core:modules/sleep/gentle_wake_gesture.rs |
| Modules/Sleep/SleepConditions.swift | 33 | CORE | core:modules/sleep/sleep_conditions.rs |
| Modules/Sleep/SleepModule.swift | 49 | CORE | core:modules/sleep/sleep_module.rs |
| Modules/Sleep/SleepPreviews.swift | 17 | CORE | core:modules/sleep/sleep_previews.rs |
| Modules/Sleep/StartleGesture.swift | 15 | CORE | core:modules/sleep/startle_gesture.rs |
| Modules/WelcomeBack/WelcomeBackFact.swift | 77 | CORE | core:modules/welcome_back/welcome_back_fact.rs |
| Modules/WelcomeBack/WelcomeBackGesture.swift | 18 | CORE | core:modules/welcome_back/welcome_back_gesture.rs |
| Modules/WelcomeBack/WelcomeBackModule.swift | 28 | CORE | core:modules/welcome_back/welcome_back_module.rs |
| Modules/WelcomeBack/WelcomeBackPreviews.swift | 11 | CORE | core:modules/welcome_back/welcome_back_previews.rs |
| Permission/PermissionTracker.swift | 29 | SHELL | pure grant/revoke/needsRelaunch state machine behind PermissionManager. -> none |
| Placement/FullScreen.swift | 12 | CORE | full-screen window test (pure rects). -> core:placement.rs (FullScreen) |
| Placement/Placement.swift | 75 | CORE | core:placement.rs |
| Render/AccessoryLayers.swift | 107 | DRAW | draw:render/accessory_layers.rs |
| Render/CatLayout.swift | 83 | CORE | canvas geometry shared by animator/renderer (200x172). -> core:layout.rs |
| Render/CatRenderer.swift | 1076 | DRAW | draw:render/cat_renderer.rs |
| Render/CatTheme.swift | 213 | DRAW | FurColor/EyeColor/Accessory/KeyboardFinish, palettes, Codable (UserDefaults JSON). -> draw:theme.rs (no serde: see sec 4) |
| Render/HeadphonesArt.swift | 33 | DRAW | draw:render/headphones_art.rs |
| Render/KeyboardLayers.swift | 294 | DRAW | draw:render/keyboard_layers.rs |
| Render/LayerKit.swift | 250 | DRAW | draw:render/layer_kit.rs |
| Render/PropLayers.swift | 34 | DRAW | draw:render/prop_layers.rs |
| Rig/ForelegSolver.swift | 51 | CORE | core:rig/foreleg_solver.rs |
| Rig/Geometry.swift | 40 | CORE | Point/Rect helpers. -> core:geom.rs |
| Rig/Spring.swift | 91 | CORE | core:rig/spring.rs |
| Rig/TwoBoneIK.swift | 48 | CORE | core:rig/two_bone_ik.rs |
| Stats/StatsStore.swift | 173 | CORE+SHELL | CORE: DayStats, streak, recap, WPM/key counters. SHELL: file in Application Support, NSLock, Calendar/Date -> day, save/load. -> core:stats.rs (StatsBook, LocalDay, to_json/from_json); file IO + calendar stay Swift |
| View/CatView.swift | 346 | GLUE+SHELL | GLUE: brain->animator->renderer wiring, clock, popups, skip, hooks (-> core:session.rs + draw:renderer.rs). SHELL parts: CADisplayLink, pointer polling (NSEvent.mouseLocation), demoText typing (Double.random), snapshot/portrait (CGContext), window/backing-scale hooks. -> core:session.rs (clock, popups, hooks); demo typing, pointer, link, portrait MISSING |

### 1b. Catav/ (class APP; "feeds" = what it gives the engine today)

| path | ln | role, and what it feeds / Rust counterpart |
|---|--:|---|
| App/AppDelegate.swift | 45 | launch; debug probes `CatavSnapshotUI`, `CatavAudioProbe`, `CatavBacklightProbe`, `CatavEnergyProbe` (reads `BatterySensor`, `AudioActivitySensor`, `KeyboardBacklightReader`) |
| App/AppModel.swift | 332 | root state; the only user of `SenseLoop`, `TypingMetrics`, `StatsStore`, `LocalTime.make`; sends ActivityReport, LocalTime, SecureInputChanged, ModifiersReported, HeadphonesChanged, MacSlept, NapRequested, BedtimeChanged (via `cat.bedtime`), `KeyInput` via `catView.handle` |
| App/AppSettings.swift | 78 | UserDefaults `catav.*`; theme/anchor as JSON (Codable); modules via `ModuleSettingsStore`; `brainConfig`; `isBedtime` |
| App/CatavApp.swift | 19 | SwiftUI `MenuBarExtra` + `Settings` scene |
| App/LocationRequester.swift | 52 | CoreLocation one fix, rounded 0.1 deg -> Night eyes latitude/longitude options |
| Audio/PurrSynth.swift | 42 | wraps CatKit `PurrGenerator` (SHELL, 1a) |
| Debug/EnergyProbe.swift | 75 | `-CatavEnergyProbe` (see 5); builds `CatView`, `BrainConfig`, `ChristmasModule.when`, `NewYearModule.*`, `KeyboardBacklightModule.*`, `LocalTime` |
| Debug/UISnapshot.swift | 60 | `-CatavSnapshotUI` renders SwiftUI screens to PNG |
| Input/ActivityMonitor.swift | 28 | `CGEventSource.secondsSince...`, `IsSecureEventInputEnabled` -> ActivityReport, SecureInputChanged |
| Input/AudioActivitySensor.swift | 45 | CoreAudio process objects -> `AudioActivity::classify` (core:modules/music/music_fact.rs:55) -> AudioActivityChanged |
| Input/BatterySensor.swift | 34 | IOKit `IOPS*`; `BatteryReading` (Swift-only, with `changed`) -> BatteryChanged |
| Input/HeadphonesSensor.swift | 91 | CoreAudio listeners -> `HeadphonesDetection` (SHELL, 1a) -> HeadphonesChanged |
| Input/KeyboardBacklightReader.swift | 74 | private CoreBrightness via ObjC runtime -> KeyboardBacklightChanged |
| Input/KeyboardLayoutProvider.swift | 34 | `LayoutLabels` + TIS notification -> `cat.geometry`, `cat.labels` |
| Input/KeyboardMonitor.swift | 62 | listen-only `CGEvent.tapCreate` on the main run loop -> `EventTapLogic` -> `AppModel.handle` |
| Input/PermissionManager.swift | 67 | `CGPreflightListenEventAccess` poll + `PermissionTracker` (SHELL, 1a) |
| Input/VideoSensor.swift | 29 | `IOPMCopyAssertionsByProcess` + `VideoDetection` (SHELL, 1a) -> VideoPlayingChanged |
| UI/CatPreview.swift | 52 | `CatView` in SwiftUI (Settings, onboarding) + `PreviewStage` backdrop |
| UI/DesignSystem.swift | 67 | `Format` (todayKey, count, wpm, weekday), `Mode.statusText` via `BehaviorCatalog.standard`, `SMAppService` login item, `KeyboardShortcuts.Name.toggleCat` |
| UI/MenuBarIcon.swift | 46 | menu bar glyph (no CatKit) |
| UI/MenuBarView.swift | 263 | popover: status, stat tiles, `WeekChart`, `RecapCard` (DayStats, WeeklyRecap) |
| UI/Onboarding/OnboardingView.swift | 245 | 4 steps; `CatPreview` with `Activity.wave` / `.slowBlink`, `CatSize` |
| UI/Onboarding/OnboardingWindowController.swift | 33 | NSWindow |
| UI/Settings/BehaviorPreviewStage.swift | 137 | `PreviewPlayer` + `CatView` per module preview; `PurrSynth` for petting |
| UI/Settings/LocationRow.swift | 54 | `SettingKind.location` row |
| UI/Settings/SettingsView.swift | 466 | General/Cat/Behavior/Privacy/About; Behavior is generated from `BehaviorCatalog.standard.settingsOrder` (:248) and `module.settings` / `module.previews`; `PortraitCache` (:192) uses `CatView.portrait` |
| Window/CatPanel.swift | 23 | borderless non-activating `NSPanel`, `.statusBar` level, all Spaces |
| Window/CatWindowController.swift | 285 | owns `CatView`; placement, hover/Option-drag, full-screen hide, pause triggers (see 3) |

### 1c. catsnap/

| path | ln | class | note |
|---|--:|---|---|
| main.swift | 244 | GLUE | CLI; twin `rust/catav-snap/src/{main,snap}.rs` (no gallery/contact sheet/--video: `snap.rs:17`) |
| Scenarios.swift | 195 | GLUE | twin `rust/catav-snap/src/scenarios.rs`; also read by a Rust test (sec 7) |
| Icon.swift | 166 | GLUE, no twin | `IconMaker.writeIconSet` (`make snap SCENARIO=icon`) draws the app icon with `CatView`; not ported (`snap.rs:446`) |

## 2. The Catav -> CatKit API surface

19 of 28 Catav files `import CatKit` (see 1b). Rust signatures are verbatim `pub fn`s (unless marked). The FFI must also validate and translate: ids cross the C ABI as strings (`ModuleID`, `Mode`, `SettingKey` names are `&'static str`).

| role | used from Catav | Rust equivalent |
|---|---|---|
| **Hosting the cat view** | `CatView(geometry:theme:config:clock:.live)` CatWindowController:20, CatPreview:11, EnergyProbe:34; `frame`, `autoresizingMask`, `isPaused`; `layer` tree | `CatSession::new(geometry: KeyboardGeometry, config: BrainConfig, seed: Option<u64>, catalog: Arc<BehaviorCatalog>) -> CatSession` (core:session.rs:95) + `Renderer::new(theme: CatTheme, geometry: KeyboardGeometry, catalog: &BehaviorCatalog) -> Renderer` (draw:renderer.rs:51), `Renderer::layout(&mut self, bounds: Rect, scale: f64)`. Live clock/start time/random seed: MISSING (None seed = 42, clock starts 0). Layer/CGImage attach, pixel buffer, display link: shell |
| view properties | `catView.theme` | `Renderer::set_theme(&mut self, theme: CatTheme)` |
|  | `catView.labels` (AppModel:63, CatWindowController:21) | `CatRenderer::set_labels(&mut self, labels: BTreeMap<KeyCode, String>)` (draw:render/cat_renderer.rs:336) is not on `Renderer`; `Renderer::cat()` returns `&CatRenderer`: MISSING for the shell |
|  | `catView.geometry` | two owners: `Renderer::set_geometry(&mut self, geometry)` and `session.cat_mut().set_geometry(geometry)` (core:cat.rs:47); no sync |
|  | `catView.config` get/set (AppModel:298, CatWindowController:104) | `session.cat_mut().brain.set_config(config: BrainConfig)` (core:behavior/cat_brain.rs:201), `config() -> &BrainConfig` |
|  | `showPopups`, `reduceMotion`, `bedtime` | `pub show_popups: bool`; `cat_mut().set_reduce_motion(on: bool)`; `set_bedtime(&mut self, on: bool)` (session.rs:217) |
|  | `isPaused` get/set (WindowController, AppModel:202) | `set_paused(&mut self, on: bool)` (session.rs:226); no `is_paused()` getter (SenseLoop's `catOnScreen` needs it); plus `Renderer::clear_popups(&mut self)` |
|  | `mode` | `session.cat().brain.mode() -> Mode` (`Mode::name() -> &'static str`) |
|  | `setGrabbable`, `onPurrChanged` | `cat_mut().set_anticipating_grab(on: bool)`; `pub on_purr_changed: Option<OnPurrChanged>` (`Arc<dyn Fn(bool) + Send + Sync>`) |
|  | `demoText` (CatPreview:7, 13, 23) | MISSING (session.rs header: demo typing is the shell's; CatView.swift:312-331 uses `Double.random`); `DemoKeys::code(ch: char) -> Option<KeyCode>` (core:keyboard/demo_keys.rs:11) |
|  | `CatView.portrait(theme:pixels:)` (SettingsView:197) | MISSING (advance 0.6 s @30 fps, 200x172 view, crop (56,12,88,88)); `snapshot` also MISSING (only catav-snap's private `Snapshot::base()` snap.rs:82 + `raster::render`) |
| **Stimuli / keyboard** | `KeyEvent`, `ModifierSet`, `KeyCode` (KeyboardMonitor, AppModel:93) | `KeyEvent { kind: KeyEventKind, code: KeyCode(u16), is_repeat, characters: String, modifiers: ModifierSet(u8), time }` (core:input/key_event.rs); `catView.handle(e)` -> `CatSession::handle(&mut self, e: KeyEvent)` (session.rs:171) |
|  | `catView.receive(_:)` | `CatSession::receive(&mut self, stimulus: &dyn Stimulus)` (session.rs:164); stimuli are Rust structs, so the FFI needs one tagged entry per type below |
|  | ActivityReport, LocalTime, SecureInputChanged, ModifiersReported, MacSlept, NapRequested, DragBegan/Ended, HeadphonesChanged, KeyboardBacklightChanged, VideoPlayingChanged, BatteryChanged, AudioActivityChanged, ActivityRequested | all exist: `ActivityReport { since_any_input, since_keyboard }`, `LocalTime { month, day, seconds_into_day, southern, utc_offset, zone_latitude, zone_longitude, daylight_saving }`, `SecureInputChanged { on }`, `ModifiersReported { modifiers }`, `MacSlept { duration }`, `NapRequested`, `DragBegan`, `DragEnded`, `HeadphonesChanged { on }`, `KeyboardBacklightChanged { level: Option<f64> }`, `VideoPlayingChanged { on }`, `BatteryChanged { level: Option<f64>, charging }`, `AudioActivityChanged { activity: AudioActivity { music_app, browser, microphone } }`, `ActivityRequested { activity: Activity }` (an `Activity` is catalog data: by name). `pointer(&mut self, canvas: Option<Point>)` |
|  | `KeyInput(e)` for TypingMetrics (AppModel:97) | `KeyInput::from_event(e: &KeyEvent) -> KeyInput`; `TypingMetrics::{new, record(&mut self, key: &KeyInput, t: f64), wpm(&self, t: f64) -> Option<f64>}` |
| **Sensors / SenseLoop** | `SenseLoop`, `PolledSense` (AppModel:179-197) | MISSING. Predicates exist: `KeyboardBacklightModule::wants_readings(settings: &ModuleSettings) -> bool`, `should_report(old: Option<Option<f64>>, new: Option<f64>) -> bool`, `VideoSense::wanted(settings: &ModuleSettings) -> bool` (core:modules/popcorn/video_playing_changed.rs:22); Battery/Music wanted = `settings.is_on(&BatteryModule)` / `MusicModule`; `BatteryReading.changed` is Swift-only (Catav/Input/BatterySensor.swift:12) |
|  | `AudioActivity.classify` | `AudioActivity::classify(processes: &[(&str, bool, bool)], own: &str) -> AudioActivity` (music_fact.rs:55) |
|  | `HeadphonesDetection`, `VideoDetection`, `PermissionTracker`, `EventTapLogic`, `LayoutLabels`, `PurrGenerator`, `ZoneCoordinates`, `LocalTime.make` | MISSING, by design (SHELL, 1a): keep as Swift in `Catav/` |
|  | `Sun`, `SunDay` (indirect, via LocalTime) | `Sun::day(month: i64, day: i64, utc_offset: f64, latitude: f64, longitude: f64) -> SunDay` |
| **Settings specs + storage** | `BehaviorCatalog.standard.settingsOrder` (SettingsView:248), `modules` (AppSettings:34,53) | `BehaviorCatalog::standard() -> Arc<BehaviorCatalog>`, `settings_order(&self) -> Vec<Arc<dyn BehaviorModule>>` (standard_catalog.rs:66), `modules(&self) -> &[Arc<dyn BehaviorModule>]` |
|  | `BehaviorModule.{id,title,summary,settings,previews}` | trait `BehaviorModule`: `id() -> ModuleID`, `title() -> &'static str`, `summary()`, `switchable()`, `enabled_by_default()`, `settings() -> Vec<SettingSpec>`, `previews() -> Vec<BehaviorPreview>` (module.rs:33) |
|  | `SettingSpec`, `SettingKind`, `SettingValue` | `SettingSpec { module, name, storage_key: String, title, footnote: Option<&str>, kind: SettingKind, default_value: SettingValue, shown_when: Option<&str>, shown_when_equals: Option<(&str, f64)> }`; `SettingKind::{Toggle, Choice(Vec<(&str, f64)>), Slider(RangeInclusive<f64>), TimeOfDay, Location { latitude, longitude: SettingKey<f64> }}`; `SettingValue::{Bool(bool), Number(f64)}` (module_settings.rs:9-104) |
|  | `ModuleSettings` ops: `isOn`, `set(id,on:)`, `[spec:]`, `[key]`, `shows`, `clearLocation`, `entries` | `is_on(&self, &dyn BehaviorModule) -> bool`, `set_on(&mut self, ModuleID, bool)`, `get_spec(&self, &SettingSpec) -> SettingValue`, `set_spec(&mut self, &SettingSpec, SettingValue)`, `get<V>(&self, SettingKey<V>) -> V`, `set<V>`, `shows(&self, &SettingSpec, &[SettingSpec]) -> bool`, `clear_location(&mut self, &SettingSpec)`, `entries() -> Vec<(String, SettingValue)>` |
|  | `ModuleSettingsStore.{load,save,migrateLegacyKeys}` on `UserDefaults` | `ModuleSettingsStore::load(storage: &dyn SettingsStorage, modules: &[Arc<dyn BehaviorModule>]) -> ModuleSettings`, `save(&ModuleSettings, &mut dyn SettingsStorage, modules)`, `migrate_legacy_keys(&mut dyn SettingsStorage)`; trait `SettingsStorage { contains, bool, number, set_bool, set_number, remove }` (settings_storage.rs:7): Rust side only, no C ABI |
|  | keys: `catav.<module>.on`, `catav.<module>.<name>` (module_settings_store.rs:33-39); 10 legacy keys (:16); defaults live in each `SettingSpec.default_value` / `enabled_by_default()`; non-module keys in `AppSettings` (`catav.size` default medium, `displayID`, `anchor` JSON, `hideInFullScreen` false, `hideFromCapture` false, `showKeyPopups` true, `theme` JSON default ink, `mirroringPaused` false, `catVisible` true, `onboardingDone` false: AppSettings:25-56) | stay Swift (no CatKit type except `CornerAnchor`, `CatTheme`) |
|  | `BrainConfig` (`modules`, `mirroringPaused`, `sleepDelay`) | `BrainConfig { modules: ModuleSettings, mirroring_paused: bool }` + `sleep_delay()/set_sleep_delay(f64)` (cat_brain.rs:42-59) |
|  | typed keys used by app code: `PettingModule.purr/.purrVolume`, `SleepModule.isBedtime`, `ChristmasModule.when`, `NewYearModule.when/.lightMode`, `KeyboardBacklightModule.mode/.brightness` | `PettingModule::{PURR, PURR_VOLUME}`, `SleepModule::is_bedtime(settings: &ModuleSettings, minute_of_day: i64) -> bool` (sleep_module.rs:33), `ChristmasModule::WHEN`, `NewYearModule::{WHEN, LIGHT_MODE}`, `KeyboardBacklightModule::{MODE, BRIGHTNESS}`; through FFI these become string keys (`storage_key`) |
| **Previews in Settings** | `module.previews`, `BehaviorPreview.{id,title,when}`, `PreviewPlayer(preview, of:, options:, theme:, geometry:, clock:.live, reduceMotion:)`, `.view`, `.start()`, `.setOptions` (BehaviorPreviewStage:96-120) | `BehaviorPreview { id, title, when, setup, skip, steps, length, shows }` (closures inside: only id/title/when can cross the ABI); `PreviewPlayer::new(preview, module: ModuleID, options: ModuleSettings, geometry: KeyboardGeometry, catalog: Arc<BehaviorCatalog>)`, `skip(&mut self) -> Option<CatFrame>`, `step(&mut self, dt: f64) -> CatFrame`, `set_options(&mut self, ModuleSettings)`, `set_reduce_motion`, `session()`, `reached()`, `is_done()`, `scene_time()` (preview_player.rs:38-147). Theme/labels are the shell's `Renderer` |
| **Stats + weekly chart** | `StatsStore(fileURL:)`, `.defaultURL`, `load/save/reset`, `recordKey(at:producesCharacter:)`, `recordWPM`, `today/week(endingOn:)/streak(asOf:)/recap(for:)`, `DayStats`, `WeeklyRecap` | `StatsBook::{new, record_key(&mut self, day: LocalDay, at: f64, _produces_character: bool), record_wpm(&mut self, wpm: f64, day: LocalDay), today(&self, LocalDay) -> DayStats, week(&self, ending_on: LocalDay) -> Vec<DayStats>, streak(&self, as_of: LocalDay) -> i64, recap(&self, LocalDay) -> Option<WeeklyRecap>, reset, to_json(&self) -> String, from_json(&str) -> Result<StatsBook, StatsError>}` (core:stats.rs); `LocalDay { year, month, day }`. File location, locking, `Calendar` -> `LocalDay`: shell. `Format.*` is already in Catav (DesignSystem:40) |
| **Themes** | `CatTheme(fur:eyes:accessory:keyboard:)`, `.ink`, `.increaseContrast`, `.palette.iris/.kbBody/.fur…` (SettingsView:87-123, 175), `FurColor/EyeColor/KeyboardFinish/Accessory.allCases` + `displayName`, Codable JSON in `catav.theme` | `CatTheme { fur, eyes, accessory, keyboard, increase_contrast }` (Copy, Eq, Hash; no serde), `CatTheme::INK`, `palette(&self) -> CatPalette` (RGBA fields), enums with `ALL`, `raw_value()`, `from_raw_value(&str)`, `display_name()` (draw:theme.rs). Codable form: MISSING |
| **Placement / corner / size** | `Placement.{anchor,frame,clamp,targetFrame,margin}`, `CornerAnchor` (Codable), `FullScreen.isFullScreen` (CatWindowController:117-244) | `Placement::{anchor(frame: &Rect, visible: &Rect, display_id: u32) -> CornerAnchor, frame(anchor: &CornerAnchor, size: Size, visible_frames: &BTreeMap<u32, Rect>, main_id: u32) -> Rect, clamp(rect: &Rect, bounds: &Rect) -> Rect, target_frame(anchor: Option<&CornerAnchor>, size, visible_frames, main_id: Option<u32>, preferred_id: Option<u32>) -> Option<Rect>, default_frame, MARGIN}`; `FullScreen::is_full_screen(app_window_bounds: &[Rect], screen_frame: &Rect) -> bool` (core:placement.rs); serde JSON equals Swift's Codable (test `json_matches_swifts_codable`). `CatSize` is Catav's (140/180/240 pt, height `(w*172/200).rounded()`, AppSettings:5-17) |
| **Permission** | `PermissionTracker` (PermissionManager:13) | MISSING (SHELL) |
| **Onboarding** | `CatPreview(theme:demoText:activity:)`, `Activity.wave`, `.slowBlink`, `ActivityRequested` | `ActivityRequested { activity }`; activities by name from the catalog (`Activity { name, duration, weight, ... }`); demo text MISSING |
| **Purr audio** | `PurrGenerator` (PurrSynth:8, 23); `onPurrChanged`; `PettingModule.purr/.purrVolume` | none (SHELL); hook `on_purr_changed` |
| **Status text** | `Mode.statusText` = `BehaviorCatalog.standard.modes.resolved(self)[StatusText.self].text` (DesignSystem:66) | `CatSession::status_text(&self) -> &'static str` (session.rs:150), current mode only; per-mode lookup (MenuBarView:50 uses `model.catMode`, last polled) = `catalog().modes().resolved(mode).get::<StatusText>().text` |
| **Hide shortcut** | `KeyboardShortcuts` package only | not CatKit (SPM dependency 2.4.0 stays in the Catav target) |
| **Pause / hide** | `catView.isPaused`, `receive(TransientInputReset)` inside it | `set_paused` (+ `Renderer::clear_popups`) |
| **Menus** | `catMode`, `StatusText`, stats, `settings.modules.isOn(SleepModule())` (MenuBarView:26) | `catMode` via `brain().mode()`; `ModuleSettings::is_on(&dyn BehaviorModule)` or `is_on_id(ModuleID, default: bool)` |

## 3. CatView's runtime pipeline

All of it runs on the main thread (`@MainActor`); no background threads touch the cat.

| topic | what happens | cite |
|---|---|---|
| Frame driver | `NSView.displayLink(target:selector:)` created when the view gets a window, added to `.main` in `.common` modes, invalidated when the window goes (`window == nil` also ends a purr). Tick = `step(to: now)`, `now = CACurrentMediaTime() + timeOffset` | CatView.swift:126-147, :111 |
| Step | `dt = clamp(t - last, 0, 0.1)` (first 1/60); then poll pointer (live + `tracksPointer`, rendered steps only), `beforeStep`, `runDemo`, `cat.step(dt:now:)`, decision/frame hooks, purr change hook, then if rendered: `renderer.apply(pose)`, key down/up diff, pop-ups for `landedKeys` (text kept <= 0.3 s), `adjustFrameRate` | :242-269, :243 |
| Frame-rate policy | on attach `CAFrameRateRange(15, 60, preferred 60)`; each mode change looks up `FrameRatePreference` from the catalog (sleeping 8/12/10, calm 20/60/30, active 30/60/60: core:behavior/modes/strategies.rs:185-187) and sets it on the link; a key press while the link's max < 60 sets (30, 60, 60) at once so the first key after a nap isn't late | :138, :271-279, :167-170 |
| Skip | `skip(s)` steps at 10 fps from the brain's own last time, renders only the last; on a live clock `timeOffset += from + seconds - now` so the cat runs ahead of the display | :201-214 |
| Seed and clock | live without a seed: random `UInt64`, clock starts at `CACurrentMediaTime()`; with a seed (previews): starts at 0 (`timeOffset = -CACurrentMediaTime()`) | :93-97 |
| Pause | `isPaused` didSet pauses the link; on false->true clears pop-up text and sends `TransientInputReset`. While paused `handle` only sends `ActivityReport(0,0)` (nothing queued) | :54-62, :158-162 |
| Pause triggers | `show()` unpauses (:47); `hide()` pauses after the 0.22 s animation (:82) or at once (:87); screens sleep (:186-188) / wake -> `resumeIfVisible` (:189-191, :209-211); session resign (:192-194) / become active; occlusion change -> `!panel.occlusionState.contains(.visible)` (:198-203). `SenseLoop` reads `!catView.isPaused` as "on screen" (AppModel:202) | CatWindowController |
| Mac sleep | `willSleep` stores wall time; `didWake` sends `MacSlept(duration)` (the cat's clock stops while the Mac sleeps) | AppModel:272-284 |
| Sizes | panel/host = `CatSize.canvasSize` 140x120, 180x155, 240x206 (height `(w*172/200).rounded()`, AppSettings:16); `catView.frame = host.bounds`, autoresizing; `layout()` and `viewDidChangeBackingProperties` call `renderer.layout(bounds:, scale: window?.backingScaleFactor ?? 2)`; `applySize` keeps the corner anchored; previews 320 wide x `w*172/200` (BehaviorPreviewStage:35-37, CatPreview:28-31), unrounded | CatView.swift:116-124; CatWindowController:26-29, 110-120 |
| Keyboard path | listen-only `CGEvent.tapCreate(.cgSessionEventTap, .headInsertEventTap, .listenOnly)` for keyDown/keyUp/flagsChanged; its run-loop source is on the **main** run loop, `.commonModes`; callback `MainActor.assumeIsolated` -> `EventTapLogic.decide` -> `onEvent` -> `AppModel.handle` -> `catView.handle(e)` (pop-up text kept there; brain gets `KeyInput` without characters), then `stats.recordKey` and `metrics.record` for non-repeat downs. Tap re-enabled on timeout | KeyboardMonitor.swift:20-62; EventTapLogic.swift:12-17; AppModel:93-98 |
| Activity and senses | 0.5 s `Timer`: `ActivityReport`, `LocalTime`, `SecureInputChanged` (on change), `ModifiersReported` from `CGEventSource.flagsState`, then `senses.tick(settings:, catOnScreen:)`. SenseLoop periods in ticks: backlight 2 (1 s), video 4 (2 s, only while Popcorn/Music on and on screen), battery 60 (30 s), audio 4 (2 s, Music on and on screen). Also on every settings change (AppModel:259-265). 2 s timer: WPM sample + stats refresh; 30 s: stats save + `applyEnvironment` (bedtime, Reduce Motion, Increase Contrast). Headphones: CoreAudio listeners on main, no polling | AppModel:139-170, 178-216, 243-251 |
| Pointer | each rendered live step: `NSEvent.mouseLocation` -> window -> view -> canvas units (k = bounds.width / 200) -> `PointerMoved(point:, overCat:)` stamped with the step time `t`; a 10 Hz timer toggles `ignoresMouseEvents` / `setGrabbable` for the Option-drag | CatView.swift:245, 281-290; CatWindowController:36-38, 160-170 |
| Window / screen changes | `didChangeScreenParametersNotification` -> `restorePosition`; input source change -> `layout.onChange` -> geometry (only if the physical layout changed) + labels; 1 s timer for full-screen hide (`CGWindowListCopyWindowInfo`) | CatWindowController:183-185, 204-206; AppModel:60-65 |
| Layer tree | `wantsLayer = true; layer = CALayer(); layer.addSublayer(renderer.rootLayer); layer.actions = LayerKit.noActions`. Core Animation renders and animates it in the window server (pop-ups, Zzz, key fades are CA animations) | CatView.swift:100-103 |
| Purr | `onPurrChanged` -> `PurrSynth.start/stop` (AVAudioEngine only while purring), volume from `PettingModule.purrVolume` | AppModel:66-70 |

## 4. The Rust side's public API for the shell

**`catav_core::session::CatSession`** (core:session.rs): `new(geometry: KeyboardGeometry, config: BrainConfig, seed: Option<u64>, catalog: Arc<BehaviorCatalog>) -> CatSession` (:95); `cat(&self) -> &Cat`, `cat_mut(&mut self) -> &mut Cat` (:120-125); `now(&self) -> f64` (:130); `popups(&self) -> &[Popup]` (:135); `frame_rate(&self) -> FrameRatePreference { minimum, maximum, preferred: f32 }` (:140); `status_text(&self) -> &'static str` (:150); `receive(&mut self, &dyn Stimulus)` (:164); `handle(&mut self, KeyEvent)` (:171); `pointer(&mut self, Option<Point>)` (:208); `set_bedtime(&mut self, bool)` (:217); `set_paused(&mut self, bool)` (:226); `advance(&mut self, by: f64, fps: f64) -> Vec<CatFrame>` (:245); `skip(&mut self, seconds: f64) -> Option<CatFrame>` (:261); `step_to(&mut self, t: f64) -> CatFrame` (:287). Public fields: `show_popups`, `before_step`, `on_frame`, `on_decision`, `on_purr_changed` (`Arc<dyn Fn.. + Send + Sync>`). Consts `POPUP_LIFETIME = 0.77`. `CatFrame { output: BrainOutput, pose: Pose, pressed_keys: Vec<KeyCode>, landed_keys: Vec<KeyCode> }` (core:cat.rs:15). `Cat`: `geometry()`, `set_geometry`, `reduce_motion()/set_reduce_motion`, `anticipating_grab()/set_anticipating_grab`, `tracing()/set_tracing`, `receive(&dyn Stimulus, t)`, `step(dt, now)`, `pub brain: CatBrain` (`mode()`, `config()`, `set_config(BrainConfig)`, `catalog()`).

**Settings specs / previews / catalog** (core:behavior/): `BehaviorCatalog::standard() -> Arc<BehaviorCatalog>`, `settings_order()`, `modules()`, `modes()`; `BehaviorModule`, `SettingSpec`, `SettingKind`, `SettingValue`, `SettingKey<V>::new(ModuleID, &'static str, V)`, `ModuleSettings`, `ModuleSettingsStore`, `SettingsStorage`, `MemoryStorage` (see sec 2 for signatures). `PreviewPlayer` (sec 2). `BehaviorPreview { id, title, when, setup: Arc<dyn Fn(&mut BrainConfig)>, skip, steps, length, shows }`.

**Stats** (core:stats.rs): `StatsBook` + `LocalDay` (sec 2). **Placement** (core:placement.rs): `Placement`, `CornerAnchor` (serde), `FullScreen`. **Typing**: `TypingMetrics`. **Keyboard**: `KeyboardGeometry::make(PhysicalLayout::{Ansi, Iso, Jis})`, `KeyboardGeometry::cap(KeyCode) -> Option<KeyCap>`, `USKeyLabels::labels() -> &'static BTreeMap<KeyCode, &'static str>`, `DemoKeys::code`.

**Theme catalog** (draw:theme.rs): `CatTheme`, `CatTheme::INK`, `palette()`, `FurColor/EyeColor/Accessory/KeyboardFinish::{ALL, raw_value, from_raw_value, display_name}`.

**`catav_draw::renderer`** (draw:renderer.rs): `RenderOptions { on_screen: bool, text: bool }` (default off-screen + text); `Renderer::{new(theme, geometry, &BehaviorCatalog), with_art(.., PropArtRegistry), layout(&mut self, bounds: Rect, scale: f64), set_theme, set_geometry, apply(&mut self, frame: &CatFrame, session: &CatSession, opts: RenderOptions), clear_popups(&mut self), set_fonts(&mut self, Arc<dyn Fonts + Send + Sync>), display_list(&self) -> &DisplayList, cat(&self) -> &CatRenderer}`. Rasterizing: `raster::render(list: &DisplayList, target: &mut Pixmap, base: Transform, fonts: &dyn Fonts, cache: &mut Cache)` (draw:raster/mod.rs:73), `Cache::new()` (one per view), `MacFonts::load() -> Option<MacFonts>` (fonts.rs:114; reads `/System/Library/Fonts/{SFNS,SFNSRounded}.ttf`, `LucidaGrande.ttc`, :24-26), `NoText`. `Pixmap`/`Transform` are tiny-skia types. The canvas-to-pixel `base` transform exists only in catav-snap (`Snapshot::base`, rust/catav-snap/src/snap.rs:82).

### Gaps named by the phase 2 handoff, re-verified in code

| carry | state | evidence |
|---|---|---|
| Clock hook (`now()` stale between ticks and while paused) | OPEN | `now()` returns `manual_time`, set only by `advance/skip/step_to` (session.rs:130-132, 245-290); `receive`, `pointer` and the pop-up stamp use it (:164-167, :189). Swift stamps with live time, pointer with the step's `t` (CatView.swift:111, 154, 289) |
| `CatTheme` Codable / settings | OPEN | theme.rs derives only `Clone, Copy, PartialEq, Eq, Hash, Debug` (:275); no serde in catav-draw. Swift stores `catav.theme` as JSON `{fur, eyes, accessory, keyboard, increaseContrast}` of string raw values (CatTheme.swift:115-128) |
| `FrameRatePreference` / `StatusText` on the frame | PARTLY | session methods `frame_rate()` / `status_text()` exist (session.rs:140-158); `CatFrame` still has neither (cat.rs:15-20) |
| `SettingsStorage` snapshot-in, writes-out | OPEN for the ABI | trait + `MemoryStorage` exist (settings_storage.rs:7, 26); nothing C-callable; save() writes every module key (module_settings_store.rs:85) |
| FFI validates ids through the catalog | OPEN | no FFI crate; `ModuleID`/`Mode`/`SettingKey` are `&'static str` newtypes (module.rs:10, mode.rs:9) |
| Labels / `set_labels` | OPEN on `Renderer` | `CatRenderer::set_labels` exists (cat_renderer.rs:336) but `Renderer` has no wrapper and `cat()` is `&` only. Carbon letter/digit test mismatch (`keyboard_layers.rs` vs `CharacterSet.letters`): not re-checked |
| Fonts | PARTLY | `Renderer::set_fonts` exists (renderer.rs:121) but defaults to `NoText` (cat_renderer.rs:215), so bubbles are square unless the shell calls it; raster takes `&dyn Fonts` separately; `MacFonts` is `Fonts` (fonts.rs:224) |
| Geometry two owners | OPEN | `Renderer::set_geometry` (renderer.rs:79) and `Cat::set_geometry` (cat.rs:47); `apply` neither syncs nor asserts (renderer.rs:98-111) |
| Pause: `clear_popups` with `set_paused(true)` | OPEN (doc only) | two calls, documented (renderer.rs:113-118) |
| `skip` rejects non-finite | PARTLY | NaN and <= 0 return None (session.rs:263), `+inf` does not: `ceil(inf) as i64` loops ~forever |
| `Paint::linear` indexes `locations[i]` | OPEN | display_list.rs:107 |
| `POPUP_LIFETIME` / `POPUP_DURATION` twice | OPEN | session.rs:89 and draw:animations.rs:81 (both 0.77) |
| Pop-up text 2 chars, not 2 graphemes | OPEN | `s.chars().take(2)` (session.rs:349) vs Swift `String.prefix(2)` (CatView.swift:299) |
| Energy gate vs render cost | OPEN, decision due | render-cost.md: idle 1.45 ms (4.3 % of a core at 30 fps), asleep 1.5 %, Christmas 7.6 %, typing 11.2 %, against the gate's whole-app 2.5 / 1.3 / 2.7 %; fallback = Core Animation backend fed by `display_list()` |
| `catav-ffi` opt-level | OPEN | workspace release = `opt-level "s"`, lto, `panic = "abort"`, with `catav-draw`, `tiny-skia`, `tiny-skia-path` at 3 (Cargo.toml:9-24); the new crate adds its own profile entry |
| Demo typing, pointer polling | shell | session.rs header says so; not implemented in Rust |
| Portrait / snapshot at arbitrary scale | MISSING | see sec 2 |

## 5. Build, CI, energy

**project.yml** (generated into the gitignored `Catav.xcodeproj` by XcodeGen; `make gen`): deployment target macOS 26.0 (:4-5, :11); Swift 6.0, strict concurrency complete; manual ad-hoc signing (`CODE_SIGN_IDENTITY "-"`); `DEAD_CODE_STRIPPING YES`; **`ENABLE_USER_SCRIPT_SANDBOXING: YES`** (:13). Package: KeyboardShortcuts 2.4.0 exact. Targets: `CatKit` (framework.static, `sources: [CatKit]`), `CatKitTests` (unit-test bundle, depends on CatKit, excludes `BehaviorGolden/Fixtures/**`), `Catav` (application, depends on CatKit + KeyboardShortcuts; LSUIElement; location entitlement; hardened runtime; `ENABLE_DEBUG_DYLIB NO`; Info.plist version 1.0.0 build 1), `catsnap` (tool, depends on CatKit). Schemes: `Catav` (builds Catav and, for test, CatKitTests) and `catsnap`. **There is no Catav app test target.** No `ARCHS` anywhere (grep of project.yml, Makefile, scripts, workflow); Debug has `ONLY_ACTIVE_ARCH = YES` in the generated project.

**Architectures.** The local Release build `build/DerivedData/Build/Products/Release/Catav.app/Contents/MacOS/Catav` is `arm64` only (`lipo -info`: "Non-fat file"), README says "on Apple silicon" (README:11). The CI uses the same `xcodebuild` line with no ARCHS (Makefile `dmg`), so the DMG is expected to be arm64 only, **not universal**; not verified from a CI artifact. Universal would need `ARCHS="arm64 x86_64"`, the `x86_64-apple-darwin` Rust target and a `lipo` of two static libraries. Locally only `aarch64-apple-darwin` is installed (`rustup target list --installed`).

**Makefile targets**

| target | does |
|---|---|
| `gen` | `xcodegen generate` |
| `build` | gen, then `xcodebuild -scheme Catav -configuration $(CONFIG)` into `build/DerivedData`, log `build/build.log`; signs with `.catav-signing` identity else ad hoc |
| `test` | gen, `build-for-testing` (scheme Catav), then `xcrun xctest build/DerivedData/Build/Products/Debug/CatKitTests.xctest` (no Developer Mode needed); `FILTER=` narrows. **Hard-wired to CatKitTests** |
| `bench` | Release `build-for-testing` with testability, `CATAV_BENCH=1` xctest; checks 3 named tests passed (frame budget with 500 extra modes, Christmas and New Year prop budgets). Swift-only; Rust twins: `scale_benchmark` (`CATAV_BENCH=1 cargo test --release`) and `draw-bench` |
| `run` / `stop` / `install` | build + `open -n` the app; `pkill -x Catav`; Release build then `ditto` to `~/Applications/Catav.app` |
| `energy` | see below |
| `dmg` | gen, Release build signed with `RELEASE_ID` ("Catav Release", optional `RELEASE_KEYCHAIN`), then `scripts/make-dmg.sh` (verifies the signature and that the leaf certificate hash equals `scripts/release-certificate.txt`; `hdiutil` UDZO; writes `.sha256`; image itself unsigned, app not notarized) |
| `golden-record` | `CATAV_RECORD_GOLDEN=1 make test`: the only way fixtures are recorded (Swift `BehaviorGoldenTests.swift:15`); Rust only replays them |
| `snap`, `snap-parity`, `snap-review` | `snap`: builds Swift catsnap, writes frames to `build/snaps`. `snap-parity`: `scripts/snap-parity.sh` builds Swift catsnap (Debug) and Rust `catav-snap`, renders every scene at 140/240 (+ gallery themes), compares. `snap-review`: Rust only, reads the parity output. All three need the Swift catsnap, i.e. die with the deletion |
| `rust-test` | `cargo clippy --all-targets -- -D warnings && cargo test` in `rust/` (PATH gets Homebrew's keg-only rustup, `RUSTUP_BIN`); `draw-bench`: `CATAV_BENCH=1 cargo test --release -q -p catav-draw --test render` |
| `sign-setup`, `clean` | `scripts/setup-signing.sh`; remove `build` and the project |

**scripts/**: `check-version.sh` (tag vs Info.plist version), `ci-import-identity.sh` (import the release `.p12` into a temp keychain), `ci-select-xcode.sh` (newest released Xcode 27, or plain `Xcode.app` of major 27), `make-dmg.sh`, `setup-release-signing.sh`, `setup-signing.sh`, `release-certificate.txt` (pinned leaf cert hash), `snap-parity.sh`.

**.github/workflows/release.yml**: on tag `v*` only (no PR/push CI). Runner `xcode-27`. Steps: check out the tag by hand (SHA-256 repo), `scripts/ci-select-xcode.sh` + `xcode-select -s`, `brew install xcodegen`, `scripts/check-version.sh`, import signing identity (secrets `RELEASE_P12_BASE64`, `RELEASE_P12_PASSWORD`), `make test`, `make dmg`, `gh release create` with the DMG and its `.sha256`. Signing: self-made "Catav Release" identity, not notarized. Rust is not built or tested anywhere in CI today.

**Where a `cargo build` hooks in.** Not present in the repo; options: (1) a Makefile prerequisite before `xcodebuild` (matches `rust-test`/`snap-parity`, simplest, but a raw Xcode build then lacks the library); (2) an XcodeGen `preBuildScripts` entry on the Catav target running `cargo build --release -p catav-ffi` with the output `rust/target/release/libcatav_ffi.a`, plus `LIBRARY_SEARCH_PATHS`, `OTHER_LDFLAGS: -lcatav_ffi` and a header search path (or module map) for the cbindgen header. (2) needs `ENABLE_USER_SCRIPT_SANDBOXING: NO` for that target (the sandbox forbids writing `rust/target` and reaching the network) and an explicit PATH (Xcode's script phase has no cargo; Homebrew rustup is keg-only, Makefile:56-57).

**What CI would need**: rustup/cargo on the `xcode-27` image (not found in the repo whether it ships one); the pinned toolchain `1.92.0` + clippy + rustfmt (`rust/rust-toolchain.toml`) downloaded on first use; crates from the registry (`tiny-skia`, `ttf-parser`, `serde`, `serde_json`; `Cargo.lock` committed, no vendoring), so network at build; a `make rust-test` step (tests need macOS fonts at `/System/Library/Fonts`: handoff phase 5 says `tests/text.rs` and `tests/shadows.rs` expect them); `cargo` runs in `make test`'s place now that CatKitTests goes away.

**`make energy` exactly**: Release build of the Catav scheme (`build/energy-build.log`), then 6 presets x 2 rounds: `idle idle-christmas asleep asleep-christmas idle-newyear-waves idle-backlight` (`PRESETS=` narrows), each as `caffeinate -d Catav.app/Contents/MacOS/Catav -CatavEnergyProbe <preset> | grep ENERGY` (Makefile:`energy`). The probe (`Catav/Debug/EnergyProbe.swift`) shows the cat in a real `CatPanel` at the Large size (240x206, `CatSize.large.canvasSize`) at the bottom-left of the main screen's visible frame (+24, +24), live clock, pointer tracking off, theme Ink, ANSI geometry; presets set the config in code (Christmas "Always" on/off, `sleepDelay = 3` for asleep, New Year Dec 28 with garland waves and scarf, backlight Custom full); sends a fixed `LocalTime` (12/28, noon). Warm-up 10 s, then measures 30 s (`warmUp`, `measure`: EnergyProbe.swift:11-12; the Makefile comment says 40 s per preset): app CPU = `getrusage(RUSAGE_SELF)` user+system delta over wall time; WindowServer CPU = `pgrep -x WindowServer` + `ps -o time=` delta (or `n/a`). Output `ENERGY <preset> catav X% windowserver Y%`, then `exit(0)`. About 8-9 minutes in total. It reads no settings; needs the display awake. Spec gate (app CPU only): idle 2.0 %, asleep 0.8 %, idle with Christmas 2.2 %, each within +0.5 pp; typing checked by hand. README quotes lower figures (0.7 % asleep, 1.4 % idle, README:6), so baseline numbers should be re-measured with the Swift build first. The probe builds a `CatView`, so it must move to `RustCat`; the other probes in AppDelegate (audio, backlight) call only Catav code.

## 6. Tests that stay Swift

From `rust/PORTING.md` (every row whose "Unported" column is not "none"). After CatKit is deleted none of them can `import CatKit`; **there is no Catav app test target today** (project.yml has only `CatKitTests`; `Catav` is an application, so its tests need a unit-test bundle with `TEST_HOST` or the shell code moved into a framework/static target).

| Swift test (CatKitTests/) | exercises | would live |
|---|---|---|
| CapsLockTests.theSystemFlagMapsToCapsLock | `EventTapLogic` (CGEventFlags -> ModifierSet/KeyEvent) | new CatavTests, next to `KeyboardMonitor` |
| CatViewWindowTests.leavingTheWindowStopsThePurr | `CatView` in an `NSWindow`: `onPurrChanged(false)` on window removal (CatView.swift:129-132) | CatavTests against `RustCat` (the new view) |
| HeadphonesTests.detectionTable | `HeadphonesDetection` | CatavTests (type moves into `Catav/Input`) |
| LayoutLabelTests (7) | `LayoutLabels` (Carbon) | CatavTests |
| PreviewTests.playerIsReleasedWithItsView | ARC cycle player <-> view | CatavTests (new Swift preview wrapper + C handle release) |
| PreviewTests.liveSkipContinuesFromTheSkippedTime (live-clock half) | `timeOffset` on a live `CatView` | CatavTests (the `RustCat` clock offset) |
| RendererBenchmark.newYearPropsStayWithinTheEnergyBudget, christmasPropsStayWithinTheEnergyBudget | renderer cost budget | Rust bench (`catav-draw/benches/render.rs`) once the backend is chosen (render-cost.md) |
| ReviewFixTests.revokeThenRegrant, grantWhoseTapFailsNeedsRelaunch | `PermissionTracker` | CatavTests |
| ReviewFixTests.purrRendersOnBackgroundThread | `PurrGenerator` / AVAudioEngine | CatavTests |
| SenseLoopTests (5: readsOnlyWhileWanted, sendsOnlyChanges, becomingWantedReadsAtOnce, hidingTheCatSendsTheOffReadingOnce, comingBackReportsTheFirstReadingEvenIfUnchanged) | `SenseLoop` | CatavTests (the type moves to `Catav/Input`; it reads `ModuleSettings`, which becomes an FFI value, see 8) |
| SunTests.zoneCoordinates | `ZoneCoordinates` (zone.tab) | CatavTests |
| TeaTests / TeaReviewFixTests.localTimeIsGregorian | `LocalTime.make` | CatavTests |
| VideoDetectionTests (2: ignores calls/presentations/Catav, keep-awake tools) | `VideoDetection` | CatavTests |

That is 26 items: 23 whole tests, one live-clock half and the two benchmark budgets (1+1+1+7+2+2+3+5+1+1+2). Also Swift-only today: `make bench`'s Swift half and the fixture recorder (`make golden-record`).

## 7. Swift paths Rust reads (to replace before deleting)

| file:line | reads | note |
|---|---|---|
| rust/catav-core/tests/golden.rs:42 | dir `CatKitTests/BehaviorGolden/Fixtures` (`every_fixture_has_a_scenario`) | 20 `*.trace.zlib`, 1.6 MB |
| rust/catav-core/tests/golden.rs:128 | `CatKitTests/BehaviorGolden/Fixtures/<name>.trace.zlib` for each `golden_*` test | the macro expands to 20 tests; move the dir into `rust/` and fix both strings |
| rust/catav-snap/tests/harness.rs:32-33 | `catsnap/Scenarios.swift` (`swift_scenario_names`: text after `static func named(`) | replace by a checked-in list |
| rust/catav-snap/tests/harness.rs:154 | `catsnap/Scenarios.swift` (`galleryThemes()` body compared with `SWIFT_GALLERY_RULE`) | same |
| rust/catav-snap/tests/harness.rs:168 | `CatKit/Render/CatTheme.swift` (`public init(fur:` defaults) | same |
| rust/catav-draw/tests/support/mod.rs:22 and `tests/data/cg_refs.swift` | reference PNGs made by running `cg_refs.swift` (a Swift script, not CatKit) | stays; the CG references are the oracle |
| scripts/snap-parity.sh:33, 57-59, 114 | `build/DerivedData/.../Debug/catsnap` (Swift catsnap build) | the parity tool disappears with Swift catsnap; `make snap-review` consumes its output |
| rust/PORTING.md, doc comments | mention Swift files as provenance | not reads |

`grep` over `rust/` (`--include='*.rs' '*.toml' '*.sh'`, excluding `target/`) found no other reads of `.swift`, `CatKit`, `CatKitTests`, `catsnap` or `BehaviorGolden`; `catav-snap review.rs` only has a field named `swift` (compare structs).

## 8. Surprises

1. **Live seed and clock.** `CatSession::new(.., seed: None, ..)` picks 42 and starts at 0 (session.rs:101, 105). Swift's live cat uses a random seed and `CACurrentMediaTime()` (CatView.swift:93-97). `RustCat` must pass a random seed itself, keep its own time origin and `timeOffset` for `skip`, and feed `step_to(t)`; previews use seed 7 and a 0 origin (`PreviewPlayer::SEED`).
2. **Input timestamps are one frame stale.** Rust stamps stimuli, keys and the pointer with the last step's time; Swift stamps with live time and the pointer with the step's `t` before the step (CatView.swift:154, 289). While paused or asleep (8 fps) the lag is large. The ABI needs `catav_step(dt, now)` to set the clock first, or `receive(.., now)` (the "clock hook").
3. **`CatSession::skip(+inf)` hangs** (only NaN and <= 0 are rejected). The catalog builder rejects preview skips over `MAX_SKIP` (900 s, catalog_builder.rs:293) but the ABI must still guard.
4. **Drawing is not in the session.** The frame carries no theme, labels, fonts, scale or pixels; `Renderer::apply` needs the `CatSession` (clock + pop-ups), so session and renderer must live in one FFI object, stepped then applied back to back (stepping contract; `advance` batches break fades). `catav_render` must also own the base transform (`scale(backing * W/200)`, canvas height from width only, as `layout` does: cat_renderer.rs:306), a pixel buffer at backing scale, a `Cache`, fonts (`MacFonts::load` reads SF files directly, ~12.8 MB), and a color space choice for the layer (parity was measured in sRGB premultiplied: CatView.swift:219-221).
5. **Energy gate currently fails on paper.** Rust render alone costs 2-3x the whole-app gate at idle/asleep/Christmas (render-cost.md); the plan must pick dirty rects or the Core Animation backend (reading `is_static` and `display_list()`) before the gate, and `make energy`/`EnergyProbe` must be ported first to get a Swift baseline (README's 1.4 % idle vs the spec's 2.0 %).
6. **Panel height is rounded** (`(w*172/200).rounded()`: 120 / 155 / 206) while previews and snapshots are unrounded; keep `k` from width.
7. **Things that exist only in Swift and have no twin:** `CatView.portrait` (the 14 swatch portraits and accessory tiles in Settings), demo typing (`demoText`, onboarding and Settings), `LocalTime.make` and the zone.tab table, `SenseLoop`, `PermissionTracker`, `VideoDetection`, `HeadphonesDetection`, `EventTapLogic`, `LayoutLabels`, `PurrGenerator`, the `StatsStore` file/lock/calendar half, the UserDefaults adapter for `ModuleSettingsStore`, and `Icon.swift` (the app-icon generator; no Rust twin, `make snap SCENARIO=icon`).
8. **`SenseLoop` takes `ModuleSettings` by value** (`wanted: (ModuleSettings, Bool) -> Bool`), and `AppSettings.modules` is a CatKit value type bound to SwiftUI (`settings.modules[spec:]`, `Bindable`). After the move `ModuleSettings` is a Rust object behind the ABI: every SwiftUI binding, `observeSettings()` (`withObservationTracking` on `settings.modules`, AppModel:253-269), `BehaviorPreviewStage`'s `options != c.options` comparison (:118) and `AppSettings` Equatable-ness need a Swift mirror or a version counter. Wants-predicates for the senses (backlight, video, battery, music) must be exposed as ABI queries.
9. **Settings UI is data-driven from Rust types holding `&'static str` and closures** (`SettingSpec`, `BehaviorPreview.setup/steps/shows`): the ABI exports flat copies (title, summary, kind, choices, range, footnote, `shown_when`, `storage_key`, defaults; preview id/title/when) and plays previews by (module id, preview id). Order matters: `settings_order()` (ranking, standard_catalog.rs:87) not catalog order.
10. **`Mode` for the menu** is the last value polled every 0.5 s into `AppModel.catMode` (AppModel:165) and mapped to text with the standard catalog; `CatSession::status_text` only knows the current mode.
11. **No fixture recorder in Rust.** After CatKit goes, `make golden-record` and the 20 `.trace.zlib` can't be re-recorded (golden.rs only replays); `make bench` and `make test` stop meaning anything; `make snap-*` and `scripts/snap-parity.sh` die with Swift catsnap, taking the only parity oracle with them (the frozen oracle is `rust/catav-snap/tests/snap_hashes.txt`, macOS only, plus the CG references in `catav-draw/tests/data`).
12. **Release/CI traps.** `ENABLE_USER_SCRIPT_SANDBOXING: YES`; `release.yml` runs only `make test` (Rust never runs in CI) and only on tags; the `xcode-27` runner's Rust toolchain is unknown; `rust-toolchain.toml` pins 1.92.0 (a first run downloads it); the profile has `panic = "abort"` (a Rust panic through the ABI kills the app, so keep `extern "C"` fns panic-free or catch at the edge); only `aarch64-apple-darwin` is installed locally; the DMG is arm64 only.
13. **Privacy departure to keep.** `CatSession::handle` keeps no typed text when `show_popups` is false (Swift kept it 0.3 s regardless); `Popup` and `KeyEvent` `Debug` print `<redacted>`. The ABI must not log or copy `characters` beyond the call; the C string for `KeyEvent.characters` is up to 8 UTF-16 units from the tap (EventTapLogic.swift:31-36).
14. **Spec vs code on fonts.** Spec §4 says a `fontdue`/`ab_glyph` rasterizer with a bundled fallback; the code uses `ttf-parser` outlines from the system SF files, no bundled fallback yet (fonts.rs:24-26), and Lucida Grande as glyph fallback.
15. **Hooks and threads.** `before_step`/`on_frame`/`on_purr_changed` are `Arc<dyn Fn + Send + Sync>` and `before_step` receives `&mut CatSession`; the ABI's `onPurrChanged` callback fires inside `step`, on the main thread, so the Swift closure can touch AppKit but must not re-enter the same `CatavCat*`.
16. **Menu-bar and Settings code call `BehaviorCatalog.standard` statics** (`DesignSystem.swift:66`, `SettingsView.swift:248`, `AppSettings.swift:34, 53`) with no cat instance; the ABI needs catalog-level (instance-free) queries.
