# Behavior State Tree Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Restructure the cat's behavior as a tree of states with an ordered transition table and per-state strategies, used by the brain, animator, view and menu, with behavior bit-for-bit unchanged.

**Architecture:**
1. **Lock in today's behavior.** Golden-master traces of today's `CatBrain` and `CatAnimator` are recorded first.
2. **Build the tree core.** A generic core is added: `CatMood` as a string ID, a `CatBehaviorTree` with inheritance and an ordered transition table, strategy protocols, and `BrainFacts`.
3. **Migrate one consumer at a time,** in this order: brain transitions, brain strategies, animator strategies, view and menu.
4. **Check after every step.** Each migration must reproduce the golden traces exactly before it's committed.

**Tech Stack:** Swift 6 (strict concurrency), Swift Testing, XcodeGen, Foundation zlib (`NSData.compressed(using:)`) for fixtures.

**Spec:** `docs/superpowers/specs/2026-12-01-behavior-state-tree-design.md`

## Global Constraints

- No behavior change. Same `BrainOutput` and `Pose` for the same inputs, including every random sequence (`CatBrain` seed, `IdleScheduler`, animator `SplitMix64(seed: 0xCA7)`).
- Swift 6 strict concurrency; every tree and strategy type is `Sendable`; strategies are value types or stateless structs.
- **Public API:** unchanged except:
  - `CatMood` becomes a struct;
  - `CatBrain`, `CatAnimator` and `CatView` gain an optional `tree: CatBehaviorTree = .standard` parameter.
- **Per-frame cost:** no tree lookups or allocations per frame. The animator resolves its state only when the mood changes. Energy stays at about 0.7% CPU asleep and 4.5% typing (Release).
- **No `switch` on `CatMood`** anywhere when finished.
- **One definition file per leaf state** in `CatKit/Behavior/States/`.
- **Tests:** run with `make test`. Output ends with `** TEST SUCCEEDED **` or `** TEST FAILED **`. Branch: `feature/state-tree`. Local commits only, never push.

## Review Focus

1. **Several changes in one tick.** A mood change and a forced action land in the same tick: falling asleep on the tick onboarding forces the wave, or a forced action during Nap Now (the only time the "forced non-wave action wakes to idle" rule fires, because forcing resets the idle timer otherwise). Exit and enter effects and the redirect must run in today's order. Pinned in Task 4 (`fallAsleepAndForcedWaveSameTick`, `forcedActionWhileNappingWakesToIdleWithoutReaction`) and by the golden scenario `forcedWhileAsleep`.
2. **A mood change interrupts a running clip.** Typing starts mid-groom, or petting mid-yawn. Clip clearing on exit and enter must match. Pinned by the golden scenario `interruptions` (Task 1).
3. **Settings toggled mid-state.** Reduce Motion or bedtime flips while the cat is in a state; strategies must read them each tick. Pinned by the golden scenario `togglesMidState` (Task 1).
4. **A mood the tree doesn't know.** A mood that isn't in the tree (a custom state looked up in the standard tree, as the menu might) resolves to the root's defaults and never crashes. Pinned in Task 2 (`unknownMoodResolvesToRootDefaults`).
5. **A malformed tree.** Duplicate IDs, a missing parent, a transition targeting a branch, or a root missing a strategy is reported by `CatBehaviorTree.problems(...)` and stopped at construction. Pinned in Task 2 (`problemsDetectsMalformedTrees`).

---

## File structure

| File | Responsibility |
|---|---|
| `CatKitTests/BehaviorGolden/GoldenScenarios.swift` | Scenario definitions, runner and canonical trace format |
| `CatKitTests/BehaviorGolden/BehaviorGoldenTests.swift` | Record and compare against `Fixtures/*.trace.zlib` |
| `CatKit/Behavior/States/CatMood.swift` | `CatMood` string ID, with leaf and branch constants |
| `CatKit/Behavior/States/BrainFacts.swift` | `BrainFacts`, `IdleClock`, `BreakReminder` (the brain's state, which guards and strategies read) |
| `CatKit/Behavior/States/Strategies.swift` | Protocols and data types: `TransitionGuard`, `StateLifecycle`/`BrainEffect`, `IdleActionStrategy`, `GazeStrategy`, `PoseStrategy`/`PoseContext`, `LifeProfile`, `AnimationLifecycle`, `FrameRatePreference` |
| `CatKit/Behavior/States/CommonStrategies.swift` | Shared strategy implementations (gaze, idle actions, neutral pose, no lifecycle) |
| `CatKit/Behavior/States/Guards.swift` | The transition guards |
| `CatKit/Behavior/States/CatBehaviorTree.swift` | `StateSpec`, `ResolvedState`, `Transition`, the tree (resolution, `isIn`, `select`, validation, extension points) |
| `CatKit/Behavior/States/StandardTree.swift` | `CatBehaviorTree.standard`: the node list and the 9-entry transition table |
| `CatKit/Behavior/States/{Root,Awake,Attending,Resting}Branch.swift` | Branch specs (shared defaults) |
| `CatKit/Behavior/States/{Typing,Idle,Drowsy,Asleep,Petting,CoveringEyes,BreakNudge,Dragged}State.swift` | One leaf each: its spec and its pose strategy |
| `CatKit/Behavior/CatBrain.swift` | Inputs write `BrainFacts`; `tick` runs the table and delegates to strategies |
| `CatKit/Animation/CatAnimator.swift` | Uses the resolved state's pose, life profile and animation lifecycle |
| `CatKit/View/CatView.swift`, `Catav/UI/DesignSystem.swift` | Frame rate and status text from the tree |
| `CatKitTests/StateTreeTests.swift`, `CatKitTests/BehaviorStrategyTests.swift` | Unit tests for the core and the strategies |

---

### Task 1: Golden master of today's behavior

**Files:**
- Create: `CatKitTests/BehaviorGolden/GoldenScenarios.swift`, `CatKitTests/BehaviorGolden/BehaviorGoldenTests.swift`, `CatKitTests/BehaviorGolden/Fixtures/*.trace.zlib` (recorded)
- Modify: `project.yml` (CatKitTests excludes `BehaviorGolden/Fixtures/**`), `Makefile` (adds `golden-record`)

**Interfaces:**
- **Produces:**
  - `GoldenScenario` with `name: String`, `config: BrainConfig`, `duration: Double`, `fps: Double = 30` and `events: [(t: Double, e: GoldenEvent)]`.
  - `GoldenEvent` cases:
    - `key(KeyEvent)`
    - `pointer(CGPoint?, overCat: Bool)`
    - `activity(any: Double, keyboard: Double)`
    - `secure(Bool)`
    - `bedtime(Bool)`
    - `nap`
    - `dragBegan`
    - `dragEnded`
    - `force(IdleAction)`
    - `reconcile(ModifierSet)`
    - `resetTransient`
    - `grab(Bool)`
    - `reduceMotion(Bool)`
  - `GoldenScenarios.all: [GoldenScenario]`
  - `GoldenRunner.trace(_ s: GoldenScenario) -> String`

  Later tasks don't change these; they only re-run them.

- [ ] **Step 1: Write the scenarios and the runner.**

  **The runner:**
  - Build `CatBrain(geometry: .make(.ansi), config: s.config, seed: 42, start: 0)` and `CatAnimator(geometry: .make(.ansi))`.
  - For each tick `t = Double(k) / fps` (computed from `k`, never by summing, so event times like 6.0 land exactly) with `t <= duration`: apply every event with time ≤ t, in list order, through the matching brain or animator API (`grab` sets `anticipatingGrab`; `reduceMotion` sets `reduceMotion`).
  - Then run `out = brain.tick(at: t)` and `pose = animator.step(out, dt: 1 / fps, now: t)`, and append one line.

  **Trace line:** space-separated tokens. Every number is its own token, written with `String(format: "%.17g")`.
  1. `t`
  2. `out.mood.description`
  3. `startedAction?.rawValue ?? "-"`
  4. each reaction (`String(describing:)`), or `-`
  5. each paw command: `press L|R x y hold(0/1) ret(0/1) code`, or `release L|R code`
  6. gaze: `keyboard x y`, `pointer x y`, `user` or `none`
  7. `inZone` (0/1)
  8. `purring` (0/1)
  9. every value of `Pose.scalarChannels` in order
  10. for `pawL` then `pawR`: target, shoulder and elbow (x y each), then press
  11. every `tailAngles` value
  12. `zzz` (0/1)
  13. `pressedKeys`, then `landedKeys` (`String(describing:)`), or `-`

  **Scenarios.** Event times in seconds. `sleepDelay` is shortened where noted so traces stay small.
  - **`typing`:** "hello world" from 0.5 s, every 0.12 s. Duration 4.
  - **`zone`:** 'a'…'z' cycling every 0.1 s from 0.2 s to 8 s. Duration 10.
  - **`deleteAndReturn`:** 6 × `.delete` every 0.2 s from 0.5 s, then `.return` at 2 s. Duration 4.
  - **`shortcutHold`:**
    - ⌘ down at 0.5 (`flagsChanged`), C down/up at 0.7/0.8, ⌘ up at 1.1;
    - ⇧ down at 1.5, 'a' down with `isRepeat` at 1.6/1.7/1.8;
    - `reconcile([])` at 2.0 (the lost key-up).

    Duration 3.
  - **`sleepAndKeyWake`:** `sleepDelay = 12`; `.j` at 20. Duration 24.
  - **`sleepAndPointerWake`:** `sleepDelay = 12`; pointer moves (90,50)→(110,50) over the cat, 0.1 s steps from 18 to 19. Duration 22.
  - **`napNow`:** `nap` at 1; pointer moves 2–3 s (not over the cat); `.k` at 5. Duration 7.
  - **`petting`:** pointer alternating x 86/114 at y 52, over the cat, every 0.14 s from 1 to 5. Duration 8.
  - **`secureInput`:** ⇧ down at 0.5; `secure(true)` at 1; `activity(any: 0, keyboard: 0)` every 0.25 s from 1 to 3; `secure(false)` at 4. Duration 6.
  - **`breakReminder`:** `breakReminder = 3`; 'a' every 0.5 s from 0.5 to 6. Duration 40.
  - **`drag`:** `grab(true)` at 0.5; `dragBegan` at 1; `grab(false)` at 1.1; `dragEnded` at 2.5. Duration 4.
  - **`forcedWave`:** `force(.wave)` at 1. Duration 4.
  - **`forcedWhileAsleep`:** `sleepDelay = 6`. Events:
    - `force(.wave)` at exactly 6.0, the tick the cat first falls asleep;
    - `nap` at 10;
    - `force(.groom)` at 11, during the nap, so the wake-to-idle redirect fires;
    - `force(.wave)` at 16.

    Duration 20.
  - **`bedtimeIdle`:** `bedtime(true)` at 0; `sleepDelay = 20`. Duration 30.
  - **`reactionsOffPaused`:** `reactionsEnabled = false`, `mirroringPaused = true`; 6 × `.delete` every 0.2 s from 0.5; "abc" from 2. Duration 4.
  - **`interruptions`:** idle until 13 s; 'a' at 13 (interrupts an idle action, since the seeded first action starts at about 4–25 s; the trace records the case either way); petting strokes 16–18; `.j` at 18.5. Duration 21.
  - **`togglesMidState`:** `sleepDelay = 10`; petting strokes 1–3; `reduceMotion(true)` at 2; `bedtime(true)` at 4; `reduceMotion(false)` at 12. Duration 16.
  - **`idleLong`:** no events. Duration 40.
  - **`resetTransient`:** ⇧ down at 0.5; `resetTransient` at 1. Duration 2.

- [ ] **Step 2: Write `BehaviorGoldenTests`.**

  It has one parameterized `@Test(arguments: GoldenScenarios.all.map(\.name)) func matchesRecordedTrace(_ name: String)`:
  - **Fixture location:** the fixture directory is `URL(fileURLWithPath: #filePath).deletingLastPathComponent().appending(path: "Fixtures")`.
  - **Record mode:** when `ProcessInfo.processInfo.environment["CATAV_RECORD_GOLDEN"] == "1"`, write the trace `zlib`-compressed to `<name>.trace.zlib` and pass.
  - **Compare mode:** otherwise, read and decompress the fixture. A missing fixture fails with "no fixture: run make golden-record on the baseline".
  - **Comparison:** line by line, token by token. Tokens are equal, or both parse as `Double` and differ by ≤ 1e-9.
  - **Line counts:** must match.
  - **First difference:** reported as `"<name> tick <n> token <i>: recorded <a>, now <b>"`.
- [ ] **Step 3: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST FAILED **` with "no fixture" for each scenario.
- [ ] **Step 4: Record the baseline.**
  - Add the `golden-record` Makefile target: `CATAV_RECORD_GOLDEN=1 $(MAKE) test`.
  - Add the fixture exclusion to `project.yml`.
  - Run `make golden-record`, then `ls CatKitTests/BehaviorGolden/Fixtures | wc -l`.

  Expected: `** TEST SUCCEEDED **` and 19 files.
- [ ] **Step 5: Compare against the baseline.** Run `make test`. Expected: `** TEST SUCCEEDED **`; the suite now includes 19 golden cases.
- [ ] **Step 6: Mutation check.**
  1. Temporarily change `CatBrain.pettingLinger` from 1.2 to 1.25 and run `make test`.

     Expected: `** TEST FAILED **`, naming `petting` (and `togglesMidState`/`interruptions`) with a tick and token.
  2. Revert the change and run `make test` again. Expected: `** TEST SUCCEEDED **`.
- [ ] **Step 7: Commit.**

  `git add CatKitTests/BehaviorGolden project.yml Makefile && git commit -m "test: golden-master traces of today's cat behavior"`

---

### Task 2: Tree core (identity, facts, strategy protocols, tree)

**Files:**
- Create: `CatKit/Behavior/States/CatMood.swift`, `BrainFacts.swift`, `Strategies.swift`, `CommonStrategies.swift`, `CatBehaviorTree.swift`
- Modify: `CatKit/Behavior/CatBrain.swift` (remove the `enum CatMood` declaration; add `default:` to `gaze(for:)`), `CatKit/Animation/CatAnimator.swift` (`default:` in the `moodChanged`/`basePose` switches), `CatKit/View/CatView.swift` (`adjustFrameRate`), `Catav/UI/DesignSystem.swift` (`statusText`). The temporary `default:` cases return what today's code returns for that branch (an empty `default: break` where a case list exists, the `.idle` result otherwise). Tasks 4–6 delete them.
- Test: `CatKitTests/StateTreeTests.swift`

**Interfaces:**
- **Produces:**
  - **`CatMood`:** `public struct CatMood: Hashable, Sendable, CustomStringConvertible`, with `public let name: String`, `public init(_ name: String)` and `description == name`.
    - Leaves: `.typing`, `.idle`, `.drowsy`, `.asleep`, `.petting`, `.coveringEyes`, `.breakNudge`, `.dragged`.
    - Branches: `.cat` (root), `.awake`, `.attending`, `.resting`.
    - Each constant's `name` is the Swift identifier.
  - **`BrainFacts`:** `public struct BrainFacts: Sendable` with these `var`s, initial values as in today's `CatBrain`:
    - `now`, `lastKeyAt`, `lastInputAt`, `lastKeyboardAt`
    - `napAt: TimeInterval?`
    - `secureOn`, `bedtime`, `dragged`
    - `pettingUntil`, `lastStrokeAt`
    - `lastPointer: CGPoint?`, `lastGazeTarget: CGPoint?`
    - `asleepSince: TimeInterval?`
    - `config: BrainConfig`
    - `idle: IdleClock`
    - `breaks: BreakReminder`
  - **`IdleClock`:** `public struct IdleClock: Sendable` with `var actionUntil: TimeInterval = -.infinity` and `var nextActionAt: TimeInterval`.
  - **`BreakReminder`:** `public struct BreakReminder: Sendable`, holding `sessionStart`, `nudgeStart` and `nudgedThisSession`. It has:
    - `mutating func noteKey(at t: TimeInterval, lastKeyAt: TimeInterval)`: today's session lines in `noteKey`, run before `lastKeyAt` is updated;
    - `mutating func update(at t: TimeInterval, lastKeyAt: TimeInterval, limit: TimeInterval?) -> Bool`: today's `updateBreak`, verbatim.
  - **`TransitionGuard`:** `public protocol TransitionGuard: Sendable { func holds(_ facts: inout BrainFacts, at t: TimeInterval) -> Bool }`.
  - **`BrainEffect`:** `public enum BrainEffect: Sendable, Equatable { case reactFirst(Reaction), cancelCurrentAction, releaseAllHolds, rescheduleIdleActions }`.
  - **`StateLifecycle`:** `public protocol StateLifecycle: Sendable` with:
    - `func didEnter(from: CatMood, _ facts: inout BrainFacts, at: TimeInterval) -> [BrainEffect]`
    - `func willExit(to: CatMood, _ facts: inout BrainFacts, at: TimeInterval) -> [BrainEffect]`
    - `func redirect(forced: IdleAction, _ facts: inout BrainFacts) -> CatMood?`

    A protocol extension supplies empty defaults.
  - **`IdleActionStrategy`:** `public protocol IdleActionStrategy: Sendable` with `var cancelsCurrentAction: Bool { get }` and `func tick(_ clock: inout IdleClock, scheduler: inout IdleScheduler, facts: BrainFacts, at t: TimeInterval) -> IdleAction?`.
  - **`GazeStrategy`:** `public protocol GazeStrategy: Sendable { func gaze(_ facts: BrainFacts) -> Gaze }`.
  - **`PoseStrategy`:** `public protocol PoseStrategy: Sendable { func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) }`, with `PoseContext` holding `layout: CatLayout`, `now: TimeInterval` and `inZone: Bool`.
  - **`LifeProfile`:** `public struct LifeProfile: Sendable, Equatable`. Defaults:
    - `breathScale: CGFloat = 1`, `breathPeriod: CGFloat = 3.0`
    - `sleepDetails = false`, `blinks = true`
    - `eyeHalfLife: CGFloat = 0.07`, `bodyHalfLife: CGFloat = 0.14`, `freePawHalfLife: CGFloat = 0.1`
    - `tailSway: CGFloat = 0.11`
    - `purrTremble = false`
    - `kneadAfter: TimeInterval? = nil`, `zzzAfter: TimeInterval? = nil`
    - `anticipatesGrab = true`
  - **`AnimationLifecycle`:** `public struct AnimationLifecycle: Sendable, Equatable` with `clearsIdleClipsOnEnter = false`, `clipOnEnter: ClipID? = nil` and `clipsClearedOnExit: [ClipID] = []`. `ClipID` gains `Equatable` if it lacks it.
  - **`FrameRatePreference`:** `public struct FrameRatePreference: Sendable, Equatable` with `minimum`, `maximum` and `preferred: Float`, and statics `.sleeping` (8, 12, 10), `.calm` (20, 60, 30) and `.active` (30, 60, 60).
  - **Common strategies** (`CommonStrategies.swift`):
    - `NoLifecycle`
    - `SpontaneousIdleActions(alwaysSleepy: Bool)`
    - `HoldOffIdleActions(cancelsCurrent: Bool)`
    - `PausedIdleActions`
    - gaze: `LookAtLastKey`, `FollowPointer`, `LookAtUser`, `LookNowhere`
    - `NeutralPose` (returns `Pose(layout:)` and the rest paws)

    Their behavior is copied from the matching branches of today's `CatBrain.tick` and `gaze(for:)`.
  - **`StateSpec`:** `public struct StateSpec: Sendable`, holding:
    - `id: CatMood`, `parent: CatMood?`
    - `lifecycle: (any StateLifecycle)?`, `idleActions: (any IdleActionStrategy)?`, `gaze: (any GazeStrategy)?`
    - `purrs: Bool?`, `showsFocus: Bool?`
    - `pose: (any PoseStrategy)?`, `life: LifeProfile?`, `animation: AnimationLifecycle?`
    - `frameRate: FrameRatePreference?`, `statusText: String?`

    It has a memberwise init where everything but `id` defaults to `nil`.
  - **`ResolvedState`:** the same fields, non-optional, plus `path: [CatMood]` (leaf → root).
  - **`Transition`:** `public struct Transition: Sendable` with `from: Set<CatMood>`, `to: CatMood` and `when: any TransitionGuard`, initialized by `init(from: Set<CatMood> = [.cat], to: CatMood, when: some TransitionGuard)`.
  - **`CatBehaviorTree`:** `public struct CatBehaviorTree: Sendable` with:
    - `init(states: [StateSpec], transitions: [Transition])`, which runs `precondition(problems.isEmpty)` and precomputes the `ResolvedState` of every state;
    - `static func problems(states: [StateSpec], transitions: [Transition]) -> [String]`;
    - `func resolved(_ id: CatMood) -> ResolvedState`;
    - `func isIn(_ state: CatMood, _ ancestor: CatMood) -> Bool`;
    - `func select(current: CatMood, facts: inout BrainFacts, at t: TimeInterval) -> CatMood`;
    - `func adding(_ spec: StateSpec) -> CatBehaviorTree`;
    - `func inserting(_ t: Transition, at index: Int) -> CatBehaviorTree`;
    - `let transitions: [Transition]`.

- [ ] **Step 1: Write the failing tests in `StateTreeTests`.** All use a small synthetic tree built in the test file: root `.cat` with every field set; branch `.awake` with `gaze: LookAtUser()`; leaves `.typing` (under `.awake`, `frameRate: .active`) and `.idle` (under `.awake`).
  - **`resolutionInheritsFromAncestors`:** `resolved(.typing).frameRate == .active`; `resolved(.idle).frameRate == root's`; `resolved(.idle).gaze` is `LookAtUser`; `path == [.idle, .awake, .cat]`.
  - **`isInFollowsTheTree`:** `isIn(.typing, .awake)`, `isIn(.typing, .cat)`, `!isIn(.awake, .typing)`, `isIn(.typing, .typing)`.
  - **`selectTakesFirstMatchingTransition`:** table `[from:[.typing] → .idle when Always, any → .typing when Always]`. From `.typing` it selects `.idle`; from `.idle` it selects `.typing`.
  - **`selectSkipsTransitionsWhoseFromExcludesCurrentOrAncestors`:** a `from: [.awake]` entry applies to `.idle`, while a `from: [.typing]` entry doesn't.
  - **`guardsSeeAndMutateFacts`:** a test guard sets `facts.napAt = 1` and returns false; after `select`, `facts.napAt == 1`.
  - **`unknownMoodResolvesToRootDefaults`** (Review Focus 4): `resolved(CatMood("nope")).path == [.cat]`.
  - **`problemsDetectsMalformedTrees`** (Review Focus 5): non-empty problem lists for a duplicate ID, an unknown parent, a transition targeting a branch, two roots, and a root with `pose == nil`. The synthetic valid tree returns `[]`.
  - **`addingAndInsertingExtendTheTree`:** `adding` a leaf under `.awake` plus `inserting` a transition at 0 makes `select` return the new leaf; the original tree is unchanged.

  The tests use `TestAlways` and `TestNever` guards defined in the test file.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`CatBehaviorTree` is undefined).
- [ ] **Step 3: Implement the core files.**

  **`select`:** for each transition in order, if `transitions[i].from` contains the current state or any of its ancestors, evaluate `when.holds(&facts, at:)` and return `to` on the first true. If none holds, return the current state.

  **`problems` checks:**
  - unique IDs;
  - exactly one state with `parent == nil`;
  - every parent exists;
  - no cycles;
  - every transition `to` is a leaf (has no children);
  - every `from` ID exists;
  - the root has every strategy field set.

  **`CatMood`:** convert it, and add the temporary `default:` cases listed under Files.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: `** TEST SUCCEEDED **`, including the 19 golden cases (no behavior touched).
- [ ] **Step 5: Commit.**

  `git add CatKit CatKitTests Catav && git commit -m "feat(behavior): state-tree core — CatMood ids, facts, strategy protocols, tree with inheritance and ordered transitions"`

---

### Task 3: The brain runs the transition table

**Files:**
- Create: `CatKit/Behavior/States/Guards.swift`, `StandardTree.swift`, `RootBranch.swift`, `AwakeBranch.swift`, `AttendingBranch.swift`, `RestingBranch.swift`, and one file per leaf (`TypingState.swift` … `DraggedState.swift`) containing for now only `static let <leaf> = StateSpec(id:, parent:)`.
- Modify: `CatKit/Behavior/CatBrain.swift`
- Test: `CatKitTests/BehaviorStrategyTests.swift` (new)

**Interfaces:**
- **Consumes:** Task 2's `CatBehaviorTree`, `Transition`, `TransitionGuard`, `BrainFacts`, `BreakReminder`.
- **Produces:**
  - **Guards in `Guards.swift`:**
    - `IsDragged`
    - `SleepDue`: today's sleep condition, including `if !napping { napAt = nil }`, using `bedtime` scaling
    - `SecureInputWatched` (uses `CatBrain.coverWindow`)
    - `StrokeLingers`
    - `BreakDue` (calls `facts.breaks.update(at:lastKeyAt:limit:)`)
    - `KeyedRecently` (uses `CatBrain.typingWindow`)
    - `IdleBeyondDrowsyDelay` (`min(60, sleepDelay/2) * scale`)
    - `Always`
  - **Specs:** `StateSpec.cat` (the root, with every field set to the common defaults: `NoLifecycle()`, `HoldOffIdleActions(cancelsCurrent: false)`, `LookNowhere()`, `purrs false`, `showsFocus false`, `NeutralPose()`, `LifeProfile()`, `AnimationLifecycle()`, `.calm`, `"Keeping you company"`), plus `.awake`, `.attending` and `.resting` under their parents, and the 8 leaves with the parents from the spec tree.
  - **`CatBehaviorTree.standard`,** with the transition table in this exact order:
    1. `[.cat]` → `.dragged` when `IsDragged()`
    2. `[.asleep]` → `.asleep` when `SleepDue()`
    3. `[.cat]` → `.coveringEyes` when `SecureInputWatched()`
    4. `[.cat]` → `.petting` when `StrokeLingers()`
    5. `[.cat]` → `.breakNudge` when `BreakDue()`
    6. `[.cat]` → `.typing` when `KeyedRecently()`
    7. `[.cat]` → `.asleep` when `SleepDue()`
    8. `[.cat]` → `.drowsy` when `IdleBeyondDrowsyDelay()`
    9. `[.cat]` → `.idle` when `Always()`
  - **`CatBrain`:** `init(geometry:config:seed:start:tree: CatBehaviorTree = .standard)`. Its private time and input fields move into `var facts: BrainFacts`, and `facts.config` backs `config`.

- [ ] **Step 1: Write the failing tests in `BehaviorStrategyTests`.**
  - **`standardTableOrder`:** `CatBehaviorTree.standard.transitions.map(\.to) == [.dragged, .asleep, .coveringEyes, .petting, .breakNudge, .typing, .asleep, .drowsy, .idle]`; entry 2's `from == [.asleep]`.
  - **`sleepDueClearsAnExpiredNapRequest`:** facts with `napAt = 5`, `lastKeyAt = 6` → `SleepDue().holds(&f, at: 7)` is false and `f.napAt == nil`.
  - **`sleepDueHonoursBedtimeScaling`:** `sleepDelay 120`, bedtime on, `lastInputAt 0` → true at t = 60, false at 59.9.
  - **`drowsyDelayIsCappedAtSixtySeconds`:** `sleepDelay 300` → `IdleBeyondDrowsyDelay` is true at 60, false at 59.9.
  - **`breakDueMatchesBreakReminder`:** limit 3 with the session started at 0 and `lastKeyAt` 3.5 → true at 3.5; false at 40 (`breakNudgeLength` passed).
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`IsDragged` and `standard` are undefined).
- [ ] **Step 3: Implement the guards, specs and standard tree; move the brain's state into `facts`.**
  - **Inputs:** every input method writes `facts` exactly as it writes the private fields today. `noteKey` calls `facts.breaks.noteKey(at:lastKeyAt:)` before updating `lastKeyAt`.
  - **Tick:** `tick` replaces `computeMood(at:)` with `tree.select(current: mood, facts: &facts, at: t)`.
  - **Removed:** delete `computeMood`, `updateBreak` and the moved fields.
  - **Unchanged for now:** keep the rest of `tick` (wake/sleep effects, idle scheduling, gaze) as is.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: `** TEST SUCCEEDED **`, with all golden cases passing.
- [ ] **Step 5: Commit.**

  `git add CatKit CatKitTests && git commit -m "refactor(behavior): brain selects its mood from the standard transition table"`

---

### Task 4: Brain strategies (lifecycle, idle actions, gaze, flags)

**Files:**
- Modify: `CatKit/Behavior/CatBrain.swift`, `AsleepState.swift` (adds `AsleepLifecycle`), and the leaf and branch spec files (brain fields)
- Test: `CatKitTests/BehaviorStrategyTests.swift`

**Interfaces:**
- **Consumes:** Task 2's protocols and common strategies, and Task 3's specs.
- **Produces:**
  - **`AsleepLifecycle: StateLifecycle`:**
    - `didEnter` sets `facts.asleepSince = t` and returns `[.cancelCurrentAction, .releaseAllHolds]`.
    - `willExit` picks `.startle` if `lastKeyAt > since || lastKeyboardAt > since` (where `since = asleepSince ?? t`), otherwise `.gentleWake`. It sets `asleepSince = nil` and returns `[.reactFirst(reaction), .rescheduleIdleActions]`.
    - `redirect(forced:)` returns `.idle` (and sets `asleepSince = nil`) when the action isn't `.wave`, otherwise `nil`.
  - **Spec fields:**
    - `.asleep`: `lifecycle: AsleepLifecycle()`
    - `.typing`, `.coveringEyes`, `.dragged`: `idleActions: HoldOffIdleActions(cancelsCurrent: true)`
    - `.petting`: `PausedIdleActions()`
    - `.resting`: `SpontaneousIdleActions(alwaysSleepy: false)`
    - `.drowsy`: `SpontaneousIdleActions(alwaysSleepy: true)`
    - `.typing`: `gaze: LookAtLastKey()`, `showsFocus: true`
    - `.attending`: `LookAtUser()`
    - `.coveringEyes`: `LookNowhere()`
    - `.resting`: `FollowPointer()`
    - `.petting`: `purrs: true`

    Everything else inherits from the root.

- [ ] **Step 1: Write the failing tests.**
  - **`asleepExitChoosesStartleAfterAKey`:** facts with `asleepSince = 10`, `lastKeyAt = 12` → `willExit` returns `[.reactFirst(.startle), .rescheduleIdleActions]` and `asleepSince == nil`.
  - **`asleepExitIsGentleWithoutKeys`:** `lastKeyAt = 2` → `.gentleWake`.
  - **`forcedNonWaveWakesToIdle`:** `redirect(forced: .groom)` is `.idle`; `redirect(forced: .wave)` is `nil`.
  - **`spontaneousIdleActionsRespectTheClock`:** `clock.nextActionAt = 5` → `nil` at t = 4; non-nil at t = 5, with `clock.actionUntil == 5 + action.duration`.
  - **`holdOffPushesNextActionOut`:** `nextActionAt = 2` → after `tick` at t = 3, `nextActionAt == 7`.
  - **`resolvedBrainStrategiesMatchToday`:** for each of the 8 leaves, the resolved gaze type, idle strategy type, `purrs` and `showsFocus` equal the table above.
  - **`fallAsleepAndForcedWaveSameTick`** (Review Focus 1): brain with `sleepDelay 6`; ⇧ down (`flagsChanged`) at 0; `force(.wave)`; `tick(at: 6.0)`. Expect `mood == .asleep`, `startedAction == .wave`, a `.release(_, code: .shift)` in `pawCommands`, and neither `.startle` nor `.gentleWake`.
  - **`forcedActionWhileNappingWakesToIdleWithoutReaction`** (Review Focus 1): `napNow(at: 1)`; tick 1 and 2 (expect `.asleep`); `force(.groom)`; `tick(at: 2.1)`. Expect `mood == .idle`, `startedAction == .groom`, and `reactions` empty.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`AsleepLifecycle` is undefined).
- [ ] **Step 3: Implement the strategies and specs, then rewrite `tick` to delegate.** In this order:
  1. `select`.
  2. If the mood changed: run `willExit` effects (previous state), then `didEnter` effects (new state).
  3. If `resolved(next).idleActions.cancelsCurrentAction`: `idle.actionUntil = -.infinity`.
  4. If an action was forced: apply `redirect`, then run today's forced-action bookkeeping. Otherwise: `var clock = facts.idle; started = resolved(next).idleActions.tick(&clock, scheduler: &scheduler, facts: facts, at: t); facts.idle = clock`. The local copy avoids overlapping access to `facts`.
  5. `mood = next`.
  6. Build the output from `resolved(next)`: `gaze`, `inZone && showsFocus`, `purrs`.

  **Executing effects:**
  - `.reactFirst` → `pendingReactions.insert(_, at: 0)`
  - `.cancelCurrentAction` → `actionUntil = -.infinity`
  - `.releaseAllHolds` → `releaseAllHolds()`
  - `.rescheduleIdleActions` → `nextActionAt = t + scheduler.interval(bedtime:)`

  Delete `gaze(for:)` and every `CatMood` comparison in `tick`.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: `** TEST SUCCEEDED **`, with all golden cases passing.
- [ ] **Step 5: Commit.**

  `git add CatKit CatKitTests && git commit -m "refactor(behavior): brain delegates enter/exit, idle actions, gaze and flags to state strategies"`

---

### Task 5: Animator strategies (pose, life profile, animation lifecycle)

**Files:**
- Modify: `CatKit/Animation/CatAnimator.swift`, every leaf file (adds its `PoseStrategy` and `life`/`animation` fields), `RootBranch.swift`
- Test: `CatKitTests/BehaviorStrategyTests.swift`

**Interfaces:**
- **Consumes:** `PoseStrategy`, `PoseContext`, `LifeProfile`, `AnimationLifecycle`, `CatBehaviorTree.resolved`.
- **Produces:**
  - **Pose strategies,** each holding the values from today's `basePose()` switch, verbatim: `TypingPose`, `DrowsyPose`, `AsleepPose`, `PettingPose`, `CoveringEyesPose`, `BreakNudgePose`, `DraggedPose`. `.idle` inherits `NeutralPose`.
  - **`life` fields:**
    - `.asleep`: `LifeProfile(breathScale: 1.25, breathPeriod: 4.3, sleepDetails: true, blinks: false, eyeHalfLife: 0.25, bodyHalfLife: 0.35, freePawHalfLife: 0.25, tailSway: 0.04, zzzAfter: 1.2, anticipatesGrab: false)`
    - `.petting`: `LifeProfile(breathScale: 1.3, purrTremble: true, kneadAfter: 2.5)`
    - `.coveringEyes`: `LifeProfile(blinks: false)`
    - `.dragged`: `LifeProfile(anticipatesGrab: false)`
  - **`animation` fields:**
    - `.typing`, `.coveringEyes`, `.dragged`: `AnimationLifecycle(clearsIdleClipsOnEnter: true)`
    - `.asleep`: `(clearsIdleClipsOnEnter: true, clipOnEnter: .settleToSleep)`
    - `.breakNudge`: `(clearsIdleClipsOnEnter: true, clipOnEnter: .bigStretch)`
    - `.petting`: `(clipsClearedOnExit: [.knead])`
  - **`CatAnimator`:** `init(layout:geometry:tree: CatBehaviorTree = .standard)`, with a stored `state: ResolvedState` refreshed only in `moodChanged`.

- [ ] **Step 1: Write the failing tests.**
  - **`posesMatchTodayForEveryLeaf`:** for each leaf, `resolved(leaf).pose.basePose(PoseContext(layout: .standard, now: 1.25, inZone: false))` equals the values today's `basePose` produced. Use explicit expected values for at least `eyeOpen`, `headOffset.dy`, `earL` and the two paws, copied from the switch. Also check `.typing` with `inZone: true` (`pupil 0.18`, `eyeOpen 0.9`).
  - **`lifeProfilesMatchToday`:** the resolved `life` of each leaf equals the values above; `.idle`, `.typing`, `.drowsy` and `.breakNudge` equal `LifeProfile()`.
  - **`animationLifecyclesMatchToday`:** as above.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`TypingPose` is undefined).
- [ ] **Step 3: Implement the strategies and specs; rewrite `CatAnimator` to use `state`.**
  - **`moodChanged`:** in this order:
    1. if `state.animation.clearsIdleClipsOnEnter`, remove idle clips and `.knead`;
    2. remove each of `old.animation.clipsClearedOnExit`;
    3. start `clipOnEnter`.
  - **`step`:** the 11 mood checks (kneading, ⌥ anticipation, spring half-lives, breathing scale and period, sleep sighs and ear flicks, whisker tremble, tail sway, "z"s, free-paw half-life, blinks) read `state.life`. `basePose` calls `state.pose.basePose(...)`.
  - **Arithmetic:** keep `breathAmp = state.life.breathScale * motion` (multiplication order matches today's products bit for bit).
  - **Removed:** delete `basePose()`'s switch.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: `** TEST SUCCEEDED **`, with all golden cases passing.
- [ ] **Step 5: Commit.**

  `git add CatKit CatKitTests && git commit -m "refactor(behavior): animator takes pose, life profile and entry/exit clips from the state tree"`

---

### Task 6: View frame rate and menu status text

**Files:**
- Modify: `CatKit/View/CatView.swift`, `Catav/UI/DesignSystem.swift`, the leaf files (adds `frameRate` and `statusText`)
- Test: `CatKitTests/BehaviorStrategyTests.swift`

**Interfaces:**
- **Consumes:** `FrameRatePreference`, `ResolvedState.statusText`.
- **Produces:**
  - **`frameRate`:**
    - `.asleep`: `.sleeping`
    - `.typing`, `.petting`, `.dragged`, `.coveringEyes`: `.active`
    - others: the root's `.calm`
  - **`statusText`:**
    - `.typing`: "Typing with you"
    - `.idle`: "Keeping you company"
    - `.drowsy`: "Getting sleepy"
    - `.asleep`: "Napping"
    - `.petting`: "Purring"
    - `.coveringEyes`: "Not looking"
    - `.breakNudge`: "Time for a stretch"
    - `.dragged`: "Being carried"

    Each is wrapped in `String(localized:)`.
  - **`CatView`:** `init(…, layout:, tree: CatBehaviorTree = .standard)`, passing `tree` to the brain and animator.
  - **App side:** `CatMood.statusText` (app) becomes `CatBehaviorTree.standard.resolved(self).statusText`.

- [ ] **Step 1: Write the failing tests.**
  - **`frameRatesMatchToday`:** for each of the 8 leaves, the resolved `frameRate` equals the mapping above.
  - **`statusTextsMatchToday`:** for each of the 8 leaves, the resolved `statusText` equals the strings above.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST FAILED **` (the root defaults returned for every leaf).
- [ ] **Step 3: Implement the spec fields and update the consumers.**
  - `adjustFrameRate` builds `CAFrameRateRange(minimum:maximum:preferred:)` from `tree.resolved(mood).frameRate`.
  - Delete the last `switch` statements on `CatMood` in `CatView` and `DesignSystem`.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: `** TEST SUCCEEDED **` and `** BUILD SUCCEEDED **`.
- [ ] **Step 5: Commit.**

  `git add CatKit CatKitTests Catav && git commit -m "refactor(behavior): frame rate and menu status text come from the state tree"`

---

### Task 7: Extensibility proof, cleanup check, docs and energy

**Files:**
- Test: `CatKitTests/StateTreeTests.swift` (adds the extensibility test)
- Modify: `README.md` (Project layout: describe `CatKit/Behavior/States/` and "how to add a behavior" in five lines)

- [ ] **Step 1: Write the extensibility test.**

  **`aNewStatePlugsInWithoutTouchingOtherCode`:** a test-only leaf `CatMood("watchingCorner")` under `.awake`, with:
  - `pose`: a test strategy that sets `earL = -0.6`;
  - `frameRate: .active`;
  - `statusText: "Watching"`.

  It's inserted with `inserting(Transition(to: CatMood("watchingCorner"), when: PointerInRightEdge()), at: 8)` (just before `.idle`), where `PointerInRightEdge` holds when `facts.lastPointer?.x ?? 0 > 180`.

  The test builds `CatBrain(…, tree: custom)` and `CatAnimator(…, tree: custom)`, sends `pointer(CGPoint(x: 190, y: 50), overCat: false, at: 1)`, then ticks to 2 s. Expected:
  - `out.mood == CatMood("watchingCorner")`;
  - the animator's last pose has `earL` within 0.05 of −0.6;
  - `custom.resolved(out.mood).statusText == "Watching"`.
- [ ] **Step 2: Run it and confirm it passes.**

  Run `make test`. Expected: `** TEST SUCCEEDED **`. This test proves the existing design rather than driving new code, so it passes immediately. If it fails, the extension points are incomplete: fix them, not the test.
- [ ] **Step 3: No-switch check.**

  Run `grep -rnE "case \.(typing|idle|drowsy|asleep|petting|coveringEyes|breakNudge|dragged)\b" CatKit Catav catsnap | grep -v "/States/"`.

  Expected: no output (no `switch` on `CatMood` outside the state files; `IdleAction`'s `case .yawn` etc. don't match).
- [ ] **Step 4: Energy check.**
  1. Run `make install`, launch with `-CatavDemo typing`, and sample with `top -l 22 -s 1 -pid $(pgrep -x Catav) -stats cpu,mem`. Average the last 20 samples.
  2. Repeat with `-CatavDemo sleep`, sampling seconds 30–45.

  Expected: typing ≤ 5%, asleep ≤ 1% (the baseline was 4.6% and 0.99% under the same method).
- [ ] **Step 5: Update the README and commit.**

  `git add CatKitTests README.md && git commit -m "test(behavior): new states plug in without touching other code; docs"`
