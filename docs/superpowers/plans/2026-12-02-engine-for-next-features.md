# Engine for the next features: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Give every module the general capabilities the next features need (design §2), each tested on its own, before any feature uses them.

**Architecture:** Small, additive changes to the prop protocol, the renderer, brain facts and settings. No behavior changes: golden fixtures stay byte-identical.

**Tech stack:** Swift 6, Core Animation, Swift Testing, XcodeGen (`make test`).

**Spec:** `docs/superpowers/specs/2026-12-02-next-features-design.md` §2 (and the seasons design §6).

## Global constraints

- **Golden fixtures** (`CatKitTests/BehaviorGolden/Fixtures`) unchanged: `git status --short CatKitTests/BehaviorGolden/Fixtures` is empty after every task.
- **Privacy:** no typed text anywhere.
- **Never commit the New Year draft** (`CatKit/Render/NewYearSpike.swift` and the two `// SPIKE` lines in `CatRenderer.init`): stage files by name.
- **Commit messages** end with `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`.

## Review focus

1. **A keyboard layout change while a prop shows:** the prop is redrawn for the new outline, with no stale layers left behind.
2. **The theme scarf and the holiday scarf:** never both visible, and never neither once the neck prop has left.
3. **A real key press on a lit key:** the press shows, and the lit color returns after it.
4. **A wake call while Nap Now is in force:** the cat stays asleep.
5. **Duck back at 0:** no mask left on, and the head is drawn exactly as before.

---

### Task 1: Props see the keyboard; a prop's look can vary

**Files:**
- `CatKit/Behavior/Props.swift`
- `CatKit/Animation/Layers/PropsLayer.swift`
- `CatKit/Behavior/CatBrain.swift`
- `CatKit/Render/CatRenderer.swift`
- every `makeDrawing` (Popcorn, Tea, Headphones, Christmas ×3)
- the test props in `CatKitTests`

**Interfaces:**
- Produces:
  - `public struct PropScene { layout: CatLayout; geometry: KeyboardGeometry; keyboard: CGRect; func keyRect(_ code: KeyCode) -> CGRect? }`
  - `Prop.makeDrawing(_ scene: PropScene)`
  - `Prop.variant(_ facts: BrainFacts, at t: TimeInterval) -> Int` (default 0)
  - `PropState.variant`
  - `PropPose.variant` (default 0)

- [ ] **Write the failing tests** in `PropsTests`:
  - `drawingsSeeTheKeyboard`: a test prop's drawing stores `scene.keyboard`. It equals `layout.keyboardBase(.make(.ansi))`. After `r.setGeometry(.make(.iso))` and one more `apply`, the drawing is a new object, its keyboard equals the ISO base, and the old drawing's layers have no superlayer.
  - `variantReachesTheDrawing`: a prop whose variant is 7 gives `PropPose.variant == 7` in the frame (TestCat).
- [ ] **Run:** `make test`. Expected: build fails (no `PropScene`).
- [ ] **Implement:**
  - `keyRect` uses `geometry.cap(for:)` and `layout.canvasRect(keyRect:geometry:)`.
  - The brain reports `variant` beside `fill`.
  - `PropsLayer` carries it, including on leaving poses (the last variant seen).
  - The renderer's `setGeometry` removes every prop part's layer and empties `propDrawings`.
- [ ] **Run:** `make test`. Expected: all pass, fixtures unchanged.
- [ ] **Commit:** "feat: prop drawings see the keyboard, and a prop's look can vary"

### Task 2: A neck anchor that stands in for the theme's scarf or bow tie

**Files:**
- `CatKit/Behavior/Props.swift`
- `CatKit/Render/CatRenderer.swift`

**Interfaces:**
- Produces:
  - `PropAnchor.neck`, drawn in `bodyGroup` just above `accessories.neck`.
  - `CatRenderer.themeNeckShown: Bool` (internal, for tests).

- [ ] **Write the failing test** `neckPartStandsInForTheThemeAccessory`, using a theme with `.scarf`:
  - With a test prop's `.neck` part shown, `themeNeckShown == false`.
  - Once it has left (apply a pose without it), `themeNeckShown == true`.
- [ ] **Run:** `make test`. Expected: build fails (no `.neck`).
- [ ] **Implement:**
  - In `applyProps`, after applying: `accessories.neck.isHidden` = whether any drawn prop in this frame has a `.neck` part.
  - `retheme` keeps the rule.
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Commit:** "feat: props can wear something at the neck in place of the theme's scarf or bow tie"

### Task 3: Props can light the keyboard

**Files:**
- `CatKit/Behavior/Props.swift` (`KeyboardLighting`)
- `CatKit/Render/PropLayers.swift` (the `PropDrawing` protocol)
- `CatKit/Render/KeyboardLayers.swift`
- `CatKit/Render/CatRenderer.swift`

**Interfaces:**
- Produces:
  - `public struct KeyboardLighting: Equatable { var backlight: CGFloat; var keys: [KeyCode: RGBA] }`
  - `PropDrawing.lighting: KeyboardLighting?`, a get-only property, default nil, updated in `apply`.
  - `KeyboardLayers.backlight: CGFloat` and `lit: [KeyCode: RGBA]`, read-only.

- [ ] **Write the failing tests:**
  - `lightingPropLightsTheKeyboard`: a test drawing returns `backlight 0.8, keys [.one: gold]`. After `apply`, `r.keyboardBacklight == 0.8` and `r.litKeys == [.one: gold]`. After a pose without the prop: `0` and `[:]`.
  - `aPressOnALitKeyShowsThenTheLightReturns`: lit `.one`. `setKey(.one, down: true)` gives the key's fill `keyDown`. Then `down: false` gives the fill gold again.
- [ ] **Run:** `make test`. Expected: build fails.
- [ ] **Implement:**
  - The renderer merges the lighting of the props in this frame: the max backlight, and keys merged (later props win).
  - `KeyboardLayers.setLighting(backlight:keys:)`, guarded to touch layers only on change. It draws:
    - Legends mixed toward `RGBA(0xF3F7FF)` by `level`, with a label shadow in that color (opacity `0.75·level`, radius 1.2).
    - An `underglow` layer under the keycaps: the key rects outset by 0.7, rounded 1.2, filled with the same color at alpha `0.3·level`.
    - A lit key: fill = its color, stroke = its color, label `RGBA(0x2B2210)`, shadow its color at 0.8.
  - A pressed key's own look wins while it's down.
  - Backlight level → glow uses `pow(level, 0.6)`; this curve lives in the backlight module, not here (the renderer draws what it is given).
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Look:** `catsnap` a test of the backlight at 0.3 and 1 and a lit key. Check legends, glow and gaps on the dark and light keyboards.
- [ ] **Commit:** "feat: props can light the keyboard — a backlight and keys lit in a color"

### Task 4: Wake calls

**Files:**
- `CatKit/Behavior/Modes/BrainFacts.swift`
- `CatKit/Modules/Sleep/SleepConditions.swift`
- `CatKit/Modules/Sleep/AsleepMode.swift`

**Interfaces:**
- Produces:
  - `BrainFacts.wakeCalls: Set<ModuleID>`
  - `StaysAsleep: Condition` (`napAt != nil || (SleepDue && wakeCalls.isEmpty)`), replacing `SleepDue` in asleep's `from: [.asleep]` entry.

- [ ] **Write the failing tests** in `SleepTests`:
  - `aWakeCallLetsAModuleTakeTheCat`: a test module has a projection that adds `"tester"` from t=30, and a mode `.up` (parent `.awake`) entered when the call is present, at `.rest + 30`. With `sleepDelay 12`, the cat is asleep at 25 and in `.up` at 31.
  - `napNowIgnoresWakeCalls`: the same, with a nap at 20. Still asleep at 31.
- [ ] **Run:** `make test`. Expected: build fails (no `wakeCalls`).
- [ ] **Implement** as in the Interfaces. Doc comment: a wake call doesn't pick a mode; it lets the caller's own mode, above `.rest`, take over from sleep.
- [ ] **Run:** `make test`. Expected: all pass, fixtures unchanged.
- [ ] **Commit:** "feat: wake calls — a module can wake a sleeping cat for something of its own, never against Nap Now"

### Task 5: Ducking behind the keyboard

**Files:**
- `CatKit/Animation/Pose.swift`
- `CatKit/Animation/Clips.swift` (`PoseChannel.duck`)
- `CatKit/Render/CatRenderer.swift`

**Interfaces:**
- Produces:
  - `Pose.duck: CGFloat`, a scalar channel.
  - `PoseChannel.duck`.
  - `CatRenderer.duckDistance = 64`.

- [ ] **Write the failing tests:**
  - `duckHidesTheCatBehindTheKeyboard`: at `duck 1`, the head's position in root space is 64 lower than at 0, and the upper container has a mask whose path's maxY is the keyboard's top edge + 1.5. At `duck 0`, there's no mask and the head is in the same spot as a fresh renderer's.
  - `duckIsAClipChannel`: a clip key `[.duck: 1]` gives `pose.duck == 1` at that key (`ClipTests`).
- [ ] **Run:** `make test`. Expected: build fails.
- [ ] **Implement:**
  - Wrap `headGroup`, `armsGroup`, `propsPawL` and `propsPawR` in one `upper` container. It has an identity transform and the canvas frame, at their old place in the canvas order.
  - `drop = duck · 64` is added:
    - to the body's and tail's lift;
    - to the head's offset;
    - as a translation of the arms group and both paw prop containers;
    - to the shadow.
  - `upper.mask` is set while `duck > 0.001` (a rect from y −200 to the keyboard top + 1.5) and nil otherwise.
  - `anchorsDrawAtTheirDepth` still holds (it compares canvas children).
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Look:** catsnap a test clip ducking to 1 and back.
- [ ] **Commit:** "feat: the cat can duck behind the keyboard"

### Task 6: Options shown for one choice; the calendar keeps time between reports

**Files:**
- `CatKit/Behavior/ModuleSettings.swift`
- `Catav/UI/Settings/SettingsView.swift`
- `CatKit/Behavior/Senses/CalendarFact.swift`
- `CatKit/Behavior/Senses/LocalTime.swift` (the projection)

**Interfaces:**
- Produces:
  - `SettingSpec.Visibility`: `.always`, `.whenOn(String)`, `.whenEquals(String, Double)`.
  - `SettingSpec(..., shownWhen: SettingKey<Double>, equals: Double)`.
  - `ModuleSettings.shows(_ spec: SettingSpec) -> Bool`.
  - `CalendarDay.reportedAt: TimeInterval`.
  - `CalendarDay.secondsIntoDay(at t: TimeInterval) -> Double`.

- [ ] **Write the failing tests:**
  - `settingShownForOneChoice` (`ModuleSettingsTests`): shown only while the choice equals the value; the existing Bool `shownWhen` still works.
  - `calendarRunsBetweenReports` (`CalendarTests`): a report of 43200 s at t=10 reads 43200.4 at t=10.4.
- [ ] **Run:** `make test`. Expected: build fails.
- [ ] **Implement.** `BehaviorSettings.isShown` calls `ModuleSettings.shows`.
- [ ] **Run:** `make test` and `make build`. Expected: all pass, the app builds.
- [ ] **Commit:** "feat: options shown for one choice; the calendar keeps time between reports"

### Task 7: Docs

- [ ] **Update the README:** "Adding a behavior" lists what a module can use (props, see the keyboard, variants, anchors including neck, ear and onKeyboard, keyboard lighting, wake calls, duck, settings with `shownWhen`).
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Commit:** "docs: what a module can use"
