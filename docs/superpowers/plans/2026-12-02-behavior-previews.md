# Behavior previews: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** In Settings › Behavior, a ▶ beside each feature opens a stage in its section where a sandboxed live cat plays that feature's situational behaviors on demand, with the waits skipped.

**Architecture:**
- Modules declare `Preview`s in CatKit: a setup on top of the person's options, a timeline of scripted steps, a skip, and the targets the scene must reach.
- A `PreviewPlayer` drives its own `CatView` through one preview. The view gains:
  - a fixed seed;
  - per-step hooks;
  - an unrendered fast skip that also works on a live clock.
- Settings builds the ▶ and the stage from the catalog with no per-feature code; `catsnap` renders any preview with the same player.
- A catalog-wide contract test runs every preview and checks it reaches its targets.

**Tech stack:** Swift 6, AppKit + SwiftUI, XcodeGen, Swift Testing (`make test`).

**Spec:** `docs/superpowers/specs/2026-12-02-behavior-previews-design.md`

## Global constraints

- **The desktop cat is untouched.** A preview never changes its state, timers or cooldowns.
- **Nothing real reaches a preview:** no real key, pointer, date, idle, video, headphones or backlight report. Only scripted steps.
- **Nothing runs while no stage is open.**
- **Golden fixtures stay byte-identical.** `make test`, `make build` and `make bench` stay green.
- **No per-feature code in `SettingsView.swift`.** A module gets its ▶ by declaring `previews`.
- **The skip** is at most 15 simulated minutes (900 s).
- **Copy** is in the app's voice: short, plain, sentence case, `String(localized:)`. Use the exact titles and captions in the scene table (Tasks 3–4).
- **Never commit** `build/` output.
- **Commit messages** end with `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`.

## Review focus

1. **A stage stops cleanly.** Closing the stage, switching tabs, closing Settings, switching scenes or pressing ↻ many times leaves no running display link, purr or retained player. This is pinned by `playerIsReleasedWithItsView` (Task 2) and the CPU check in Task 5.
2. **An option changed mid-preview** applies at once without restarting, including one that removes what the scene shows (Garlands off while the garland plays). Pinned by `optionsChangeWithoutRestart` and `anOptionCanTakeAwayWhatTheSceneShows` (Task 2).
3. **Unusual personal timings** don't stall a scene: "Fall asleep after" at 15 minutes, Dozing at 90 minutes, a break every 90 minutes. Pinned by `scenesStageTheirOwnTimings` (Task 4).
4. **The person's own features don't leak in:** Routines, Sleep, or Christmas set to "Always" stay out of other features' previews. Pinned by `sandboxRunsOnlyThePreviewedFeature` (Task 2).
5. **A live preview reaches what the test checked**, even though a display's frame times vary. Pinned by the contract test at 30 and 60 fps with the fixed seed (Task 3).

---

### Task 1: The preview types, catalog checks and the view's skip

**Files:**
- Create: `CatKit/Behavior/Preview.swift`
- Modify:
  - `CatKit/Behavior/Module.swift` (the `previews` requirement)
  - `CatKit/Behavior/CatalogBuilder.swift` (problems)
  - `CatKit/View/CatView.swift`
- Test: `CatKitTests/PreviewTests.swift`

**Interfaces (produces):**
- **`Preview: Sendable, Identifiable`**, with fields:
  - `id: String` (unique within its module);
  - `title: String`;
  - `when: String`;
  - `setup: @Sendable (inout BrainConfig) -> Void`;
  - `skip: TimeInterval`;
  - `steps: [PreviewStep]`;
  - `length: TimeInterval`;
  - `shows: [PreviewTarget]`.

  Initializer: `init(id:title:when:setup: = { _ in }, skip: = 0, steps: = [], length:, shows:)`.

  Times are scene seconds: the scene starts at 0, the stage shows it from `skip` to `skip + length`, and then the cat carries on.
- **`PreviewStep: Sendable`** has `at: TimeInterval` and `event: Event`, where `enum Event { case stimulus(any Stimulus), key(KeyEvent), pointer(CGPoint?) }`. Builders:
  - `static func send(_: any Stimulus, at:) -> PreviewStep`
  - `static func play(_: Activity, at:) -> PreviewStep`: sends `ActivityRequested`.
  - `static func key(_: KeyCode, _ characters: String = "", at:) -> [PreviewStep]`: a down event, then an up event 0.07 s later.
  - `static func type(_ text: String, from:, every:) -> [PreviewStep]`: uses `DemoKeys.code(for:)` and skips unknown characters.
  - `static func strokes(from:, to:) -> [PreviewStep]`: the pointer alternates between canvas x 86 and 114 at y 52 every 0.14 s, then a `nil` pointer at `to`.
- **`PreviewTarget: Sendable, CustomStringConvertible`** has `description` and `isMet: @Sendable (BrainOutput) -> Bool`. Factories:
  - `.mode(Mode)`
  - `.activity(Activity)`: `startedActivity == a`
  - `.gesture(Gesture)`: `gestures.contains`
  - `.prop(PropID, fill: ClosedRange<Double> = 0...1)`
  - `.inZone`
- **`BehaviorModule.previews: [Preview]`**: a protocol requirement, default `[]` in the extension.
- **`CatView`** gains:
  - `init(…, seed: UInt64? = nil)`: nil keeps today's behavior (42 on a manual clock, random on a live one).
  - `public var currentTime: TimeInterval`: the view's `now`.
  - `public var beforeStep: ((TimeInterval) -> Void)?` and `public var onFrame: ((TimeInterval, BrainOutput) -> Void)?`, called on every step.
  - `public func skip(_ seconds: TimeInterval)`. It steps the cat at 10 fps (dt 0.1) and calls `beforeStep` and `onFrame` on every step. It applies the pose to the renderer only on the last step. On a live clock it then adds `seconds` to a time offset, so `now == CACurrentMediaTime() + offset`. `frameTick` steps to `now`.

- [ ] **Step 1: Write the failing tests** in `PreviewTests.swift` (`@MainActor @Suite`). Use a manual `CatView(geometry: .make(.ansi), theme: .ink, config:, clock: .manual)`.
  - `skipAdvancesTheBrainBySeconds`:
    - Config `sleepDelay = 20`, `t0 = view.currentTime`, then `view.skip(30)`.
    - `#expect(abs(view.currentTime - t0 - 30) < 1e-6)` and `#expect(view.mode == .asleep)`.
  - `liveSkipContinuesFromTheSkippedTime`:
    - A `.live` view (no window, so no display link), then `skip(10)`.
    - `#expect(abs(view.currentTime - (CACurrentMediaTime() + 10)) < 0.5)`.
  - `hooksSeeEveryStep`: count `beforeStep` and `onFrame` over `advance(by: 1, fps: 30)` and then `skip(2)`. Expect 50 for each (±1 for floating-point remainders), and the two counts equal.
  - `aFixedSeedPlaysTheSame`:
    - Two `.live` views with `seed: 7` and Idle life on.
    - Skip each by 600, collecting `onFrame`'s `startedActivity` names.
    - The sequences are equal and not empty.
  - `previewProblemsAreCaught`: `CatalogBuilder.problems([TestPreviewModule(previews: …)])` contains:
    - `"duplicate preview x"` for two previews with id "x";
    - `"preview x: skip over 15 minutes"` for skip 901;
    - `"preview x: no length"` for length 0;
    - `"preview x: shows nothing"` for empty `shows`.

    The standard catalog has none of these. `TestPreviewModule` is a test-file `BehaviorModule` with id `"previewTest"` that registers nothing.
  - `stimuliCarryNoText` (existing, `StimulusTests`): unchanged. Previews add no stimulus type.
- [ ] **Step 2: Run** `make test`. Expected: the build fails (`skip`, `seed`, `Preview` missing).
- [ ] **Step 3: Implement** the interfaces above.
  - The problems go in `CatalogBuilder`'s module check, after the existing ones, with the exact strings above. "Duplicate" is checked per module.
  - `skip` on a manual clock moves `manualTime`.
- [ ] **Step 4: Run** `make test`. Expected: all pass; golden fixtures unchanged (`git status CatKitTests/BehaviorGolden` clean).
- [ ] **Step 5: Commit:** "feat: previews — the Preview type, catalog checks, and a view that can skip ahead (fixed seed, step hooks)"

### Task 2: The player, the sandbox config, and catsnap

**Files:**
- Create: `CatKit/Behavior/PreviewPlayer.swift`
- Modify: `catsnap/main.swift`
- Test: `CatKitTests/PreviewTests.swift`

**Interfaces:**
- **Consumes:** Task 1's types and `CatView` API.
- **Produces:** `@MainActor public final class PreviewPlayer`, with:
  - `static let seed: UInt64 = 7`
  - `let preview: Preview` and `let view: CatView`
  - `private(set) var reached: Int`: how many of `preview.shows` have been met, in order. A later target may be met on the same frame as the one before it.
  - `var isDone: Bool`: `reached == preview.shows.count`.
  - `var sceneTime: TimeInterval`: `view.currentTime - start`.
  - `init(_ preview: Preview, of module: ModuleID, options: ModuleSettings, theme: CatTheme, geometry: KeyboardGeometry, clock: CatClock, catalog: BehaviorCatalog = .standard)`. It makes the view with `seed: Self.seed` and the sandbox config, sets `tracksPointer = false` and `demoText = nil`, and installs the hooks with `[weak self]`.
  - `func start()`: runs `view.skip(preview.skip)`. Call it once, before showing the view.
  - `func setOptions(_ options: ModuleSettings)`: sets `view.config` to the sandbox config again. No restart.
  - `static func config(for preview: Preview, of module: ModuleID, options: ModuleSettings, catalog: BehaviorCatalog = .standard) -> BrainConfig`. It starts from `options`, turns off every switchable module in `catalog.modules` except `module`, turns `module` on, then applies `preview.setup`.
  - **The steps:** `beforeStep(t)` fires every step with `at <= t - start` that hasn't fired yet, in order.
    - `.stimulus` → `view.receive`.
    - `.key` → `view.handle`, plus `view.receive(ActivityReport(sinceAnyInput: 0, sinceKeyboard: 0))`, as demo typing does.
    - `.pointer` → `view.pointer(canvas:)`.
  - **The targets:** `onFrame` advances `reached` while `shows[reached].isMet(output)`.

- [ ] **Step 1: Write the failing tests.** Each test builds its own `Preview` value and passes it with a standard module's id. A preview doesn't have to be in that module's `previews` list to be played.
  - `sandboxRunsOnlyThePreviewedFeature`:
    - Person options: Christmas on with `when = 2`; Routines `often = 2`; Sleep on.
    - `config(for:of: .routines, …)`: Routines is on and its `often` is still 2; Sleep, Christmas and every other switchable module are off.
  - `sceneSetupGoesOnTopOfTheOptions`: a preview whose setup sets `sleepDelay = 30`, with person `sleepDelay = 900`, gives 30.
  - `playerFiresStepsAtTheirTimes`:
    - The preview has `steps: [.send(NapRequested(), at: 2)]`, `length: 5`, `shows: [.mode(.asleep)]`, and its module is Sleep.
    - On a manual clock, after `start()`, it's not asleep at scene time 1.9 and is asleep by 2.5.
    - `reached == 1`.
  - `targetsAreMetInOrder`:
    - Sleep preview with `steps: [.send(NapRequested(), at: 2)] + .key(.j, "j", at: 4)` and `shows: [.mode(.asleep), .mode(.idle)]`.
    - The cat is idle first, so `reached` stays 0 until scene time 2. The key at 4 wakes it, and `reached == 2` by 5.
  - `optionsChangeWithoutRestart`:
    - A garland preview stand-in: NewYear, a `LocalTime` of Dec 28 at 0.1, `shows: [.prop(.garland)]`.
    - After 3 s, `setOptions` with `NewYearModule.colors = 1`.
    - `sceneTime` keeps running (it doesn't drop back), `reached` is unchanged, and `view.config.modules[NewYearModule.colors] == 1`.
  - `anOptionCanTakeAwayWhatTheSceneShows`: the same preview, with `setOptions(garlands = false)`. Within 2 s the `garland` prop is absent from `onFrame` outputs; no crash.
  - `playerIsReleasedWithItsView`:
    - Inside a `do {}` scope, make a player on a manual clock, `start()`, and advance 1 s.
    - Keep `weak var p`, `weak var v`. After the scope, both are nil.
  - `previewLeavesTheRealCatAlone`:
    - A separate "real" manual `CatView` with default config.
    - Run a Routines preview that plays `.eatMeal` (a test preview) for 31 s.
    - The real brain's routine fact `last` is empty, and its mode is unchanged by the preview.
- [ ] **Step 2: Run** `make test`. Expected: the build fails (`PreviewPlayer` missing).
- [ ] **Step 3: Implement `PreviewPlayer`** as specified.
- [ ] **Step 4: Run** `make test`. Expected: all pass.
- [ ] **Step 5: catsnap.** `catsnap --scenario preview:<module>.<id>` (e.g. `preview:routines.eat`):
  - Finds the module in `BehaviorCatalog.standard.modules` and the preview by id.
  - Builds a `PreviewPlayer` on a `.manual` clock with the default `ModuleSettings` and `--theme`, then `start()`.
  - Captures 12 frames evenly over `length`, labelled with scene time and mode, through the existing PNG and sheet writers.
  - Prints `Unknown preview` and exits 2 when there's no match.
- [ ] **Step 6: Run** `make build` and `make snap SCENARIO=preview:test.none`. Expected: the build succeeds; the snap exits 2 with `Unknown preview`.
- [ ] **Step 7: Commit:** "feat: previews — the player (sandboxed config, scripted steps, targets in order) and catsnap preview:<module>.<id>"

### Task 3: Previews for Sleep, Routines, Idle life, Petting and Reactions, and the contract test

**Files:**
- Create one `<Module>Previews.swift` per module, each an extension with `public var previews: [Preview]`:
  - `CatKit/Modules/Sleep/SleepPreviews.swift`
  - `CatKit/Modules/Routines/RoutinesPreviews.swift`
  - `CatKit/Modules/IdleLife/IdleLifePreviews.swift`
  - `CatKit/Modules/Petting/PettingPreviews.swift`
  - `CatKit/Modules/Reactions/ReactionsPreviews.swift`
- Test: `CatKitTests/PreviewContractTests.swift`

**The scenes.** The ids, titles and captions are exact. Timings are starting points: tune them until the contract test passes and the catsnap frames read well, and record any change in the ledger.

**Sleep.** Both scenes use `setup` `sleepDelay = 30`.

| id | Title | Caption | Staging | Skip / length | Shows |
|---|---|---|---|---|---|
| `fallAsleep` | Falls asleep | When you've been away for the "Fall asleep after" time. | no steps | 12 / 25 | `.mode(.drowsy)`, `.mode(.asleep)` |
| `wake` | Wakes with a start | When you type while it's asleep. | `key(.j, "j", at: 34)` | 31 / 6 | `.mode(.asleep)`, `.gesture(.startle)` |

**Routines.** Every scene has the caption "Now and then while you're away, between naps."

| id | Title | Staging | Skip / length | Shows |
|---|---|---|---|---|
| `eat` | Eats | `play(.eatMeal, at: 0.5)` | 0 / 31 | `.activity(.eatMeal)`, `.prop(.foodBowl)` |
| `wash` | Washes | `play(.wash, at: 0.5)` | 0 / 25 | `.activity(.wash)` |
| `litter` | Litter box | `play(.litterTrip, at: 0.5)` | 0 / 17 | `.activity(.litterTrip)`, `.prop(.litterPuffs)` |

**Idle life.** One scene per activity, in this order:

| id | Title |
|---|---|
| `stretch` | Stretch |
| `yawn` | Yawn |
| `groom` | Groom |
| `slowBlink` | Slow blink |
| `lookAround` | Look around |
| `earTwitch` | Ear twitch |
| `tailCurl` | Tail curl |
| `sitShift` | Shifts position |

- **Caption** for all: "Now and then when you're not typing."
- **Staging:** `play(a, at: 0.5)`. Skip 0, length `a.duration + 1`.
- **Shows:** `.activity(a)`.

**Petting.**

| id | Title | Caption | Staging | Skip / length | Shows |
|---|---|---|---|---|---|
| `stroke` | Being stroked | Move the pointer back and forth over its head. | `strokes(from: 1, to: 7)` | 0 / 9 | `.mode(.petting)` |

**Reactions.**

| id | Title | Caption | Staging | Skip / length | Shows |
|---|---|---|---|---|---|
| `zone` | In the zone | When you type fast and steady, its ears go forward. | `type(pangram ×4, from: 0.5, every: 0.11)` | 0 / 12 | `.inZone` |
| `deleteSpree` | Delete spree | After a run of deletes, its ears go flat. | six `key(.delete, "\u{7f}", at: 0.5 + 0.22·i)` | 0 / 4 | `.gesture(.earsFlat)` |
| `enterTap` | Nod at Return | When you press Return. | `type("ok", from: 0.5, every: 0.18)` + `key(.return, "\r", at: 1.0)` | 0 / 3 | `.gesture(.enterTap)` |

The pangram is "the quick brown fox jumps over the lazy dog ".

- [ ] **Step 1: Write the failing tests** in `PreviewContractTests.swift` (`@MainActor`):
  - `theScenesEachFeatureOffers`: an expected `[ModuleID: [String]]` of the ids above for these five modules, equal to each module's `previews.map(\.id)`.
  - `everyPreviewShowsWhatItPromises(fps:)`, parameterized over `[30.0, 60.0]`. For every module in `BehaviorCatalog.standard.modules` and every preview:
    - Make a `PreviewPlayer` with default `ModuleSettings()`, `.manual`, `.ink` and `.make(.ansi)`, then `start()`.
    - `view.advance(by: preview.length, fps: fps)`.
    - `#expect(player.isDone, "\(module.id).\(preview.id) reached \(player.reached) of \(preview.shows)")`.
- [ ] **Step 2: Run** `make test`. Expected: `theScenesEachFeatureOffers` fails (empty lists). The contract test passes vacuously.
- [ ] **Step 3: Implement** the five previews files.
- [ ] **Step 4: Run** `make test`. Expected: all pass. A failing contract line names the scene and how far it got. Retune that scene's timing (and ledger it), not the target.
- [ ] **Step 5: Look.** Run `make snap SCENARIO=preview:<module>.<id>` for each new scene and read the sheet. The scene shows its subject inside the shown window, and the cat isn't mid-transition in the first frame. Adjust skips if not.
- [ ] **Step 6: Commit:** "feat: previews for sleep, routines, idle life, petting and reactions, held to a catalog-wide contract"

### Task 4: Previews for Dozing, Break reminders, Popcorn, Headphones, Keyboard backlight, Christmas and New Year

**Files:**
- Create a `<Module>Previews.swift` in each module's folder:
  - `CatKit/Modules/Dozing/`
  - `CatKit/Modules/BreakReminders/`
  - `CatKit/Modules/Popcorn/`
  - `CatKit/Modules/Headphones/`
  - `CatKit/Modules/Backlight/`
  - `CatKit/Modules/Christmas/`
  - `CatKit/Modules/NewYear/`
- Test: `CatKitTests/PreviewContractTests.swift`

**The scenes.** The rules from Task 3 apply. In the staging columns:
- `LT(m, d, s)` = `.send(LocalTime(month: m, day: d, secondsIntoDay: s, southern: false), at: 0.1)`;
- the pangram is "the quick brown fox jumps over the lazy dog ".

**Dozing.** Both scenes use `setup` `DozingModule.after = 60`.

| id | Title | Caption | Staging | Skip / length | Shows |
|---|---|---|---|---|---|
| `nodOff` | Nods off at the keys | After a long stretch of typing. | `type(pangram ×9, from: 1, every: 0.25)` | 56 / 14 | `.mode(.dozingAtKeys)` |
| `caught` | Caught napping | When you stop typing while it dozes. | the pangram ×7, so typing stops near 64 s | 56 / 14 | `.mode(.dozingAtKeys)`, `.gesture(.caughtNapping)` |

**Break reminders.**

| id | Title | Caption | Setup | Staging | Skip / length | Shows |
|---|---|---|---|---|---|---|
| `nudge` | The nudge | After the "Every" time of typing without a break. | `modules[BreakRemindersModule.every] = 4` | `type("keep going ", from: 0.5, every: 0.3)` twice | 0 / 10 | `.mode(.breakNudge)` |

**Popcorn.** Both scenes are staged by `send(VideoPlayingChanged(on: true), at: 0.5)`, with skip 0 and length 12.

| id | Title | Caption | Setup | Shows |
|---|---|---|---|---|
| `popcorn` | Popcorn | While a video plays. | `snack = 1` | `.mode(.watchingVideo)`, `.prop(.popcornBucket)` |
| `tea` | Winter tea | While a video plays, in winter. | `snack = 2` | `.mode(.watchingVideo)`, `.prop(.teaMug)` |

Tea is reached by forcing Snack to Tea, with no December date: same result, one step fewer.

**Headphones.**

| id | Title | Caption | Staging | Skip / length | Shows |
|---|---|---|---|---|---|
| `putOn` | Puts them on | When you wear headphones. | `send(HeadphonesChanged(on: true), at: 0.8)`, `send(HeadphonesChanged(on: false), at: 6)` | 0 / 8 | `.gesture(.putOnHeadphones)`, `.prop(.headphones)` |

**Keyboard backlight.**

| id | Title | Caption | Skip / length | Shows |
|---|---|---|---|---|
| `glow` | The glow | With Sync it follows your Mac's keyboard; with Custom it stays at your level. | 0 / 8 | `.prop(.keyboardBacklight)` |

- **Setup:** if `mode == 1` (Off), set `mode = 2` and `brightness = 1`. Off previews at full.
- **Deviation from the spec:** the caption is static, so it doesn't say the backlight is off. The spec's §5 asks for that; record it in the ledger as a ruling.
- **Staging:**
  - `send(KeyboardBacklightChanged(level: 0.15 + 0.85·i/7), at: 0.3 + 0.5·i)` for i in 0…7. Custom ignores these levels; Sync follows them.
  - `type("glow", from: 1.5, every: 0.3)`.

**Christmas.**

| id | Title | Caption | Setup | Staging | Skip / length | Shows |
|---|---|---|---|---|---|---|
| `hatAndSnow` | Hat and snow | Around Christmas, or as you set in "When". | — | `LT(12, 24, 43200)` | 0 / 8 | `.prop(.santaHat)`, `.prop(.fallingSnow)` |
| `shake` | Snow shake | Snow settles on its ears while it sits still; then it shakes it off. | `when = 2`, `snow = true` | no steps | 590 / 15 | `.prop(.settledSnow, fill: 0.9...1)`, `.prop(.settledSnow, fill: 0...0.1)` |

**New Year.**

| id | Title | Caption | Staging | Skip / length | Shows |
|---|---|---|---|---|---|
| `garland` | Garland and scarf | Around New Year, or as you set in "When". | `LT(12, 28, 43200)` | 0 / 10 | `.prop(.garland)` |
| `fireworks` | Fireworks | On the evening of December 31. | `LT(12, 31, 86400 + b.time - 1.4)` at 0.1, where `b = FireworksSchedule.night(seed: 1231).first { $0.time > -14400 }!` (as catsnap's `newYearFireworks`) | 0 / 6 | `.prop(.fireworks)` |
| `midnight` | Midnight | The last seconds of the year: a countdown, then the finale. | `LT(12, 31, 86400 - 14)` | 0 / 25 | `.prop(.countdown)`, `.mode(.newYearsEve)`, `.prop(.sparkler)` |

- [ ] **Step 1: Write the failing tests:**
  - Extend `theScenesEachFeatureOffers` with these seven modules' ids.
  - `everyFeatureInSettingsHasAPreview`: every module in `BehaviorCatalog.standard.settingsOrder` has a non-empty `previews`.
  - `scenesStageTheirOwnTimings` (Review Focus 3):
    - Person options: `sleepDelay = 900`, `DozingModule.after = 5400`, `BreakRemindersModule.every = 5400`.
    - Every preview of Sleep, Dozing and Break reminders still `isDone` at 60 fps.
- [ ] **Step 2: Run** `make test`. Expected: those tests fail.
- [ ] **Step 3: Implement** the seven previews files.
- [ ] **Step 4: Run** `make test`. Expected: all pass, including the contract at 30 and 60 fps. Note the suite's run time in the ledger; the contract test should add no more than about 15 s.
- [ ] **Step 5: Look** at each new scene with `make snap SCENARIO=preview:<module>.<id>`, as in Task 3.
- [ ] **Step 6: Commit:** "feat: previews for dozing, break reminders, popcorn, headphones, the backlight, Christmas and New Year — every feature in Settings has one"

### Task 5: Settings: the ▶, the stage, the purr; snapshot and docs

**Files:**
- Create: `Catav/UI/Settings/BehaviorPreviewStage.swift`
- Modify:
  - `Catav/UI/Settings/SettingsView.swift` (`BehaviorSettings`)
  - `Catav/Debug/UISnapshot.swift`
  - `README.md`

**Interfaces:**
- **Consumes:** `PreviewPlayer` (Task 2) and `BehaviorModule.previews`.
- **`BehaviorSettings`:**
  - Gains `init(settings:height:previewing: ModuleID? = nil)`, which seeds `@State private var previewing: ModuleID?`.
  - **Title row:**
    - Built as `LabeledContent { HStack(spacing: 10) { ▶ ; Toggle(module.title, isOn:).labelsHidden().toggleStyle(.switch) } } label: { Text(title); Text(summary) }`.
    - The ▶ is shown only when `!module.previews.isEmpty`: `Button` with `Image(systemName: previewing == module.id ? "stop.circle" : "play.circle")`, `.buttonStyle(.borderless)`, `.help("Preview")` and `.accessibilityLabel("Preview \(module.title)")`.
    - It toggles `previewing` between `module.id` and nil.
  - **The stage:** when `previewing == module.id`, `BehaviorPreviewStage(module:settings:onClose:)` is the section's next row, before the options.
  - **Scrolling:** wrap the form in a `ScrollViewReader` and scroll to the stage's id when it opens.
  - **Closing:** `.onDisappear { previewing = nil }` on the form, so leaving the tab or closing Settings closes the stage.
- **`BehaviorPreviewStage: View`** (`module: any BehaviorModule`, `settings: AppSettings`, `onClose: () -> Void`):
  - **State:** `@State scene: String` (the first preview's id) and `@State run = 0`.
  - **Body**, in order:
    - `PreviewStage { PreviewCatView(…) }` at 320 × 275, with `.id("\(scene)-\(run)")` so a scene change or ↻ makes a new player.
    - Below it, an HStack: the scene picker (`.segmented` for up to 4 previews, `.menu` for more), a Spacer, ↻ (`arrow.counterclockwise`, "Replay"), and ✕ (`xmark`, "Close preview").
    - The preview's `when` caption in `.caption`, `.secondary`.
- **`PreviewCatView: NSViewRepresentable`:**
  - **`makeNSView`:**
    - Builds `PreviewPlayer(preview, of: module.id, options: settings.modules, theme: settings.theme, geometry: .make(LayoutLabels.physicalLayout()), clock: .live)`.
    - Sets `view.labels` the way `CatPreview` does and calls `start()`.
    - Keeps the player in the Coordinator.
  - **`updateNSView`:** if `settings.modules` differs from the last applied value, `player.setOptions(settings.modules)`; if the theme differs, set `view.theme`.
  - **Purr:**
    - When `module.id == .petting`, the Coordinator owns a `PurrSynth`.
    - `view.onPurrChanged` starts it at `Float(settings.modules[PettingModule.purrVolume])` when `settings.modules[PettingModule.purr]` is on, and stops it otherwise.
    - `dismantleNSView` stops the purr and drops the player.

- [ ] **Step 1: Build the UI** as specified (no unit-test target for the app; CatKit's tests cover the player).
- [ ] **Step 2: Run** `make build` and `make test`. Expected: both pass.
- [ ] **Step 3: Snapshot:**
  - In `UISnapshot`, add `settings-behavior-preview`: `BehaviorSettings(settings:, height: 900, previewing: .routines)` at 560 × 900.
  - Run `-CatavSnapshotUI` (as the README describes) and read the light and dark `settings-behavior-full`, `settings-behavior` and `settings-behavior-preview` PNGs.
  - Expected:
    - a ▶ on every feature's title row, before its switch;
    - the switches still right-aligned;
    - the stage between Routines' title and its options, with the scene picker, ↻ and ✕.
- [ ] **Step 4: Run it (Review Focus 1).** `make install`, open Settings › Behavior and check:
  - Every ▶ opens and plays its first scene; changing the scene plays it.
  - Changing New Year › Colors recolors the running garland without a restart.
  - Petting purrs at the set volume when Purr is on.
  - ✕, ▶ again, switching tabs and closing Settings all stop it.
  - Afterwards, `ps -o %cpu= -p $(pgrep -x Catav)` sampled over 10 s matches the level from before the stage opened, and the desktop cat behaves as before.

  Note the results in the ledger.
- [ ] **Step 5: README:**
  - Under "Using it": "**Previews:** in Settings › Behavior, ▶ beside a feature plays what it does — a meal, nodding off at the keys, midnight on New Year's Eve — in a small cat of your own, without waiting for the moment."
  - Under "Adding a behavior": "Declare `previews` on the module (a setup, scripted steps, a skip and what the scene shows); Settings adds its ▶, `catsnap preview:<module>.<id>` renders it, and the contract test holds it to what it shows."
- [ ] **Step 6: Commit:** "feat: behavior previews in Settings — ▶ on every feature, a live stage in its section, options apply at once"
