# Phase 4: Priority Bands Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every transition states a priority from a named band, and the tree orders transitions by it. A new mode slots in by priority instead of by list position. Behavior is unchanged.

**Architecture:**
- **Priority:** `Priority` is a comparable number with named band constants and offsets.
- **Ordering:** `Transition` takes a required `priority:`. `ModeTree` sorts its transitions by priority, highest first, when it's built, so `select` keeps walking one table, now in priority order.
- **Ties:** two transitions with the same priority are a construction problem.
- **Adding:** `adding(transition:)` replaces `inserting(_:at:)`.

**Tech Stack:** Swift 6 (strict concurrency), Swift Testing, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-behavior-architecture-proposal.md` (§5.3, §10 phase 4, §15 phase 4 details)

## Global Constraints

- **Keep it simple** (user).
- **Golden fixtures stay byte-identical** (`git status --short CatKitTests/BehaviorGolden/Fixtures` prints nothing), and `make test` passes at every commit.
- **No per-tick cost change:** sorting happens once, when the tree is built.
- **Commits:** local only, on `feature/phase4-priorities`.

## Review Focus

1. **The sorted standard table equals today's order:**
   dragged → stay asleep → covering eyes → petting → break nudge → typing → asleep → drowsy → idle.

   Pinned by `standardTableOrder` and all 20 golden cases.
2. **Registration order never decides.** Transitions given in any order select by priority, and equal priorities are rejected. Pinned by `prioritiesDecideNotRegistrationOrder` and `equalPrioritiesAreAProblem`.

---

### Task 1: Priority bands

**Files:**
- Create: `CatKit/Behavior/Modes/Priority.swift`.
- Modify: `Modes/ModeTree.swift` (`Transition`, sorting, `problems`, `adding(transition:)`, remove `inserting`), `Modes/StandardTree.swift`, `README.md` ("Adding a behavior", the mode step).
- Test: `CatKitTests/ModeTreeTests.swift`, `CatKitTests/ExtensibilityTests.swift`, `CatKitTests/BehaviorStrategyTests.swift` (`standardTableOrder`), and any other test that builds `Transition`s.

**Interfaces:**
- **`Priority`:** `public struct Priority: Comparable, Hashable, Sendable, CustomStringConvertible` with:
  - `public let value: Int` and `public init(_ value: Int)`;
  - the bands: `.physical` 900, `.safety` 800, `.attention` 700, `.wellbeing` 600, `.work` 500, `.rest` 400, `.ambient` 300, `.fallback` 100;
  - `static func + (p: Priority, offset: Int) -> Priority` and `static func - (p: Priority, offset: Int) -> Priority`;
  - `description` gives the number.
- **`Transition`:** `init(from: Set<Mode> = [.cat], to: Mode, when: some Condition, priority: Priority)`, with a public `let priority`.
- **`ModeTree`:**
  - `init(specs:transitions:)` stores `transitions` sorted by priority, highest first.
  - `problems(specs:transitions:)` adds "transitions X and Y share priority P".
  - `public func adding(transition: Transition) -> ModeTree` replaces `inserting(_:at:)`, which is deleted.
- **The standard table** (the sorted order must equal today's order):

  | Transition | Priority |
  |---|---|
  | → dragged | `.physical` |
  | `from: [.asleep]` → asleep (stay asleep) | `.safety + 50` |
  | → coveringEyes | `.safety` |
  | → petting | `.attention` |
  | → breakNudge | `.wellbeing` |
  | → typing | `.work` |
  | → asleep | `.rest` |
  | → drowsy | `.ambient` |
  | → idle | `.fallback` |

- [ ] **Step 1: Write the failing tests** (`ModeTreeTests`).
  - **`prioritiesDecideNotRegistrationOrder`:** a synthetic tree given `[Transition(to: .idle, when: TestAlways(), priority: .fallback), Transition(to: .typing, when: TestAlways(), priority: .work)]`, in that order, selects `.typing` from `.idle`. Its `transitions.map(\.to)` is `[.typing, .idle]`.
  - **`equalPrioritiesAreAProblem`:** two transitions at `.work` → `ModeTree.problems(…)` is non-empty and mentions the priority.
  - **`addingATransitionSlotsInByPriority`:** `standard.adding(transition: Transition(to: .typing, when: TestNever(), priority: .ambient + 50))` puts the new row at index 7 of `transitions`, between `→ asleep` (`.rest`) and `→ drowsy` (`.ambient`).
  - **Migrations:**
    - Update `standardTableOrder` to also assert the priorities in the table above.
    - Move every `inserting(…, at: 8)` to `adding(transition:)` with `priority: .ambient - 50` (just above idle and below drowsy, the same place as at 8), and `ModeTreeTests`' `inserting(…, at: 0)` to `.physical + 50`.
    - Give every synthetic test transition an explicit priority.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`Priority` is undefined).
- [ ] **Step 3: Implement.** Sort with a stable sort by descending `priority.value`. Ties can't reach a built tree, because `problems` rejects them.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: both succeed. The fixtures are untouched.
- [ ] **Step 5: Update the README.** The mode step now reads: "add a `Transition` with a priority (a band such as `.ambient`, plus an offset if needed: higher wins) with `adding(transition:)`. No list positions." Then commit:

  `git add -A CatKit CatKitTests README.md && git commit -m "feat(behavior): transitions carry priority bands; the tree orders them, so new modes slot in without positions"`

---

### Task 2: Small cleanups carried from phase 3

**Files:** `docs/superpowers/specs/2026-12-01-behavior-architecture-proposal.md` §11 D1; `CatKitTests/ReviewFixTests.swift` (~line 195); `CatKitTests/BehaviorStrategyTests.swift` (test names); `CatKitTests/StimulusTests.swift` (test helpers).

- [ ] **Step 1: Fix the D1 wording.** In spec §11 D1, replace "with one deliberate golden re-record in phase 3" with "no golden scenario exercised it, so no re-record was needed".
- [ ] **Step 2: Remove the compiler warning** at `ReviewFixTests.swift:195` (an unnecessary `nonisolated(unsafe)`), so the test output is warning-free.
- [ ] **Step 3: Rename the two tests that still say "upkeep"** (`upkeepExpiresANapAfterAKey`, `breakDueFollowsTheUpkeptReminder`) to describe the projections' tick, for example `requestsTickExpiresANapAfterAKey` and `breakDueFollowsTheKeyboardTick`.
- [ ] **Step 4: Make the test-only helpers in `StimulusTests.swift` `private`** (`SeenStimuli`, `RecordingProjection`, and any others declared there and used only there).
- [ ] **Step 5: Run the tests.** Run `make test`, then `grep -c "warning:" build/test-build.log`. Expected: `** TEST SUCCEEDED **`, and no warnings from the project's own sources (`grep "warning:" build/test-build.log | grep -v "/DerivedData/"` prints nothing).
- [ ] **Step 6: Commit.** `git add -A docs CatKitTests && git commit -m "chore: phase 3 leftovers — D1 wording, test warning, test names, private helpers"`
