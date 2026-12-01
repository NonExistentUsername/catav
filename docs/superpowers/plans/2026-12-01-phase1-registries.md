# Phase 1: Vocabulary and Registries Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rename the behavior code to the agreed vocabulary, then turn clips, activities and gestures from `enum`s and `switch` statements into registered values, each in its own file. Add a small scenario test helper. The cat's behavior stays bit-for-bit unchanged.

**Architecture:**
- One `BehaviorCatalog` (the mode tree, the ordered activity list, and the clip library) replaces the injected `tree:`.
- `Activity` and `Gesture` are plain value types that carry their own data and clip.
- A `ClipSpec` lives next to whatever owns it.
- `TestCat` wraps the existing golden-master runner so behavior tests read like the domain.

**Tech Stack:** Swift 6 (strict concurrency), Swift Testing, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-behavior-architecture-proposal.md` (§10 phase 1, §12 details; decision D3 accepted)

## Global Constraints

- **Keep it simple** (user): plain values before protocols, one list per kind of thing, no new engines, no helpers nobody calls.
- **Golden fixtures must not change.** `CatKitTests/BehaviorGolden/Fixtures/*.trace.zlib` stay byte-identical, and `make golden-record` is never run in this plan. Every commit passes `make test`.
- **When finished, no `switch` or `case` pattern on `Mode`, `Activity`, `Gesture` or `ClipID` remains outside their own definition files.
- **Persisted settings keep their keys and property names** (`BrainConfig.reactionsEnabled`, `catav.reactionsEnabled`).
- Swift 6 strict concurrency; every new type is `Sendable`.
- **Tests and builds:** `make test` ends with `** TEST SUCCEEDED **`; `make build` and the catsnap scheme build. Local commits only, on branch `feature/phase1-registries`.

## Review Focus

1. **Activity pick order and weights.** The registered activity order and weights must reproduce today's random picks exactly. Pinned by `activitiesCarryTodaysData` (Task 2) and the golden cases `idleLong`, `bedtimeIdle` and `drowsyActions`.
2. **Mirroring randomness.** A random mirror choice is drawn only for `lookAround`, `earTwitch` and `sitShift`; any extra draw shifts every later blink. Pinned by `onlyTodaysClipsMirror` (Task 2) and the golden cases.
3. **Clearing activity clips when a mode is entered.** Clips started by an activity, plus `knead`, must still be cleared when typing, covering eyes, being dragged, falling asleep or a break nudge begins, now that `ClipID` no longer says "idle". Pinned by the golden case `interruptions` and `activityClipsClearOnModeEntry` (Task 2).
4. **A clip the catalog doesn't know.** A custom gesture or activity whose clip isn't registered must be reported by `BehaviorCatalog.problems(...)` and must not crash the animator. Pinned by `catalogProblemsDetectBrokenReferences` and `unknownClipIsIgnored` (Task 2).
5. **`Gesture` versus SwiftUI's `Gesture`.** The app imports both SwiftUI and CatKit; an unqualified `Gesture` there would be ambiguous. Pinned by `make build` in Task 1. Any app code that needs SwiftUI's type writes `SwiftUI.Gesture`.

---

## File structure

| File | Responsibility |
|---|---|
| `CatKit/Behavior/Modes/` (renamed from `States/`) | Mode tree, guards, strategies, one `*Mode.swift` per mode, plus the mode-owned clips (`settleToSleep`, `knead`, `bigStretch`) |
| `CatKit/Behavior/Activities/<Name>Activity.swift` (9) | One `Activity` value and its `ClipSpec` |
| `CatKit/Behavior/Gestures/<Name>Gesture.swift` (5) | One `Gesture` value and its `ClipSpec` |
| `CatKit/Behavior/Activity.swift`, `Gesture.swift`, `ActivityPicker.swift` | The value types, and the weighted picker (was `IdleScheduler`) |
| `CatKit/Animation/Clips.swift` | `Clip`, `ClipKey`, `ClipID`, `ClipSpec`, `ClipAnchors` and the shared stretch keys; no catalog `switch` |
| `CatKit/Behavior/BehaviorCatalog.swift`, `StandardCatalog.swift` | The catalog type (validation, lookups), and `.standard` |
| `CatKitTests/Support/TestCat.swift` | The scenario test helper |

---

### Task 1: Vocabulary (rename only)

**Files:** every file under `CatKit/`, `Catav/`, `catsnap/` and `CatKitTests/` that uses the names below (not `docs/`, not fixtures); `git mv CatKit/Behavior/States CatKit/Behavior/Modes`; `git mv` each `*State.swift` to `*Mode.swift`; `git mv CatKitTests/StateTreeTests.swift CatKitTests/ModeTreeTests.swift`.

**Interfaces:**
- **Produces the renames below,** which Tasks 2 and 3 use. Identifiers containing the old word change with it (for example `moodChanged` → `modeChanged`, `moodSince` → `modeSince`, `frameRateMood` → `frameRateMode`, `pendingReactions` → `pendingGestures`, `forced` keeps its name).
- **`tree:` parameters stay** until Task 2.

| Old | New |
|---|---|
| `CatMood` | `Mode` |
| `StateSpec` | `ModeSpec` |
| `ResolvedState` | `ResolvedMode` |
| `CatBehaviorTree` | `ModeTree` |
| `mood` (`BrainOutput`, `CatBrain`, `CatView`) | `mode` |
| `AppModel.catMood` | `catMode` |
| `Reaction` | `Gesture` |
| `BrainOutput.reactions` | `gestures` |
| `BrainEffect.reactFirst` | `gestureFirst` |
| `IdleAction` | `Activity` (still an enum here) |
| `BrainOutput.startedAction` | `startedActivity` |
| `IdleScheduler` | `ActivityPicker` |
| `IdleClock`, `BrainFacts.idle` | `ActivityClock`, `facts.activity` |
| `IdleActionStrategy`, `SpontaneousIdleActions`, `HoldOffIdleActions`, `PausedIdleActions` | `ActivityStrategy`, `SpontaneousActivities`, `HoldOffActivities`, `PausedActivities` |
| `ModeSpec.idleActions`, `ResolvedMode.idleActions` | `activities` |
| `CatView.play(_ action:)` | `play(_ activity:)` |

- [ ] **Step 1: Rename.**
  - **Code and comments:** apply the table to code, and to comments where the old word names the type ("mood" → "mode" in doc comments). User-facing strings are unchanged.
  - **Golden runner:** in `GoldenScenarios.swift`, the trace still writes `String(describing: out.mode)`, `out.startedActivity?.rawValue` and `String(describing:)` of each gesture, so tokens are unchanged.
- [ ] **Step 2: Run the tests and builds.**
  - Run `make test && make build && xcodebuild -project Catav.xcodeproj -scheme catsnap -configuration Debug build -quiet`. Expected: `** TEST SUCCEEDED **` with 161 tests, then `** BUILD SUCCEEDED **`, and no catsnap errors.
  - Run `git status --short CatKitTests/BehaviorGolden/Fixtures`. Expected: no output.
- [ ] **Step 3: Leftover check.**

  Run `grep -rnwE "CatMood|StateSpec|ResolvedState|CatBehaviorTree|IdleAction|IdleScheduler|IdleClock|Reaction|reactions|startedAction|catMood" CatKit Catav catsnap CatKitTests README.md | grep -v "reactionsEnabled"`.

  Expected: no output.

  Then run `grep -rnE "\.mood\b|\bmood:" CatKit Catav catsnap CatKitTests`.

  Expected: no output.
- [ ] **Step 4: Commit.**

  `git add -A CatKit Catav catsnap CatKitTests README.md && git commit -m "refactor: behavior vocabulary — Mode, ModeSpec, ModeTree, Gesture, Activity, ActivityPicker"`

  (This task is a pure rename; the golden master and the existing 161 tests are its test, so it has no RED step.)

---

### Task 2: Catalog, clip library, and activities and gestures as values

**Files:**
- Create: `CatKit/Behavior/Activity.swift`, `Gesture.swift`, `BehaviorCatalog.swift`, `StandardCatalog.swift`; 9 files in `CatKit/Behavior/Activities/`; 5 files in `CatKit/Behavior/Gestures/`; `CatKitTests/CatalogTests.swift`.
- Modify:
  - `CatKit/Animation/Clips.swift`: remove the `ClipID` enum, `Clip.make` and `idleClip`; move each clip body verbatim to its owner's file.
  - `CatKit/Behavior/IdleScheduler.swift` → `ActivityPicker.swift` (`git mv`; keep `SplitMix64` in it).
  - `CatBrain.swift`, `CatAnimator.swift`, `CatView.swift`.
  - `Modes/AsleepMode.swift`, `PettingMode.swift`, `BreakNudgeMode.swift`: add their clips.
  - `Modes/StandardTree.swift`: no change.
  - `Catav/UI/DesignSystem.swift`, `CatPreview.swift`, `Onboarding/OnboardingView.swift`, `catsnap/Scenarios.swift`.
  - Tests that use `Clip.make`, `ClipID.all`, `ActivityPicker(seed:)` or `tree:`.

**Interfaces:**
- **Consumes:** Task 1's names.
- **Produces:**
  - **`ClipID`:** `public struct ClipID: Hashable, Sendable, CustomStringConvertible { public let name: String; public init(_ name: String) }`, with statics for all 17 clips:
    - the activity clips: `lookAround`, `earTwitch`, `groom`, `stretch`, `yawn`, `tailCurl`, `sitShift`, `slowBlink`, `wave`;
    - the gesture clips: `startle`, `gentleWake`, `enterTap`, `earsFlat`, `landing`;
    - the mode clips: `settleToSleep`, `knead`, `bigStretch`.
  - **`ClipAnchors`:** `public struct ClipAnchors` (today's `Clip.Anchors`, made public with `public init(_ layout: CatLayout)` and its four point helpers).
  - **`Clip`:** gains `public init(id: ClipID, duration: Double, keys: [ClipKey], loops: Bool)`.
  - **`ClipSpec`:** `public struct ClipSpec: Sendable` with:
    - `id: ClipID`
    - `mirrorsRandomly: Bool`
    - `build: @Sendable (ClipAnchors) -> Clip`
    - `public init(_ id: ClipID, mirrorsRandomly: Bool = false, build:)`
    - `public func clip(for layout: CatLayout = .standard) -> Clip`

    Statics are named like the ids: `ClipSpec.groom`, ….
  - **`Activity`:** `public struct Activity: Hashable, Sendable, CustomStringConvertible` with:
    - `name: String`, `duration: TimeInterval`
    - `weight: Double`, `sleepyWeight: Double`
    - `wakes: Bool`: true when playing it counts as the person being active; false only for `wave`
    - `clip: ClipID`
    - a public memberwise init where `wakes` defaults to `true`, and `description == name`

    Statics: `.lookAround … .wave`.
  - **`Gesture`:** `public struct Gesture: Hashable, Sendable, CustomStringConvertible` with `name: String`, `clip: ClipID` and `description == name`. Statics: `.startle`, `.gentleWake`, `.enterTap`, `.earsFlat`, `.landing`.
  - **`ActivityPicker`:**
    - `init(seed: UInt64, activities: [Activity] = BehaviorCatalog.standard.activities)`;
    - `mutating func next(sleepy: Bool) -> Activity`, with today's algorithm:
      - the weight is `sleepy ? sleepyWeight : weight`;
      - skip the last pick and zero weights;
      - the fallback is the last candidate, else `activities[0]`;
    - `interval(bedtime:)` and `unit()` unchanged.
  - **`BehaviorCatalog`:** `public struct BehaviorCatalog: Sendable` with:
    - `public let modes: ModeTree`, `public let activities: [Activity]`, `public let clips: [ClipID: ClipSpec]`
    - `public init(modes: ModeTree, activities: [Activity], clips: [ClipSpec])`, which does `precondition(problems.isEmpty)`
    - `public static func problems(modes:activities:clips:) -> [String]`
    - `public func with(modes: ModeTree) -> BehaviorCatalog`
    - `public func adding(_ activity: Activity, clip: ClipSpec) -> BehaviorCatalog`
    - `public static let standard`, in `StandardCatalog.swift`:
      - the activities in today's order: `lookAround, earTwitch, groom, stretch, yawn, tailCurl, sitShift, slowBlink, wave`;
      - all 17 clips.
  - **`catalog:` parameter:** `CatBrain(geometry:config:seed:start:catalog: BehaviorCatalog = .standard)`, `CatAnimator(layout:geometry:catalog:)` and `CatView(…, catalog:)` replace `tree:`, with properties `catalog` in place of `tree`.

- [ ] **Step 1: Write the failing tests in `CatalogTests`.**
  - **`standardCatalogIsValid`:** `BehaviorCatalog.problems(modes: .standard, activities: s.activities, clips: Array(s.clips.values)).isEmpty`, where `s = BehaviorCatalog.standard`.
  - **`activitiesCarryTodaysData`:** `BehaviorCatalog.standard.activities` equals, in order:

    | name | duration | weight | sleepy weight | wakes | clip |
    |---|---|---|---|---|---|
    | lookAround | 2.6 | 3 | 3 | true | same name |
    | earTwitch | 0.5 | 3 | 3 | true | same name |
    | groom | 4.6 | 2 | 2 | true | same name |
    | stretch | 2.8 | 1 | 1 | true | same name |
    | yawn | 2.5 | 1 | 3 | true | same name |
    | tailCurl | 2.4 | 2 | 2 | true | same name |
    | sitShift | 1.6 | 2 | 2 | true | same name |
    | slowBlink | 1.8 | 2 | 2 | true | same name |
    | wave | 2.2 | 0 | 0 | false | same name |

    Each clip is `ClipID(name)`.
  - **`gesturesPlayRegisteredClips`:** for `[.startle, .gentleWake, .enterTap, .earsFlat, .landing]`, `BehaviorCatalog.standard.clips[g.clip] != nil` and `g.clip.name == g.name`.
  - **`onlyTodaysClipsMirror`:** `Set(BehaviorCatalog.standard.clips.values.filter(\.mirrorsRandomly).map(\.id)) == [.lookAround, .earTwitch, .sitShift]`.
  - **`catalogProblemsDetectBrokenReferences`:** each case below gives a non-empty problem list:
    - a duplicate activity name;
    - an activity whose clip isn't registered;
    - a duplicate clip id;
    - a custom mode with `animation: AnimationLifecycle(clipOnEnter: ClipID("ghost"))`, added via `ModeTree.standard.adding(ModeSpec(id: Mode("m"), parent: .awake, animation: …))`;
    - an empty activity list.
  - **`unknownClipIsIgnored`:** an animator given a `BrainOutput` whose `gestures == [Gesture(name: "ghost", clip: ClipID("ghost"))]` steps without crashing, and its pose equals the pose of the same step with no gesture.
  - **`activityClipsClearOnModeEntry`:** use two `CatAnimator`s, A and B, at 30 fps.
    - A gets `startedActivity: .groom` on its first idle frame; B never grooms. Both switch to `mode: .typing` at 0.5 s.
    - **Sanity:** at 0.4 s, A and B differ on at least one of the channels listed below (the groom clip is visible).
    - **Check:** at 0.8 s, A equals B within 1e-9 on `headOffset.dy`, `headTilt`, `mouthOpen`, `tongue`, `earL` and `earR`.

    These channels are clip-additive and independent of the paw springs and blinks, so any difference means the groom clip wasn't cleared.
  - **`pickerUsesCatalogWeights`:** `ActivityPicker(seed: 3, activities: [a, b, z])`, where `a` and `b` have weight 1 and `z` has weight 0. Over 200 picks it never returns `z` and never returns the same activity twice in a row.

  Update the existing tests to the new API:
  - `AnimatorTests`: `ClipID.all` becomes `BehaviorCatalog.standard.clips.values`, and `Clip.make(id)` becomes `spec.clip()`.
  - `ForelegTests`: `Clip.make(.idle(.groom), layout: x)` becomes `ClipSpec.groom.clip(for: x)`, and likewise for the wave, knead and stretch clips.
  - `CatBrainTests` and `BehaviorStrategyTests` use `ActivityPicker(seed:)`.
  - `ModeTreeTests` passes `catalog: BehaviorCatalog.standard.with(modes: custom)`.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`BehaviorCatalog` and `ClipSpec` are undefined).
- [ ] **Step 3: Implement.**
  - **Move the clip bodies** verbatim into `ClipSpec` statics in the owners' files.
  - **The stretch helper** becomes `static func stretchClip(id: ClipID, duration: Double, thenSlowBlink: Bool, _ a: ClipAnchors) -> Clip`, internal, in `Clips.swift`. It's used by `ClipSpec.stretch` and `.bigStretch`.
  - **Brain:**
    - `force(_ activity:)` bumps `lastInputAt` only when `activity.wakes`;
    - `AsleepLifecycle.redirect` returns `.idle` only when `forced.wakes`.
  - **Animator:**
    - `start(_ id: ClipID, fromActivity: Bool = false)` does three things in order:
      1. removes running clips with that id;
      2. `guard let spec = catalog.clips[id] else { return }`;
      3. `mirror = spec.mirrorsRandomly ? Bool.random(using: &rng) : false`, then appends.
    - `ActiveClip` gains `fromActivity: Bool`. Entering a mode that clears activity clips removes `fromActivity || id == .knead`.
    - Wiring: `out.startedActivity` → `start(a.clip, fromActivity: true)`; `out.gestures` → `start(g.clip)`.
    - Delete `clipID(for:)` and the mirror `switch`.
  - **catsnap:** finds `action:<name>` with `BehaviorCatalog.standard.activities.first { $0.name == name }`.
  - **Catalog problems** (one message each):
    - duplicate activity names;
    - duplicate clip ids;
    - an activity clip not registered;
    - a mode's `clipOnEnter` or `clipsClearedOnExit` not registered;
    - `.knead` not registered while some mode has `kneadAfter`;
    - no activities.
- [ ] **Step 4: Run the tests and confirm they pass.**
  - Run `make test && make build`. Expected: `** TEST SUCCEEDED **` (161 + 8 tests, all 20 golden cases) and `** BUILD SUCCEEDED **`.
  - Run `git status --short CatKitTests/BehaviorGolden/Fixtures`. Expected: no output.
- [ ] **Step 5: Check for leftover switches.**

  Run `grep -rnE "case \.(lookAround|earTwitch|groom|stretch|yawn|tailCurl|sitShift|slowBlink|wave|startle|gentleWake|enterTap|earsFlat|landing|settleToSleep|knead|bigStretch)\b|case \.idle\(" CatKit Catav catsnap`.

  Expected: no output.
- [ ] **Step 6: Commit.**

  `git add -A CatKit Catav catsnap CatKitTests && git commit -m "refactor(behavior): catalog with clip library; activities and gestures are values with their own clips"`

---

### Task 3: `TestCat`, extensibility proofs, docs

**Files:**
- Create: `CatKitTests/Support/TestCat.swift`, `CatKitTests/ExtensibilityTests.swift`.
- Modify: `ModeTreeTests.swift` (move `aNewStatePlugsInWithoutTouchingOtherCode` to `ExtensibilityTests` as `aNewModePlugsIn`, rewritten on `TestCat`); `README.md` ("Adding a behavior" and the project layout).

**Interfaces:**
- **Consumes:** `GoldenEvent`, `GoldenRunner.apply(_:at:brain:animator:)`, `BehaviorCatalog`.
- **Produces:** `final class TestCat`, with:
  - `init(catalog: BehaviorCatalog = .standard, config: BrainConfig = BrainConfig(), fps: Double = 30)`;
  - input methods that queue `GoldenEvent`s:
    - `press(_ code: KeyCode, at: TimeInterval)`: down, then up 0.07 s later;
    - `type(_ text: String, from: TimeInterval, every: TimeInterval)`;
    - `stroke(from: TimeInterval, to: TimeInterval)`;
    - `pointer(_ p: CGPoint, at: TimeInterval)`;
    - `nap(at:)`;
    - `play(_ activity: Activity, at:)`;
  - `@discardableResult func run(until t: TimeInterval) -> [TestCat.Frame]`, which ticks brain and animator from the last time reached to `t`, at `k / fps` (computed from `k`, not by summing);
  - `struct Frame { t: TimeInterval; output: BrainOutput; pose: Pose }`;
  - conveniences `var mode: Mode`, `var pose: Pose`, `var startedActivities: [Activity]` and `var gestures: [Gesture]`, all accumulated across runs.

  Keep it under about 80 lines, and reuse `GoldenScenarios.tap`, `type` and `strokes` for the event lists.

- [ ] **Step 1: Write the tests in `ExtensibilityTests`.**
  - **`typingThenSilenceReturnsToIdle`:** `cat.type("hi", from: 0.5, every: 0.12)`, then `cat.run(until: 1)`; `cat.mode == .typing`. Then `cat.run(until: 3)`; `cat.mode == .idle`, and `cat.gestures.isEmpty`.
  - **`returnGetsAPawTap`:** `cat.press(.return, at: 1)` and `run(until: 1.1)`; `cat.gestures == [.enterTap]`.
  - **`aNewModePlugsIn`:** today's extensibility test, on `TestCat(catalog: .standard.with(modes: custom))`, with the same expectations.
  - **`aNewActivityPlugsIn`:** the test-only `chirp` activity.
    - **Definition:** `Activity(name: "chirp", duration: 1, weight: 1000, sleepyWeight: 1000, clip: ClipID("chirp"))`, with a `ClipSpec(ClipID("chirp")) { _ in Clip(id: ClipID("chirp"), duration: 1, keys: [ClipKey(0), ClipKey(0.5, [.earL: -0.5]), ClipKey(1)], loops: false) }`.
    - **Setup:** `TestCat(catalog: .standard.adding(chirp, clip: chirpClip))`, then `let frames = cat.run(until: 40)`.
    - **Expect:**
      - `let i = try #require(frames.firstIndex { $0.output.startedActivity == chirp })`;
      - `frames[i + 15].pose.earL < -0.4` (0.5 s into the clip).
- [ ] **Step 2: Run the tests.**

  Run `make test`. Expected: `** TEST BUILD FAILED **` until `TestCat` exists. Write `TestCat`, then run again. Expected: `** TEST SUCCEEDED **`.

  If `aNewActivityPlugsIn` fails, an extension point is missing; fix the code, not the test.
- [ ] **Step 3: Mutation check.**
  1. Temporarily give `chirp` `weight: 0, sleepyWeight: 0` and run `make test`. Expected: `aNewActivityPlugsIn` fails.
  2. Revert.
- [ ] **Step 4: Update the README.**
  - **Project layout:** list `Behavior/Modes/`, `Behavior/Activities/`, `Behavior/Gestures/` and `StandardCatalog.swift`.
  - **"Adding a behavior":** a mode, an activity or a gesture is one new file plus one line in `StandardTree.swift` or `StandardCatalog.swift`; then `make test`. Gestures are still emitted by the brain until phase 3's reaction rules.
- [ ] **Step 5: Commit.**

  `git add -A CatKitTests README.md && git commit -m "test(behavior): TestCat scenario helper; new modes and activities plug in without touching other code"`
