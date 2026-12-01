# Phase 3: Senses, Facts and Reactions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the cat one door for everything it senses:
- typed **stimuli** in;
- **projections** that keep the facts current;
- pure **conditions**;
- **reaction rules** listed in the catalog;
- a brain split into small engines;
- a `Cat` aggregate that the view and the tests share.

Behavior stays identical: decision D1 changes the break timer, but no recorded scene exercises it.

**Architecture:**
- **Stimuli.** `CatBrain.receive(_:at:)` takes any `Stimulus` (a small value type).
- **Processing order.** For each stimulus:
  1. reaction rules, `KeyMirror` and `ActivityEngine` see the facts as they were;
  2. then the catalog's projections update `BrainFacts`.
- **Each tick:**
  1. projections run their upkeep;
  2. pure conditions pick the mode;
  3. lifecycle effects and activities run;
  4. tick-time reaction rules run;
  5. the output is assembled.
- **Facts.** Core facts stay typed fields. Modules add facts through a typed bag.
- **Shared wiring.** `Cat` wires brain → animator once, for the view, `TestCat` and the golden runner.

**Tech Stack:** Swift 6 (strict concurrency), Swift Testing, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-behavior-architecture-proposal.md` (§5.1–5.3, §10 phase 3, §11 D1, §14 phase 3 details)

## Global Constraints

- **Keep it simple** (user): plain value types, default-empty protocol methods, no new engines beyond those named here, no helpers nobody calls.
- **Golden fixtures stay byte-identical in every task.**
  - `git status --short CatKitTests/BehaviorGolden/Fixtures` prints nothing, and `make test` passes at every commit.
  - If a golden case fails, find the cause. Never re-record in this plan.
- **Privacy:** no stimulus carries typed text. `KeyInput` has no characters.
- **Per-frame cost:**
  - no new per-tick dictionary lookups or allocations on the standard path;
  - the module fact bag is empty for the standard cat;
  - the Release build stays within 10% (or 0.5 µs/frame) of `main`.
- **Every new type is `Sendable`.**
- **Commits:** local only, on `feature/phase3-senses-reactions`.

## Review Focus

1. **Stimulus order inside one frame.** Key, pointer, drag and request stimuli must produce the same paw commands and gestures in the same order as today, including the time each one uses. Pointer, activity reports and nap use the stimulus time. Drag and requested activities use the brain's current time, as today. Pinned by all 20 golden cases.
2. **Facts seen "before" a stimulus:**
   - a landing only when a drag was in progress;
   - releasing held keys only when Secure Input turns **on** (not on a repeated "on").

   Pinned by the golden cases `drag` and `secureInput`, and by `landingOnlyAfterARealDrag` and `secureInputReleasesHoldsOnlyOnTheRisingEdge` (Task 2).
3. **D1, the break timer, while carried.** A break nudge that falls due while the cat is being carried runs its course unseen. After a long carry, the cat doesn't start a fresh nudge the moment it is put down. Pinned by `breakTimerKeepsRunningWhileCarried` (Task 1).
4. **A new sense plugs in.** A new stimulus, fact, projection, condition and reaction rule work with no other code changed. Pinned by `aNewSensePlugsIn` (Task 4).
5. **No typed text in stimuli.** Pinned by `stimuliCarryNoText` (Task 2).

---

## File structure

| File | Responsibility |
|---|---|
| `CatKit/Behavior/Senses/Stimulus.swift` | `Stimulus` protocol and the eleven core stimuli |
| `CatKit/Behavior/Senses/Projection.swift` | `Projection` protocol |
| `CatKit/Behavior/Senses/{Keyboard,Pointer,System,Requests}Projection.swift` | The four core projections |
| `CatKit/Behavior/Reactions/ReactionRule.swift` | `ReactionRule` protocol |
| `CatKit/Behavior/Reactions/{EnterTap,DeleteSpree,Landing}Rule.swift` | The three core rules |
| `CatKit/Behavior/Modes/Conditions.swift` (renamed from `Guards.swift`) | Pure conditions |
| `CatKit/Behavior/Modes/BrainFacts.swift` | Core fact fields, plus the `Fact` bag |
| `CatKit/Behavior/KeyMirror.swift`, `ActivityEngine.swift` | Engines extracted from `CatBrain` |
| `CatKit/Behavior/CatBrain.swift` | Orchestration only (under 150 lines) |
| `CatKit/Cat.swift` | `Cat` aggregate and `CatFrame` |

---

### Task 1: Pure conditions, tick upkeep (D1), the module fact bag

**Files:**
- Modify: `Modes/Guards.swift` → `git mv` to `Modes/Conditions.swift`; `Modes/Strategies.swift`; `Modes/ModeTree.swift`; `Modes/StandardTree.swift`; `Modes/BrainFacts.swift`; `CatBrain.swift`.
- Test: `CatKitTests/BehaviorStrategyTests.swift` (guard tests), `ModeTreeTests.swift`, `ExtensibilityTests.swift` (rename usages), new `CatKitTests/FactTests.swift`.

**Interfaces:**
- **Produces:**
  - **`Condition`:** `public protocol Condition: Sendable { func holds(_ facts: BrainFacts, at t: TimeInterval) -> Bool }`. It replaces `TransitionGuard`, and `Transition(from:to:when: some Condition)`. The existing guard structs keep their names (`IsDragged`, `SleepDue`, …), conform to `Condition` and become pure.
  - **`SleepDue`:** `facts.napAt != nil || t - facts.lastInputAt >= sleepDelay * scale`. It no longer clears the nap request.
  - **`BreakDue`:** `facts.breaks.nudgeStart != nil`.
  - **`BrainFacts.upkeep(at t:)`:** `public mutating func upkeep(at t: TimeInterval)`, a temporary home that Task 2 moves into projections. It does two things, in this order:
    1. **Nap expiry:** if `napAt` is set and any of `lastKeyAt`, `lastStrokeAt`, `lastKeyboardAt` is later than it, set `napAt = nil`. This is today's `SleepDue` side effect.
    2. **Break timer:** `_ = breaks.update(at: t, lastKeyAt: lastKeyAt, limit: config.breakReminder)`.

    `CatBrain.tick` calls it right after `facts.now = max(facts.now, t)`, before `select`.
  - **`Fact`:** `public protocol Fact: Sendable { static var initial: Self { get } }`.
  - **`BrainFacts` subscript:** `public subscript<F: Fact>(_ type: F.Type) -> F { get set }`, stored in a private `[ObjectIdentifier: any Fact]` that starts empty. It returns `F.initial` when unset.

- [ ] **Step 1: Write the failing tests.**
  - **`breakTimerKeepsRunningWhileCarried`** (Review Focus 3), on a `CatBrain` with `breakReminder = 3`:
    1. 'a' down/up every 0.5 s from 0.5 to 2.0. The typing session starts at 0.5, so the nudge falls due at 3.5.
    2. `dragBegan()` at 2.5; tick every 0.1 s to 40.0.
    3. `dragEnded()` at 40.0; tick at 40.1.
    4. Expect `mode != .breakNudge`.

    **Why it fails today:** the timer only runs when the transition list reaches it, which never happens while carried. So the nudge starts at 40.1, after the drop. With D1 it started unseen at 3.5 and ended by 33.5.
  - **`conditionsArePure`:** for each standard transition's condition, evaluating it twice on the same `BrainFacts` value returns the same result. A compile-level check: `holds` takes `BrainFacts`, not `inout`.
  - **`upkeepExpiresANapAfterAKey`:** facts with `napAt = 5`, `lastKeyAt = 6` → after `upkeep(at: 7)`, `napAt == nil`.
  - **`moduleFactsDefaultAndStore`:** with `struct Mood: Fact { var level = 0; static let initial = Mood() }`, `facts[Mood.self].level == 0`; set it to 3; reading it back gives 3.

  Update the old guard tests (`sleepDueClearsAnExpiredNapRequest` and `breakDueMatchesBreakReminder`) to the new split: upkeep, then a pure check.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`Condition` and `Fact` are undefined).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: both succeed (195 tests). The fixtures are untouched. If a golden case fails, report it rather than re-record. D1 is expected to be invisible in the recordings.
- [ ] **Step 5: Commit.** `git add -A CatKit CatKitTests && git commit -m "refactor(behavior): pure conditions; nap expiry and the break timer run every tick (D1: the timer keeps running while carried); module fact bag"`

---

### Task 2: Stimuli and projections (one door in)

**Files:**
- Create: `CatKit/Behavior/Senses/Stimulus.swift`, `Projection.swift`, `KeyboardProjection.swift`, `PointerProjection.swift`, `SystemProjection.swift`, `RequestsProjection.swift`; `CatKitTests/StimulusTests.swift`.
- Modify:
  - `CatBrain.swift`: replace the input methods with `receive`; move their fact updates into projections.
  - `BrainFacts.swift`: drop `upkeep(at:)`, which moves into projection ticks; add `metrics: TypingMetrics`.
  - `TypingMetrics.swift`: `record` takes a `KeyInput` and a time.
  - `BehaviorCatalog.swift` and `StandardCatalog.swift`: `projections`.
  - `CatView.swift`: `receive(_:)` plus the keyboard entry point.
  - App call sites (`Catav/App/AppModel.swift`, `Catav/Window/CatWindowController.swift`).
  - `CatKitTests/BehaviorGolden/GoldenScenarios.swift` (`GoldenRunner.apply`), `CatKitTests/Support/TestCat.swift`, and the tests that call the removed brain methods.

**Interfaces:**
- **Consumes:** Task 1's `Condition`, `BrainFacts`, `Fact`.
- **Produces:**
  - **`Stimulus`:** `public protocol Stimulus: Sendable {}`.
  - **The core stimuli,** all `public struct …: Stimulus, Equatable`:
    - `KeyInput(kind: KeyEvent.Kind, code: KeyCode, isRepeat: Bool, modifiers: ModifierSet, typesText: Bool)`, plus `init(_ e: KeyEvent)`, where `typesText = e.producesCharacter`
    - `PointerMoved(point: CGPoint?, overCat: Bool)`
    - `ActivityReport(sinceAnyInput: TimeInterval, sinceKeyboard: TimeInterval)`
    - `SecureInputChanged(on: Bool)`
    - `BedtimeChanged(on: Bool)`
    - `NapRequested()`
    - `ModifiersReported(modifiers: ModifierSet)`
    - `TransientInputReset()`
    - `DragBegan()`
    - `DragEnded()`
    - `ActivityRequested(activity: Activity)`
  - **`Projection`:** `public protocol Projection: Sendable` with two mutating, default-empty methods:
    - `receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval)`
    - `tick(_ facts: inout BrainFacts, at t: TimeInterval)`

    The standard list is `BehaviorCatalog.standardProjections: [any Projection]`, in `StandardCatalog.swift`.
  - **The four core projections.** Each moves today's code verbatim:

    | Projection | `receive` | `tick` |
    |---|---|---|
    | `KeyboardProjection` | `KeyInput`: today's `noteKey` fact lines (break session, `lastKeyAt`, `lastInputAt`, `lastKeyboardAt`, `metrics.record`), applied under today's `kind` conditions | the break timer |
    | `PointerProjection` | `PointerMoved`: today's `pointer(…)` body; it owns the `StrokeDetector` | none |
    | `SystemProjection` | `ActivityReport`: today's `activity(…)`; `SecureInputChanged`: `secureOn`; `BedtimeChanged`: `bedtime` | none |
    | `RequestsProjection` | `NapRequested`: today's `napNow(at:)`; `DragBegan`/`DragEnded`: today's fact lines, using `facts.now`; `ActivityRequested`: `lastInputAt` bump if `activity.wakes`, using `facts.now` | nap expiry |
  - **`CatBrain`:**
    - `public func receive(_ stimulus: any Stimulus, at t: TimeInterval)`. It handles the brain's own parts first, against the facts as they were: key mirroring for `KeyInput`, `ModifiersReported`, `TransientInputReset` and the rising edge of `SecureInputChanged`; the `.enterTap` and `.landing` gestures; the requested activity. Then it calls each projection's `receive` in catalog order.
    - `tick` calls each projection's `tick` (after `facts.now = max(facts.now, t)`), then selects the mode.
    - The old input methods are removed. The `KeyEvent` time becomes the `at:` argument.
  - **`BehaviorCatalog`:** gains `public let projections: [any Projection]` (init default `BehaviorCatalog.standardProjections`, the four core projections) and `public func adding(projection: some Projection) -> BehaviorCatalog`.
  - **`TypingMetrics.record`:** takes `(_ key: KeyInput, at t: TimeInterval)`, and uses `typesText` where it used `producesCharacter`. It needs a code-based `KeyInput.isDelete`, with the same logic as `KeyEvent.isDelete`.
  - **`CatView`:**
    - `public func receive(_ stimulus: any Stimulus)` stamps the view's `now`.
    - `handle(_ event: KeyEvent)` stays: pause handling, pop-ups, and the frame-rate bump, then `receive(KeyInput(e))`.
    - `nap()`, `dragBegan()`, `dragEnded()`, `reconcile(modifiers:)`, `activity(anyInput:keyboard:)`, `secureInput(_:)` and `play(_:)` are removed, and the app calls `receive(…)` instead.
    - `setGrabbable(_:)` stays, because it is animator-side.
  - **Tests:** `GoldenRunner.apply` maps each `GoldenEvent` to a stimulus at the event's time, as `brain.key` used the event time and the others their `t`. `TestCat` sends stimuli.

- [ ] **Step 1: Write the failing tests in `StimulusTests`.**
  - **`stimuliCarryNoText`** (Review Focus 5): for one sample of each core stimulus, `Mirror(reflecting:)` finds no child whose value is a `String`. That includes `KeyInput(KeyEvent(kind: .down, code: .a, characters: "a", time: 0))`.
  - **`keyInputKnowsWhetherItTypesText`:** 'a' with characters "a" gives `typesText == true`; ⌘A gives false; Return gives false.
  - **`landingOnlyAfterARealDrag`** (Review Focus 2): `receive(DragEnded())` without a prior `DragBegan` produces no `.landing` at the next tick. After `DragBegan` and then `DragEnded`, it produces exactly one.
  - **`secureInputReleasesHoldsOnlyOnTheRisingEdge`** (Review Focus 2): with ⇧ held, `SecureInputChanged(on: true)` produces one ⇧ release. A second `on: true` produces none.
  - **`aCustomProjectionSeesEveryStimulus`:** a test projection appends each stimulus's type name to a module `Fact`. After a key input and a pointer move, the fact holds both, in order.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`Stimulus` is undefined).
- [ ] **Step 3: Implement.** Move each input method's fact code into its projection verbatim. Delete the input methods and update every caller. The compiler lists them: `CatView`, the app, `GoldenScenarios.swift`, `TestCat`, and the tests.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build && xcodebuild -project Catav.xcodeproj -scheme catsnap -configuration Debug build -quiet`. Expected: all succeed. The fixtures are untouched.
- [ ] **Step 5: Commit.** `git add -A CatKit Catav catsnap CatKitTests && git commit -m "feat(behavior): one door in — typed stimuli and projections; key input carries no text"`

---

### Task 3: Reaction rules and the brain's engines

**Files:**
- Create: `CatKit/Behavior/Reactions/ReactionRule.swift`, `EnterTapRule.swift`, `DeleteSpreeRule.swift`, `LandingRule.swift`; `CatKit/Behavior/KeyMirror.swift`; `CatKit/Behavior/ActivityEngine.swift`; `CatKitTests/ReactionTests.swift`.
- Modify: `CatBrain.swift` (orchestration only), `Modes/Strategies.swift` (`ModeLifecycle.gestures`), `Modes/AsleepMode.swift`, `BehaviorCatalog.swift`, `StandardCatalog.swift`.

**Interfaces:**
- **Consumes:** Task 2's `Stimulus`, `KeyInput`, `DragEnded`, `BrainFacts.metrics`.
- **Produces:**
  - **`ReactionRule`:** `public protocol ReactionRule: Sendable` with:
    - `var gestures: [Gesture] { get }`
    - `func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture?` (default `nil`; facts as they were before the stimulus)
    - `func tick(_ facts: inout BrainFacts, at t: TimeInterval) -> Gesture?` (default `nil`)
  - **The three core rules,** moved from today's code:
    - `EnterTapRule`: `KeyInput` down, not a repeat, Return or keypad Enter, `config.reactionsEnabled` → `.enterTap`
    - `LandingRule`: `DragEnded` while `facts.dragged` → `.landing`
    - `DeleteSpreeRule`: `tick`, `config.reactionsEnabled && facts.metrics.deleteSpree(at: t)` → `.earsFlat`
  - **Rule order in the brain:**
    - stimulus rules run when a stimulus arrives, so gestures keep their arrival order;
    - tick rules run where `earsFlat` is appended today: after activities and after `inZone` (`metrics.inZone(at:)` stays in the brain, before the tick rules, as today).
  - **`ModeLifecycle`:** gains `var gestures: [Gesture] { get }` (default `[]`); `AsleepLifecycle` returns `[.startle, .gentleWake]`.
  - **`BehaviorCatalog`:**
    - gains `public let reactions: [any ReactionRule]` (init default `BehaviorCatalog.standardReactions`, the three core rules) and `public func adding(reaction: some ReactionRule) -> BehaviorCatalog`;
    - `problems` checks the clips of every rule's `gestures` and of every mode lifecycle's `gestures`;
    - `CatBrain.emittedGestures` is removed.
  - **`KeyMirror`:** `struct KeyMirror: Sendable`, internal. It moves today's planner, `pressedBy`, pending commands, `press`, `release`, `reconcile`, `releaseAllHolds`, `enqueue` and `maxPendingCommands` verbatim. Its API:
    - `mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts)`: writes `lastGazeTarget` on a press; reads `config.mirroringPaused` and the Secure Input edge;
    - `mutating func releaseAllHolds()`;
    - `mutating func drain() -> [PawCommand]`;
    - `var geometry`.
  - **`ActivityEngine`:** `struct ActivityEngine: Sendable`, internal. It moves `picker`, `forced`, and the forced-or-spontaneous block of `tick`. Its API:
    - `mutating func receive(_ stimulus: any Stimulus)`: takes `ActivityRequested`;
    - `mutating func tick(…) -> (mode redirected: Mode?, started: Activity?)`, or an equivalent shape that keeps today's order exactly;
    - `mutating func interval(bedtime:)`, for the reschedule effect.
  - **`CatBrain`:** about 120 lines: config, mode, catalog, facts, the cached strategies, the two engines, projections, rules, pending gestures; `receive`, `tick`, `perform(effects)`.

- [ ] **Step 1: Write the failing tests in `ReactionTests`.**
  - **`returnNodsOnlyWhenReactionsAreOn`:** with `reactionsEnabled = false`, Return gives no `.enterTap`.
  - **`deleteSpreeFiresOncePerSpree`:** 6 deletes 0.2 s apart give exactly one `.earsFlat` across the ticks.
  - **`aCustomRulePlugsIn`:** a test rule that plays `.startle` on `BedtimeChanged(on: true)`, added with `adding(reaction:)`, makes the next tick's gestures contain `.startle`.
  - **`catalogChecksRuleAndLifecycleClips`:** a catalog whose rule declares `Gesture(name: "ghost", clip: ClipID("ghost"))` reports a problem. The standard catalog reports none.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`ReactionRule` is undefined).
- [ ] **Step 3: Implement.** Moves are verbatim; keep today's order inside `tick` exactly.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: both succeed. The fixtures are untouched. `wc -l CatKit/Behavior/CatBrain.swift` is under 150.
- [ ] **Step 5: Commit.** `git add -A CatKit CatKitTests && git commit -m "refactor(behavior): reaction rules in the catalog; key mirroring and activities are their own engines"`

---

### Task 4: The `Cat` aggregate, a new sense end to end, docs and speed

**Files:**
- Create: `CatKit/Cat.swift`.
- Modify: `CatView.swift` (uses `Cat`), `GoldenScenarios.swift` (`GoldenRunner` uses `Cat`), `TestCat.swift` (uses `Cat`), `ExtensibilityTests.swift`, `README.md`.

**Interfaces:**
- **Produces:**
  - **`Cat`:** `public final class Cat` with:
    - `public init(layout: CatLayout = .standard, geometry: KeyboardGeometry, config: BrainConfig, seed: UInt64, start: TimeInterval, catalog: BehaviorCatalog = .standard)`
    - `public let brain: CatBrain`
    - `public var reduceMotion: Bool` and `public var anticipatingGrab: Bool` (forwarded to the animator)
    - `public func receive(_ stimulus: any Stimulus, at t: TimeInterval)`
    - `public func step(dt: TimeInterval, now: TimeInterval) -> CatFrame`
  - **`CatFrame`:** `public struct CatFrame: Sendable` with `output: BrainOutput`, `pose: Pose`, `pressedKeys: [KeyCode]` and `landedKeys: [KeyCode]`.
  - **Callers:** `CatView`, `TestCat` and `GoldenRunner` hold a `Cat` instead of a brain and an animator. The trace format is unchanged.

- [ ] **Step 1: Write the test.**

  `aNewSensePlugsIn` (Review Focus 4) uses test-only types:
  - `struct AppSwitched: Stimulus { var category: Int }`;
  - `struct FrontApp: Fact { var category = 0; static let initial = FrontApp() }`;
  - `struct FrontAppProjection: Projection`, which stores the category on `AppSwitched`;
  - `struct InCodeEditor: Condition`, which holds when `facts[FrontApp.self].category == 1`;
  - `struct GlanceOnSwitch: ReactionRule`, which gives `Gesture(name: "glance", clip: ClipID("glance"))` on `AppSwitched` and declares it;
  - a `ClipSpec` for `"glance"`;
  - a mode `codeFocus` under `.awake`, selected by `InCodeEditor`, inserted at 8.

  The catalog is the standard one plus these, using only `adding(…)`, `with(modes:)` and the full init.

  With `TestCat`:
  1. Run to 1 s; the mode is `.idle`.
  2. `AppSwitched(category: 1)` at 1.
  3. Run to 1.1: the gestures include `glance` and the mode is `codeFocus`.
  4. `AppSwitched(category: 0)` at 2; run to 2.1: the mode is `.idle`.

  Run `make test`. Expected: pass. If it fails, an extension point is missing.
- [ ] **Step 2: Mutation check.**
  1. Temporarily make `FrontAppProjection` ignore the stimulus and run `make test`. Expected: `aNewSensePlugsIn` fails.
  2. Revert.
- [ ] **Step 3: Speed check (Release, same method as phase 2).**
  1. Add a temporary benchmark: µs per frame of `Cat.step` plus the scenario's stimuli, on `zone`, `bedtimeIdle`, `petting` and `idleLong`.
  2. Run it at `main` and at HEAD with `xcodebuild … -scheme Catav -configuration Release ENABLE_TESTABILITY=YES build-for-testing` and `xcrun xctest …/Release/CatKitTests.xctest`.
  3. Remove the benchmark and the temporary worktree.

  Expected: HEAD within 10% or 0.5 µs/frame of `main`.
- [ ] **Step 4: Update the README.**
  - **"Adding a behavior"** gains "A new sense": a stimulus type, a projection that keeps its fact, conditions over that fact, and reaction rules, each added to the catalog with `adding(…)`; the app's sensor sends the stimulus with `catView.receive(…)`.
  - **Project layout:** list `Behavior/Senses/`, `Behavior/Reactions/` and `Cat.swift`.
- [ ] **Step 5: Commit.** `git add -A CatKit CatKitTests README.md && git commit -m "feat: Cat aggregate shared by the view and tests; a new sense plugs in end to end; docs"`
