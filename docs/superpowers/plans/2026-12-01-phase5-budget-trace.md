# Phase 5: Attention Budget, Decision Trace, Scale Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prepare the cat for hundreds of behaviors:
- gestures carry a priority;
- an attention budget keeps ambient reactions from making the cat needy;
- a decision trace explains every choice;
- a Release benchmark proves 500 extra behaviors stay within the per-frame budget.

Standard behavior is unchanged.

**Architecture:**
- **Gestures:** `Gesture` gains `priority`.
- **The brain's gate:** when a reaction rule returns a gesture at `.ambient` or below, the brain passes it through an `AttentionBudget`, a `BrainFacts` field: no ambient gestures while typing, and at most three in a burst, refilled one every 20 s.
- **Tracing:** when tracing is on, the brain appends `Decision`s to `BrainOutput.decisions`; `catsnap --trace` prints them.
- **Benchmark:** a benchmark test runs only under `make bench`.

**Tech Stack:** Swift 6 (strict concurrency), Swift Testing, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-behavior-architecture-proposal.md` (§5.3, §8, §10 phase 5, §16 phase 5 details)

## Global Constraints

- **Keep it simple** (user).
- **Golden fixtures stay byte-identical** (`git status --short CatKitTests/BehaviorGolden/Fixtures` prints nothing), and `make test` passes at every commit.
- **Tracing off costs nothing:** `decisions` stays empty and no strings are built.
- **Commits:** local only, on `feature/phase5-budget-trace`.

## Review Focus

1. **The budget only touches ambient reaction gestures.** Lifecycle gestures (startle, gentle wake), activities, and rule gestures above `.ambient` are never held back. Pinned by `onlyAmbientReactionsAreBudgeted` and all 20 golden cases.
2. **The refill is time-based and capped.** A long quiet period gives at most 3 tokens, never more. Pinned by `budgetRefillsOnePerTwentySecondsUpToThree`.
3. **The trace matches what happened.** Each mode change in the output has exactly one `modeChanged` decision, naming the winning transition. Pinned by `traceExplainsModeChanges`.

---

### Task 1: Gesture priority and the attention budget

**Files:**
- Modify: `CatKit/Behavior/Gesture.swift`, `CatKit/Behavior/Modes/BrainFacts.swift`, `CatKit/Behavior/CatBrain.swift`.
- Create: `CatKit/Behavior/Reactions/AttentionBudget.swift`.
- Test: `CatKitTests/AttentionBudgetTests.swift`.

**Interfaces:**
- **`Gesture`:** `init(name: String, clip: ClipID, priority: Priority = .work)`, with `public let priority: Priority`. The standard gesture files stay unchanged, at the default `.work`.
- **`AttentionBudget`:** `public struct AttentionBudget: Sendable, Equatable` with:
  - `public static let capacity = 3.0` and `public static let refillEvery: TimeInterval = 20`;
  - `public private(set) var tokens: Double`, starting at `capacity`;
  - `lastRefill: TimeInterval` (starting at `-infinity`, treated as full);
  - `public mutating func spend(at t: TimeInterval) -> Bool`:
    1. refill to `min(capacity, tokens + (t - lastRefill) / refillEvery)`, then set `lastRefill = t`;
    2. if `tokens >= 1`, subtract 1 and return true; otherwise return false.
- **`BrainFacts`:** gains `public var attention = AttentionBudget()`.
- **`CatBrain`:** a gesture from a rule, whether from `react` or `tick`, with `priority <= .ambient` plays only if:
  - the person is not typing: `t - facts.lastKeyAt >= CatBrain.typingWindow`;
  - and `facts.attention.spend(at: t)` returns true.

  Otherwise it's dropped. Check typing first, so a typing hold-back doesn't spend a token. Lifecycle gestures (`.gestureFirst`) bypass the budget.

- [ ] **Step 1: Write the failing tests in `AttentionBudgetTests`.** They use a test rule that returns `Gesture(name: "nudge", clip: .earTwitch, priority: .ambient)` on every tick, added to a catalog with `adding(reaction:clips:)`, plus `TestCat` or the brain directly.
  - **`budgetRefillsOnePerTwentySecondsUpToThree`** (Review Focus 2), on a bare `AttentionBudget`:
    - spending at 0, 0, 0 succeeds three times, and a fourth at 0 fails;
    - at 19.9 it fails; at 20 it succeeds;
    - after a 1,000 s gap, exactly three spends succeed.
  - **`ambientReactionsAreThrottled`:** with the always-ambient test rule, the brain ticks at 30 fps for 61 s without typing. Exactly 6 "nudge" gestures play: one on each of the first three ticks, then one roughly every 20 s after the budget empties.
  - **`ambientReactionsWaitWhileTyping`:** with 'a' typed every 0.5 s from 0 to 10, no "nudge" plays before 11.5 (the typing window after the last key). The first one plays on the first tick at or after 11.5.
  - **`onlyAmbientReactionsAreBudgeted`** (Review Focus 1): the same rule at `.work` plays on every tick (60 s at 30 fps gives 1,801 gestures). The standard `Return` nod still plays while typing.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`AttentionBudget` is undefined, and `Gesture` has no `priority`).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: both succeed. The fixtures are untouched.
- [ ] **Step 5: Commit.** `git add -A CatKit CatKitTests && git commit -m "feat(behavior): gestures carry a priority; an attention budget keeps ambient reactions from making the cat needy"`

---

### Task 2: The decision trace

**Files:**
- Create: `CatKit/Behavior/Decision.swift`.
- Modify: `CatKit/Behavior/CatBrain.swift`, `CatKit/Behavior/Modes/ModeTree.swift` (expose the winning transition), `CatKit/Cat.swift` (`tracing` pass-through), `catsnap/main.swift` (`--trace`).
- Test: `CatKitTests/DecisionTraceTests.swift`.

**Interfaces:**
- **`Decision`:** `public enum Decision: Sendable, Equatable, CustomStringConvertible`, with these cases:
  - `.modeChanged(from: Mode, to: Mode, priority: Priority, condition: String)`, where `condition` is the condition's type name, for example "KeyedRecently";
  - `.redirected(to: Mode, by: Activity)`, for a requested activity that wakes the cat;
  - `.activityStarted(Activity, requested: Bool)`;
  - `.gesturePlayed(Gesture, by: String)`, where `by` is the rule's type name or `"lifecycle"`;
  - `.gestureHeldBack(Gesture, by: String, reason: HoldReason)`, with `public enum HoldReason: String, Sendable { case typing, budget }`.

  `description` is one short line, for example `mode idle → typing (500 KeyedRecently)` or `held back nudge (by NudgeRule): budget`.
- **`ModeTree`:** `public func winningTransition(current: Mode, facts: BrainFacts, at t: TimeInterval) -> Transition?`. `select` uses it and returns `winningTransition(...)?.to ?? current`.
- **`CatBrain`:**
  - `public var tracing = false`;
  - `BrainOutput` gains `public var decisions: [Decision]` (empty when tracing is off), and the golden trace line doesn't include it;
  - decisions are recorded in the order they happen within a tick.
- **`Cat`:** `public var tracing: Bool`, which forwards to the brain.
- **`TestCat`:** `init(…, tracing: Bool = false)`.
- **`CatView`:** `public var tracing: Bool`, which forwards to its cat, and `public var onDecision: ((TimeInterval, Decision) -> Void)?`, called for each decision of each stepped frame.
- **`catsnap`:** `--trace` sets `tracing` on the snapshot view and prints `"<t, 2 decimals>s  <decision>"` from `onDecision`.

- [ ] **Step 1: Write the failing tests in `DecisionTraceTests`.**
  - **`traceExplainsModeChanges`** (Review Focus 3): a tracing `TestCat` types "hi" from 0.5 and runs to 3. Each frame where the output mode differs from the previous frame has exactly one `.modeChanged` with the matching from and to. The idle → typing change names priority 500 and condition `"KeyedRecently"`.
  - **`traceIsEmptyWhenOff`:** the same run with tracing off has `decisions.isEmpty` in every frame.
  - **`traceShowsHeldBackGestures`:** the always-ambient test rule from Task 1 (moved to a shared test helper file if both suites need it), traced over 1 s, shows three `.gesturePlayed` decisions and then `.gestureHeldBack(…, reason: .budget)`.
  - **`traceShowsActivities`:** a tracing cat run to 5 s starts the first spontaneous activity at 4.0 and records `.activityStarted(_, requested: false)`. `play(.wave, at: 1)` records `requested: true`.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`Decision` is undefined).
- [ ] **Step 3: Implement.** Build strings only when `tracing` is true.
- [ ] **Step 4: Run the tests and confirm they pass.**
  - Run `make test && make build && xcodebuild -project Catav.xcodeproj -scheme catsnap -configuration Debug build -quiet`. Expected: all succeed. The fixtures are untouched.
  - Then run `make snap SCENARIO=typing SNAPARGS=--trace | head`. Expected: the output includes a `mode idle → typing` line.
- [ ] **Step 5: Commit.** `git add -A CatKit CatKitTests catsnap && git commit -m "feat(behavior): decision trace — why the cat changed mode, started an activity or held back a gesture; catsnap --trace"`

---

### Task 3: Scale benchmark

**Files:**
- Create: `CatKitTests/ScaleBenchmark.swift`.
- Modify: `Makefile` (a `bench` target).

**Interfaces:**
- **The benchmark:** `ScaleBenchmark`, a Swift Testing test enabled only when `ProcessInfo.processInfo.environment["CATAV_BENCH"] == "1"`, via `.enabled(if:)`. It builds two catalogs:
  - **standard:** the standard catalog;
  - **scaled:** the standard catalog plus:
    - 500 modes `Mode("m\(i)")` under `.awake`, with no traits;
    - 500 transitions to them, at `Priority(1_000 + i)` (all above the standard bands), each with a condition that reads a module fact `ScaleFact` and is never true;
    - 500 reaction rules that react only to a test stimulus `ScalePing` (never sent), with no gestures.
- **Measurement:** each catalog drives a `Cat` through the golden scenario `zone` (typing) at 30 fps, applying its stimuli. Report the best of 10 runs, as µs per frame.
- **Output:** it prints `BENCH standard X µs/frame` and `BENCH scaled Y µs/frame`, and expects `Y < 50`.
- **`make bench`:**
  1. Release `build-for-testing` with `ENABLE_TESTABILITY=YES` (scheme `Catav`, its own log file);
  2. then `CATAV_BENCH=1 xcrun xctest <Release CatKitTests.xctest>`, with the output in `build/bench.log` (use a Swift Testing filter to run only the benchmark if one works with `xctest`; otherwise run the whole bundle);
  3. prints the `BENCH` lines;
  4. fails only if the benchmark's own expectation failed (`grep` for its issue lines).

- [ ] **Step 1: Write the benchmark and the target.** Run `make test`. Expected: `** TEST SUCCEEDED **`, with the benchmark skipped (not run without the env var).
- [ ] **Step 2: Run `make bench`.** Expected: two BENCH lines, and the scaled value is under 50 µs/frame.
  - If it's over, index `reactions` and `projections` by the stimulus type they handle: add `var handles: [Any.Type]` (default "all") and keep a per-type lookup built once. Then re-run.
  - Record both numbers in the commit message.
- [ ] **Step 3: Commit.** `git add -A CatKitTests Makefile && git commit -m "test: scale benchmark — 500 extra modes, transitions and rules stay under 50 µs/frame (make bench)"`

---

### Task 4: Docs

**Files:** `docs/superpowers/specs/2026-12-01-behavior-architecture-proposal.md`, `CatKit/Behavior/Modes/Priority.swift`, `README.md`.

- [ ] **Step 1: Spec.**
  - In §5.3, mark the first-sketch band list as superseded by §15, and replace `.userDirected` with `.attention` (including §5.3's AttentionBudget item).
  - In §10, change the phase-4 row to "Priority bands (§15)" and the phase-5 row to "Attention budget, decision trace, scale benchmark (§16)".
- [ ] **Step 2: `Priority` doc comment.** Add: offsets up to ±50 stay inside a band, and larger offsets read as another band.
- [ ] **Step 3: README.**
  - Under "Adding a behavior", one line: reactions at `.ambient` priority are rate-limited by the attention budget, so the cat never gets needy.
  - Under "Developer switches", or a new "Debugging behavior" line: `make snap SCENARIO=… SNAPARGS=--trace` prints why the cat did what it did, and `make bench` runs the 500-behavior benchmark.
- [ ] **Step 4: Commit.** `git add -A docs CatKit README.md && git commit -m "docs: phase 5 — bands superseded, budget, trace and bench in the README"`
