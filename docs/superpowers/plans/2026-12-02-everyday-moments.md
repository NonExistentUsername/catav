# Everyday moments: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** The cat notices small moments of a day at a Mac and lives a little on its own:
- copy and paste, save, a held key, Caps Lock typing;
- the Caps Lock light;
- the paper clip;
- Welcome back;
- Night eyes;
- battery;
- music.

**Architecture:**
- Each moment is a module part: a reaction rule with its gesture, a routine, a mode, or a prop.
- New state lives in facts kept by projections.
- The two new sensors are `PolledSense`s on the app's `SenseLoop`.
- Three engine additions:
  - Caps Lock state;
  - a scene night light for the renderer;
  - a location setting kind.
- Plus a pure sun calculator.

**Tech stack:** Swift 6, AppKit + SwiftUI, CoreAudio, IOKit, CoreLocation, Swift Testing (`make test`).

**Spec:** `docs/superpowers/specs/2026-12-02-everyday-moments-design.md`

## Global constraints

- **Golden fixtures stay byte-identical, except `shortcutHold`.** That one is re-recorded once, in Task 2, with its diff checked.
- **Builds:** `make test`, `make build` and `make bench` stay green.
- **Privacy:**
  - key codes and modifiers only;
  - audio is never read; bundle identifiers are only matched against the two lists, never stored, never passed to the cat (booleans only);
  - location is opt-in, rounded to 0.1°, stored only in settings;
  - no networking.
- **Every new switch's feature declares previews** held to the preview contract. `BehaviorCatalog.settingsRanking` includes every new module.
- **Copy:** short, plain, sentence case, `String(localized:)`, typographic apostrophes.
- **Commit messages** end with `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`. Never merge or push.

## Review focus

1. **Copy spam and stale chips:** ⌘C held or pressed ten times in a row gives one pickup. ⌘V more than 60 s after the copy gives only the small pat. Pinned by `copySpamPicksUpOnce` and `aStaleChipIsNotPatted` (Task 2).
2. **Polar latitudes:** Tromsø in June and December doesn't crash, and the cat stays day or night accordingly. Pinned by `polarDayAndNight` (Task 4).
3. **A Mac without a battery** (level nil): no mood, no gesture. Pinned by `noBatteryNoMood` (Task 5).
4. **Browser audio during a video or a call** is not music. Pinned by `browserAudioDuringVideoOrCallIsNotMusic` (Task 5).
5. **Coming back to a sleeping cat** after hours: the greeting replaces the startle, exactly once. Pinned by `greetingReplacesTheWakeOnce` (Task 3).

---

### Task 1: Caps Lock state and the Caps Lock light

**Files:**
- Modify:
  - `CatKit/Behavior/Modes/BrainFacts.swift` (`capsLock`)
  - `CatKit/Behavior/Senses/KeyboardProjection.swift`
  - `Catav/App/AppModel.swift` (`modifiers(_:)` gains `.maskAlphaShift → .capsLock`)
  - `CatKit/Behavior/CoreModule.swift` (registers the prop)
- Create: `CatKit/Behavior/CapsLockLight.swift`
- Test: `CatKitTests/CapsLockTests.swift`

**Interfaces:**
- **`BrainFacts.capsLock: Bool`**, set in `KeyboardProjection.receive` from:
  - every `KeyInput`'s `modifiers.contains(.capsLock)` (key-ups included);
  - every `ModifiersReported`.
- **`PropID.capsLockLight`; `CapsLockLight: Prop`**, owned by core (always on):
  - state: fill 1 while `facts.capsLock`, else hidden;
  - drawing on `.onKeyboard`: a 1.6-unit dot at the top-left of `scene.keyRect(.capsLock)` (inset 2.2 units), core `#3BE36B`, glow radius 2.4 at 0.55 opacity.
  - **Ruling to record:** the Caps Lock reactions preview (Task 2) shows it; core has no Settings section.

- [ ] **Step 1: Write the failing tests:**
  - `capsLockStateFollowsTheKeys`:
    - a `flagsChanged(isDown: true)` for `.capsLock` with modifiers `[.capsLock]` → `brain.facts.capsLock == true`;
    - then a key down with modifiers `[]` → false.
  - `modifiersReportedCarryCapsLock`: `ModifiersReported(modifiers: [.capsLock])` → true; `[]` → false.
  - `capsLockLightShowsWhileOn`: the `TestCat` frames' `output.props` contain `.capsLockLight` exactly while Caps Lock is on.
  - `theLightSitsOnTheCapsLockKey`: the drawing's dot layer center lies inside `PropScene(…).keyRect(.capsLock)` for ANSI, ISO and JIS.
- [ ] **Step 2: Run** `make test`. Expected: the build fails (`capsLock` missing).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `make test`. Expected: all pass, fixtures unchanged.
- [ ] **Step 5: Commit:** "feat: the cat knows Caps Lock — a small green light on its Caps Lock key while it's on"

### Task 2: Reactions — copy and paste, save, a held key, Caps Lock typing

**Files:**
- Create in `CatKit/Modules/Reactions/`:
  - `Shortcuts.swift` (fact and projection)
  - `ShortcutRules.swift`
  - `ShortcutGestures.swift`
  - `CopyChip.swift`
- Modify:
  - `ReactionsModule.swift` (options and registration)
  - `ReactionsPreviews.swift`
  - `CatKitTests/PreviewContractTests.swift` (ids)
  - `CatKitTests/BehaviorGolden/Fixtures/shortcutHold.trace.zlib` (re-recorded)
  - `README.md`
- Test: `CatKitTests/ShortcutReactionsTests.swift`

**Interfaces:**
- **Options**, all `SettingKey<Bool>` with default `true`, in this order:

  | Key | Title |
  |---|---|
  | `ReactionsModule.copyPaste` | "Copy and paste" |
  | `ReactionsModule.save` | "Save" |
  | `ReactionsModule.heldKey` | "Held keys" |
  | `ReactionsModule.capsLock` | "Caps Lock" |

- **`Shortcuts: Fact`**, kept by `ShortcutsProjection` from `KeyInput`s:
  - `copiedAt: TimeInterval?`: ⌘C or ⌘X down, refreshed on each press;
  - `pickedUpAt: TimeInterval?`
  - `stampedAt: TimeInterval?`
  - `heldKey: KeyCode?` and `repeatingSince: TimeInterval?`: the first repeat of the held key; cleared on its key-up or another key's down;
  - `leanedAt: TimeInterval?`
  - `lastCapsLetterAt: TimeInterval?`
  - `pastedAt: TimeInterval?`: on ⌘V, clears `copiedAt`.
- **Rules** (they see the facts from before the stimulus, so the decisions use the previous state):
  - **`CopyPasteRule`:**
    - ⌘C/⌘X → `.pickUpChip`, unless `pickedUpAt` is within 3 s;
    - ⌘V with `copiedAt` within 60 s → `.patChip`;
    - ⌘V otherwise → `.smallPat`.
  - **`SaveRule`:** ⌘S → `.saveStamp`, unless `stampedAt` is within 10 s.
  - **`HeldKeyRule`** (in `tick`): `.leanOnKey` once `t - repeatingSince ≥ 1` and `leanedAt` is more than 600 s ago (or nil).
  - **`CapsShoutRule`:** a letter key down (A–Z codes) with `facts.capsLock` and `lastCapsLetterAt` more than 5 s ago (or nil) → `.capsShout`.
  - The projection records `pickedUpAt`, `stampedAt`, `leanedAt` and `lastCapsLetterAt` under the same conditions, so rule and fact agree.
  - **Each rule is silent while its option is off.**
- **Gestures**, each `priority: .work` like `enterTap`, so they're about typing and the attention budget doesn't hold them back:

  | Gesture | Clip |
  |---|---|
  | `pickUpChip` | 0.7 s: left paw up to the chest |
  | `patChip` | 0.6 s: left paw down, a press on the keyboard's middle |
  | `smallPat` | 0.4 s |
  | `saveStamp` | 0.8 s: right paw up, firm down on the front edge, a slow blink |
  | `leanOnKey` | 1.4 s: shoulder down toward the held key's paw side, a small wobble, head tilt, gaze to the person; ends on its own. **Ruling to record:** a gesture, not a layer, since layers can't read facts; the spec's "ends with the key-up" becomes "ends within 1.4 s" |
  | `capsShout` | 0.9 s: ears flat back, eyes wide, body lean back 1.5 units |

- **`CopyChip: Prop`** on `.leftPaw`: shown while `copiedAt` is within 60 s and after `pickedUpAt`. A rounded 3×2-unit chip in the eye color with a soft glow; a ripple ring on `.onKeyboard` at the pat for 0.5 s after `pastedAt`.
- **Previews**, added after the existing three:

  | id | Title | Caption |
  |---|---|---|
  | `copyPaste` | "Copy and paste" | "When you press ⌘C, then ⌘V." |
  | `save` | "Save" | "When you press ⌘S." |
  | `heldKey` | "Held key" | "When you hold a key down." |
  | `capsLock` | "Caps Lock" | "When you type with Caps Lock on." |

  - `copyPaste`: steps ⌘C at 0.5 and ⌘V at 3.5; shows `.gesture(.pickUpChip)`, `.prop(.copyChip)`, `.gesture(.patChip)`.
  - `capsLock`: Caps Lock on at 0.3, then "hello" typed; shows `.prop(.capsLockLight)`, `.gesture(.capsShout)`.
  - The others show their gesture.

- [ ] **Step 1: Write the failing tests** (`TestCat`, default options):
  - `copyThenPastePatsTheChip`: ⌘C at 1 → `pickUpChip`, and `copyChip` in props from about 1.1. ⌘V at 5 → `patChip`, and the chip gone by 5.8.
  - `copySpamPicksUpOnce` (Review Focus 1): ⌘C at 1.0, 1.4, 1.8, 2.2 → one `pickUpChip`.
  - `aStaleChipIsNotPatted` (Review Focus 1): ⌘C at 1, ⌘V at 62 → `smallPat`, no `patChip`.
  - `saveStampsAtMostEveryTenSeconds`: ⌘S at 1, 3 and 12 → stamps at 1 and 12.
  - `aHeldKeyLeansOnceAfterASecond`: Delete down at 1, repeats every 0.1 s until 3 → `leanOnKey` once, between 2.0 and 2.2; the same again at 100 s → no second lean.
  - `capsLockTypingShoutsOncePerBurst`: Caps Lock on, letters at 1–3 every 0.2 → one `capsShout`; letters at 10 → a second.
  - `eachOptionSilencesItsReaction`: each option off → its gesture never plays in the scenario above.
- [ ] **Step 2: Run** `make test`. Expected: the build fails (options and gestures missing).
- [ ] **Step 3: Implement**, then extend `PreviewContractTests.theScenesEachFeatureOffers` for reactions: `["zone", "deleteSpree", "enterTap", "copyPaste", "save", "heldKey", "capsLock"]`.
- [ ] **Step 4: Run** `make test`. Expected: everything passes but the golden `shortcutHold` (copy now reacts).
- [ ] **Step 5: Re-record `shortcutHold` alone,** using `make golden-record` and restoring every other fixture with `git checkout`.
  - Decompress the old and new traces (raw deflate) and diff them.
  - Expected: the lines differ only from 0.7 s (the ⌘C), in the gesture, prop and pose columns of the pickup and chip.
  - Record the diff summary in the ledger.
- [ ] **Step 6: Run** `make test`. Expected: all pass.
- [ ] **Step 7: Look:** `make snap SCENARIO=preview:reactions.<id>` for each new scene.
- [ ] **Step 8: README** "Using it", Reactions line: add "carries a little chip from ⌘C to ⌘V, stamps ⌘S, leans on a key you hold, and startles at Caps Lock shouting; each has its own switch".
- [ ] **Step 9: Commit:** "feat: reactions to copy and paste, save, a held key and Caps Lock typing (golden shortcutHold re-recorded: the copy pickup)"

### Task 3: The paper clip and Welcome back

**Files:**
- Modify in `CatKit/Modules/Routines/`:
  - `RoutinesFact.swift` (`Routine.paperClip`)
  - `RoutinesModule.swift` (toggle)
  - `RoutineActivities.swift` (`batPaperClip`)
  - `RoutineProps.swift` (`PaperClip`)
  - `RoutinesPreviews.swift`
- Create `CatKit/Modules/WelcomeBack/`:
  - `WelcomeBackModule.swift`
  - `WelcomeBackFact.swift`
  - `WelcomeBackGesture.swift`
  - `WelcomeBackPreviews.swift`
- Modify:
  - `CatKit/Modules/Sleep/AsleepMode.swift` (the wake gesture)
  - `CatKit/Behavior/StandardCatalog.swift` (module and `settingsRanking`)
  - `README.md`
- Test: `CatKitTests/RoutinesTests.swift`, `CatKitTests/WelcomeBackTests.swift`

**Interfaces:**
- **The paper clip routine:**
  - `Routine.paperClip`: activity `.batPaperClip` (14 s), cooldown 6 × 3600, weight 0.3.
  - `RoutinesModule.paperClip = SettingKey<Bool>(.routines, "paperClip", default: true)`, titled "Plays with a paper clip", after "Visits the litter box".
  - **`PaperClip: Prop`** on `.onKeyboard`, gated like `FoodBowl`. The clip lies on the top edge at x 108, is batted at 3 s and 6 s (it wobbles), is nudged at 10 s, slides off and falls (drops 30 units, fades by 12 s).
  - **Preview** `paperClip`, "Paper clip", with the routines' caption: `play(.batPaperClip, at: 0.5)`, length 15; shows `.activity(.batPaperClip)`, `.prop(.paperClip)`.
- **Welcome back:**
  - `ModuleID.welcomeBack`: title "Welcome back", summary "Greets you when you’re back after hours away."
  - `WelcomeBackModule.after = SettingKey<Double>(.welcomeBack, "after", default: 7200)`, a choice: "1 hour" 3600, "2 hours" 7200, "4 hours" 14400.
  - **`WelcomeBack: Fact`:** `seenInputAt: TimeInterval`, `returnedAt: TimeInterval?`, `returnedNow: Bool` (true for exactly one tick) and `greetedAt: TimeInterval?`.
  - **`WelcomeBackProjection.tick`:** when `facts.lastInputAt > seenInputAt + 1` and `facts.lastInputAt - seenInputAt ≥ after` (module on), set `returnedAt = facts.lastInputAt` and `returnedNow = true`. Always set `seenInputAt = facts.lastInputAt`.
  - **Gesture `welcomeBack`:** priority `.attention`, 1.6 s: ears up, eyes bright, a 3-unit hop, a slow blink.
  - **Awake:** `WelcomeBackRule.tick` gives it when `returnedNow` and `greetedAt != returnedAt`.
  - **Asleep:** `AsleepLifecycle.willExit` gives `.welcomeBack` instead of `.startle` or `.gentleWake` when `facts[WelcomeBack.self].returnedAt` is at or after `asleepSince` and the module is on, and sets `greetedAt = returnedAt`.
  - Add `.welcomeBack` to `settingsRanking` after `.routines`.
  - **Preview** `back`, "Back after hours", caption "When you come back after the time you chose.":
    - setup `sleepDelay = 30` and `WelcomeBackModule.after = 60` (any value is accepted), so the absence fits the 15-minute skip cap;
    - skip 62; a key at 64; length 6;
    - shows `.gesture(.welcomeBack)`.

- [ ] **Step 1: Write the failing tests:**
  - **Routines:**
    - `paperClipPlaysAndFallsOff`: forced `play(.batPaperClip)` → `.paperClip` in props during 0–12 s, gone by 13.
    - `paperClipToggleIsHonoured`: only Paper clip on, over 6 h idle → every routine is `batPaperClip`, at least 6 h apart.
  - **Welcome back:**
    - `greetsAfterTwoHoursAway`: Sleep off; a key at 0, then a key at 7201 → one `welcomeBack`.
    - `noGreetingAfterOneHourFiftyNine`: keys at 0 and 7140 → none.
    - `greetingReplacesTheWakeOnce` (Review Focus 5): Sleep on; keys at 0, then 7300 → exactly one `welcomeBack` and no `startle`.
    - `aShortNapStillStartles`: Sleep on, `sleepDelay = 30`; keys at 0, then 200 → `startle`, no `welcomeBack`.
- [ ] **Step 2: Run** `make test`. Expected: the build fails.
- [ ] **Step 3: Implement.** Update `theScenesEachFeatureOffers`: routines + `"paperClip"`; welcomeBack `["back"]`.
- [ ] **Step 4: Run** `make test`. Expected: all pass, and fixtures unchanged apart from Task 2's.
- [ ] **Step 5: Look** at `preview:routines.paperClip` and `preview:welcomeBack.back`.
- [ ] **Step 6: README** "Using it": a line for each.
- [ ] **Step 7: Commit:** "feat: the paper clip (a routine) and Welcome back after hours away"

### Task 4: Night eyes — the sun, the location setting, the night light

**Files:**
- Create:
  - `CatKit/Behavior/Senses/Sun.swift`
  - `CatKit/Behavior/Senses/ZoneCoordinates.swift`
  - `CatKit/Modules/NightEyes/` with `NightEyesModule.swift`, `NightFact.swift`, `NightLight.swift` and `NightEyesPreviews.swift`
  - `Catav/App/LocationRequester.swift`
- Modify:
  - `CatKit/Behavior/Senses/LocalTime.swift`
  - `CatKit/Behavior/Senses/CalendarFact.swift`
  - `CatKit/Behavior/ModuleSettings.swift` (`SettingKind.location`)
  - `CatKit/Behavior/Props.swift` and `CatKit/Render/PropLayers.swift` (`SceneLight`)
  - `CatKit/Render/CatRenderer.swift` and `KeyboardLayers.swift` (night)
  - `Catav/UI/Settings/SettingsView.swift` (the location control)
  - `project.yml` (`NSLocationUsageDescription`)
  - `Catav/Resources/Catav.entitlements` (`com.apple.security.personal-information.location`, since the app uses the hardened runtime)
  - `StandardCatalog.swift` and `README.md`
- Test: `CatKitTests/SunTests.swift`, `CatKitTests/NightTests.swift`

**Interfaces:**
- **`enum SunDay: Equatable { case normal(sunrise: Double, sunset: Double), polarDay, polarNight }`** and `Sun.day(month:day:utcOffset:latitude:longitude:) -> SunDay`:
  - NOAA formulas with the official zenith 90.833°;
  - seconds into the local day;
  - the year is fixed to a non-leap year; that error is under 2 minutes.
- **`ZoneCoordinates.lookup(_ identifier: String) -> (latitude: Double, longitude: Double)?`** reads `/usr/share/zoneinfo/zone.tab` once (cached), parsing `±DDMM[SS]±DDDMM[SS]`.
- **`LocalTime`** gains:
  - `utcOffset: Double` (seconds; default 0);
  - `zoneLatitude: Double?` and `zoneLongitude: Double?` (default nil);
  - `make(at:timeZone:region:)` fills them (`timeZone.secondsFromGMT(for:)`, `ZoneCoordinates.lookup(timeZone.identifier)`).
  - `CalendarDay` keeps them.
- **`SettingKind.location`:**
  - `SettingSpec(latitude: SettingKey<Double>, longitude: SettingKey<Double>, title:)`, one spec for the pair; Settings stores both keys.
  - `NightEyesModule.latitude` and `.longitude` default `.nan`.
- **`NightEyesModule`** (`.nightEyes`): "Night eyes", "After dark, only its eyes and the keys glow."
  - `when` choice: "After sunset" 0 (default), "Always" 1. The switch is Off. **Ruling to record:** this replaces the spec's "Off" choice.
  - The location spec, with footnote: "Your location stays on this Mac. Without it, Catav estimates sunset from your time zone."
- **`Night: Fact`** `amount: Double` (0…1), from `NightProjection.tick` using `CalendarDay` and the options. The position is:
  1. the set location;
  2. else the zone's coordinates;
  3. else latitude ±45° by hemisphere, with longitude = (utcOffset − 3600 if `TimeZone.current.isDaylightSavingTime()`, else utcOffset) / 240. The app sets the daylight-saving flag in `LocalTime` as `daylightSaving: Bool`.

  The amount ramps 0 → 1 from sunset − 20 min to sunset + 20 min, and 1 → 0 around sunrise. Polar day gives 0, and polar night gives 1. "Always" gives 1.
- **`SceneLight: Sendable, Equatable { night: CGFloat }`:**
  - `PropDrawing.sceneLight: SceneLight?` (default nil).
  - **`NightLight: Prop`** (`.nightLight`, fill = amount, shown while amount > 0). Its drawing returns `SceneLight(night: 0.55 · amount)` and has no visible parts.
- **Renderer `setNight(_ n: CGFloat)`**, applied in `applyProps` from the strongest `sceneLight`, only when the value changes (quantized to 1/32):
  - fur, body, tail, head and keyboard body and caps mix toward black by `n`;
  - eyes, lit keys, legends under backlight, pop-ups and `.foreground` props stay as they are;
  - an eye-glow layer (a soft radial glow in the iris color behind each eye) takes opacity `n / 0.55`.
  - Test accessors: `nightAmount`, `eyeGlowOpacity`, `keyFill(_:)` (exists).
- **The app:**
  - **`LocationRequester`:** a one-shot `CLLocationManager` request on the button. On success it rounds to 0.1° and writes both keys; on denial or failure it leaves them.
  - **The Settings control:**
    - shows "Estimated from your time zone (City)" (the city from the zone identifier's last component, underscores as spaces) or "52.4°N, 4.9°E";
    - **Use My Location** (shows a progress spinner while asking) and **Clear**.
- **Previews:**
  - `nightfall`, "Nightfall", caption "Around sunset, where you are.":
    - `LocalTime` for 21 June at sunset − 25 min, Amsterdam's zone coordinates, `utcOffset` 7200;
    - skip 0, length 12, shows `.prop(.nightLight)`.
    - **Ruling to record:** only 12 s of a 40-minute ramp. The scene's clock runs at normal speed, so the dim begins within it and looks partial.
  - `night`, "Night", caption "After dark.": a midnight `LocalTime`; length 6; shows `.prop(.nightLight, fill: 0.99...1)`.
  - Add `.nightEyes` to `settingsRanking` after `.keyboardBacklight`.

- [ ] **Step 1: Write the failing tests:**
  - `SunTests.amsterdamMidsummer`: (6, 21, 7200, 52.37, 4.90) sets at 22:06 ± 3 min and rises at 05:18 ± 3 min.
  - `SunTests.sydneyMidwinter`: (6, 21, 36000, −33.87, 151.21) sets at 16:54 ± 3 min.
  - `SunTests.polarDayAndNight` (Review Focus 2): Tromsø (69.65, 18.96) on 21 June is `.polarDay`, and on 21 December (`utcOffset` 3600) is `.polarNight`.
  - `ZoneCoordinatesTests`: Europe/Amsterdam ≈ (52.37, 4.90) ± 0.05; Australia/Sydney ≈ (−33.87, 151.22); an unknown identifier is nil.
  - `NightTests`:
    - `daylightIsZeroMidnightIsOne`: Amsterdam zone, 21 June: noon 0, 01:00 1.
    - `theRampCentresOnSunset`: at sunset the amount is 0.5 ± 0.05.
    - `aSetLocationWins`: location set to Sydney with an Amsterdam zone → follows Sydney's sunset.
    - `alwaysIsNight`: "Always" → 1 at noon.
    - `rendererDimsButEyesAndLitKeysStay`: `setNight(0.55)` → a keycap's fill is darker, a lit key's fill unchanged, `eyeGlowOpacity == 1`.
- [ ] **Step 2: Run** `make test`. Expected: the build fails.
- [ ] **Step 3: Implement** CatKit, then the app (Settings control, `LocationRequester`, plist, entitlement). Update `theScenesEachFeatureOffers` with nightEyes `["nightfall", "night"]`.
- [ ] **Step 4: Run** `make test` and `make build`. Expected: both pass, fixtures unchanged apart from Task 2's.
- [ ] **Step 5: Look:**
  - `make snap SCENARIO=preview:nightEyes.night` at 240 and 480 px. The eyes glow and the fur is near-black; the keyboard is dimmed but the legends stay readable when the backlight is on.
  - `-CatavSnapshotUI` for the Night eyes section with the location row.
- [ ] **Step 6: README** "Using it" (Night eyes, location privacy) and the "Privacy, precisely" section (location).
- [ ] **Step 7: Commit:** "feat: night eyes — after sunset the cat dims and its eyes glow; sunset from your time zone's city or a location you set"

### Task 5: Battery and music

**Files:**
- Create:
  - `CatKit/Modules/Battery/` with `BatteryModule.swift`, `BatteryFact.swift` (stimulus, fact, projection), `BatteryModes.swift`, `BatteryGestures.swift`, `ChargingBolt.swift`, `BatteryPreviews.swift`
  - `CatKit/Modules/Music/` with `MusicModule.swift`, `MusicFact.swift`, `ListeningModes.swift`, `MusicPreviews.swift`
  - `Catav/Input/BatterySensor.swift`, `Catav/Input/AudioActivitySensor.swift`
- Modify:
  - `Catav/App/AppModel.swift` (`makeSenses`)
  - `StandardCatalog.swift`
  - `README.md`
- Test: `CatKitTests/BatteryTests.swift`, `CatKitTests/MusicTests.swift`, `CatKitTests/SenseLoopTests.swift` (if helpful)

**Interfaces:**
- **Battery:**
  - **Stimulus `BatteryChanged(level: Double?, charging: Bool)`** (level nil: no battery). **Fact `Battery { level: Double?, charging: Bool, pluggedAt: TimeInterval? }`.**
  - **`BatteryModule`** (`.battery`):
    - title "Battery";
    - summary "Droops when your battery runs low; perks up when plugged in.";
    - footnote "Only on Macs with a battery."
  - **Modes, ranked in `.ambient`:**
    - `batteryFlat`: level < 0.10, not charging, while idle. Rank `.ambient.above(.drowsy, .listening, .listeningWithHeadphones, .batteryLow)`. A pose lying flat on the keyboard edge (body lift +6, squash 0.25, head down 8, eyes half).
    - `batteryLow`: level < 0.20, not charging. Rank `.ambient.below(.drowsy, .listening, .listeningWithHeadphones)`. Pose: ears −0.35, eyes half-lidded.
  - **Gesture `perkUp`** (1 s: ears up, eyes wide, a small lift) when charging turns true. **`ChargingBolt: Prop`** (`.scene`, 2 s after `pluggedAt`, a 5×8-unit yellow `#FFD23F` bolt at the cat's right).
  - **The sensor:** `IOPSCopyPowerSourcesInfo` → the internal battery's current/max capacity and "Is Charging" or AC power. `PolledSense(every: 60, wanted: { s, _ in s.isOn(BatteryModule()) }, …)`.
  - **Previews:**
    - `low`, "Low battery", caption "Below 20 %.": `BatteryChanged(0.15, false)` at 0.3 → `.mode(.batteryLow)`;
    - `flat`, "Nearly empty", caption "Below 10 %, while you’re away.": 0.07 → `.mode(.batteryFlat)`;
    - `pluggedIn`, "Plugged in", caption "When you plug in the charger.": 0.15 not charging at 0.3, charging at 2 → `.gesture(.perkUp)`, `.prop(.chargingBolt)`.
- **Music:**
  - **`AudioActivity: Equatable, Sendable { musicApp: Bool, browser: Bool, microphone: Bool }`** with `static let none`, and the stimulus `AudioActivityChanged(activity: AudioActivity)` (booleans only).
  - **Fact `Music { on: Bool, since: TimeInterval? }`:** on = `musicApp || (browser && !microphone && !facts[Popcorn.self].videoOn)`, re-evaluated on every stimulus and tick (video can change). `since` is reset when it turns on.
  - **`MusicModule`** (`.music`): title "Music", summary "Bobs along when music plays."
  - **Modes, ranked in `.ambient`, while awake and not typing**, after 5 s of music:
    - `listening`: rank `.ambient.above(.drowsy, .batteryLow).below(.batteryFlat, .listeningWithHeadphones)`; a looping 0.6 s head-bob clip (100 bpm, `headY ±1.2`, `headTilt ±0.03`);
    - `listeningWithHeadphones` (also `HeadphonesWorn`): rank `.ambient.above(.drowsy, .batteryLow, .listening).below(.batteryFlat)`; a looping 1.2 s sway with eyes closed.
  - **The sensor (`AudioActivitySensor`):** CoreAudio's `kAudioHardwarePropertyProcessObjectList`, and for each process `kAudioProcessPropertyBundleID`, `kAudioProcessPropertyIsRunningOutput` and `kAudioProcessPropertyIsRunningInput`.
    - **Music apps:** `com.apple.Music`, `com.spotify.client`, `com.tidal.desktop`, `com.deezer.deezer-desktop`, `com.amazon.music`, `tv.plex.plexamp`, `com.swinsian.Swinsian`, `co.brushedtype.doppler-macos`, `com.coppertino.Vox`.
    - **Browsers** (prefix match, so helpers count): `com.apple.Safari`, `com.apple.WebKit.GPU`, `com.google.Chrome`, `company.thebrowser.Browser`, `org.mozilla.firefox`, `com.microsoft.edgemac`, `com.brave.Browser`, `com.operasoftware.Opera`, `com.vivaldi.Vivaldi`, `com.kagi.kagimacOS`.
    - Catav's own bundle is ignored.
    - `PolledSense(every: 4, wanted: { s, onScreen in s.isOn(MusicModule()) && onScreen }, …, offReading: AudioActivity.none)`.
  - **Previews:**
    - `music`, "Music", caption "While music plays, and you’re not typing.": musicApp at 0.3, skip 0, length 10 → `.mode(.listening)`;
    - `headphones`, "With headphones", caption "While music plays in your headphones.": `HeadphonesChanged(on: true)` at 0.2 and musicApp at 0.3 → `.mode(.listeningWithHeadphones)`.
  - Add `.music` and `.battery` to `settingsRanking` after `.headphones`.

- [ ] **Step 1: Write the failing tests:**
  - **Battery:**
    - `lowBatteryDroops`: 0.15 → `batteryLow` while idle, and `typing` while typing.
    - `nearlyEmptyFlopsWhileIdle`: 0.07 → `batteryFlat`.
    - `pluggingInPerksUp`: not charging, then charging → one `perkUp` and the bolt for 2 s.
    - `noBatteryNoMood` (Review Focus 3): `level: nil` → none of these.
  - **Music:**
    - `musicAppPlaysAfterFiveSeconds`: `musicApp` at 1 → `listening` from 6, not before.
    - `browserAudioCountsWithoutVideoOrCall`: `browser` → `listening`.
    - `browserAudioDuringVideoOrCallIsNotMusic` (Review Focus 4): `browser` with `VideoPlayingChanged(on: true)` → never `listening`; `browser` with `microphone` → never.
    - `headphonesSway`: `HeadphonesChanged(on: true)` + `musicApp` → `listeningWithHeadphones`.
    - `typingWins`: music plus keys → `typing`.
  - **`AudioActivitySensor`'s classification** as a pure function `classify(processes: [(bundleID: String, output: Bool, input: Bool)], own: String) -> AudioActivity`, in CatKit so it can be tested:
    - Spotify output → musicApp;
    - `com.google.Chrome.helper` output → browser;
    - Zoom input → microphone;
    - Catav's own output ignored.
- [ ] **Step 2: Run** `make test`. Expected: the build fails.
- [ ] **Step 3: Implement** CatKit (modules, `classify`), then the app's two sensors in `makeSenses`. Update `theScenesEachFeatureOffers`: battery `["low", "flat", "pluggedIn"]`, music `["music", "headphones"]`.
- [ ] **Step 4: Run** `make test`, `make build` and `make bench`. Expected: all pass, fixtures unchanged apart from Task 2's.
- [ ] **Step 5: Check the sensors by hand:**
  - `-CatavBacklightProbe`-style probes are not needed. Instead run the Debug app with Music playing and check `AudioActivitySensor` once from a tiny `-CatavAudioProbe` flag in `AppDelegate`, which prints the classification five times, 2 s apart, and quits.
  - Record the output (with Music playing, and with a YouTube video in Safari) in the ledger.
- [ ] **Step 6: README** "Using it" (Battery, Music) and "Privacy, precisely" (audio: which apps play sound, never what).
- [ ] **Step 7: Commit:** "feat: battery (droops when low, perks up when plugged in) and music (bobs along to music apps and browsers, not videos or calls)"
