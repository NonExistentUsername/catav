# Phase 2: Traits and Animation Layers Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Modes are configured by per-key-inherited **traits**, and the 425-line animator becomes a catalog-defined pipeline of 13 small **layers**. Behavior is bit-for-bit unchanged until the final, deliberate random-stream split (decision D2).

**Architecture:**
- **Traits.** A `Trait` is a small value type whose type is its key, with a `standard` default. A `ModeSpec` lists only the traits that differ from its parent, and resolution merges them from the root down, one key at a time.
- **Layers.** `AnimationLayer` has four default-empty methods: `enter`, `receive`, `pawLanded` and `apply`. The animator only orchestrates: it calls the layers in catalog order and broadcasts paw landings to them.
- **Reading traits.** Layers and the brain read their traits when a mode begins, never per frame.

**Tech Stack:** Swift 6 (strict concurrency), Swift Testing, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-behavior-architecture-proposal.md` (§5.3–5.4, §10 phase 2, §11 D2, §13 phase 2 details)

## Global Constraints

- **Keep it simple** (user): plain value types, default-empty protocol methods, no new engines, no helpers nobody calls.
- **Tasks 1–4:** golden fixtures stay byte-identical (`git status --short CatKitTests/BehaviorGolden/Fixtures` prints nothing), and `make test` passes at every commit.
- **Task 5 only:** re-records the fixtures, deliberately. Brain tokens must be unchanged by it.
- **No per-frame tree or trait lookups.** Traits are read in `enter`, or when the brain's or view's mode changes.
- **Public API of `CatAnimator`, `CatBrain` and `CatView` stays the same** except for the renames in Task 1.
- **Every layer and trait type is `Sendable`.**
- **Code moved out of `CatAnimator.swift@b504d1d` moves verbatim:** same expressions, in the same order within each layer.
- **Commits:** local only, on branch `feature/phase2-traits-layers`.

## Review Focus

1. **Random-draw order.** It must stay identical in Tasks 2–4: clip mirror draws (enter, then activity, then gestures), then sigh, then ear flick, then blink. Pinned by all 20 golden cases.
2. **Paw landings.** A landing during command handling (a retarget) must bump the head and kick the tail in the same frame. A landing during the paws step must take effect from the next frame. Pinned by the golden cases `typing`, `zone` and `shortcutHold`, and by `landingBumpsTheHeadAndKicksTheTail` (Task 3).
3. **Per-key inheritance.** A child that sets one trait keeps its parent's other traits; for example, petting's breathing doesn't drop a parent's smoothing. Pinned by `traitsInheritPerKey` (Task 2).
4. **A custom catalog without a paws layer, or with an extra layer.** It must not crash, and `pressedKeys`/`landedKeys` stay empty without paws. Pinned by `aCatalogWithoutPawsStillAnimates` (Task 3) and `aNewLayerAndTraitPlugIn` (Task 4).
5. **Reduce Motion toggled between frames.** It must take effect on the next frame in every layer that reads it (breathing, purr, bump, posture, tail, landing kick). Pinned by the golden case `togglesMidState`.

---

## File structure

| File | Responsibility |
|---|---|
| `CatKit/Behavior/Modes/Trait.swift` | `Trait`, `Traits` (typed bag, per-key merge) |
| `CatKit/Behavior/Modes/ModeTraits.swift` | Brain and presentation traits: `UsesLifecycle`, `UsesActivities`, `UsesGaze`, `UsesPose`, `Purrs`, `ShowsFocus`, `StatusText` (`FrameRatePreference` and `AnimationLifecycle` conform where they're declared) |
| `CatKit/Animation/AnimationLayer.swift` | `AnimationLayer`, `AnimationContext`, `AnimationFrame`, `PawLanding`, `LayerSpec` (named factory), `LayerSpec.standard` |
| `CatKit/Animation/Layers/<Name>Layer.swift` (13) | One layer each, with the traits it reads |
| `CatKit/Animation/CatAnimator.swift` | Orchestration only (about 80 lines) |

---

### Task 1: Finish the vocabulary (rename only)

**Files:** `CatKit/`, `Catav/`, `catsnap/`, `CatKitTests/` (not docs, not fixtures).

| Old | New |
|---|---|
| `StateLifecycle` | `ModeLifecycle` |
| `ModeTree(states:transitions:)`, `ModeTree.states`, `problems(states:transitions:)`, private `resolvedStates` | `ModeTree(specs:transitions:)`, `.specs`, `problems(specs:transitions:)`, `resolvedModes` |
| `ActivityClock.actionUntil`, `.nextActionAt` | `.activityUntil`, `.nextActivityAt` |
| `ActivityStrategy.cancelsCurrentAction`, `BrainEffect.cancelCurrentAction` | `.cancelsCurrentActivity`, `.cancelCurrentActivity` |
| Parameter names: `force(_ action:)`, `play(_ action:)`, `redirect(forced action:)`, `CatPreview.action`, `OnboardingView`'s `action:` | `activity` |
| Problem messages "duplicate state", "… state …" | "mode" |

Unchanged: CoreAnimation names (`CATransaction`, `noActions`, `setDisableActions`), `reactionsEnabled`, the golden scenario names, and test function names.

- [ ] **Step 1: Rename.** Then run `make test && make build`. Expected: `** TEST SUCCEEDED **` (176 tests) and `** BUILD SUCCEEDED **`. `git status --short CatKitTests/BehaviorGolden/Fixtures` prints nothing.
- [ ] **Step 2: Leftover check.** Run `grep -rnE "StateLifecycle|nextActionAt|actionUntil|cancelsCurrentAction|cancelCurrentAction|resolvedStates|\(states:" CatKit Catav catsnap CatKitTests`. Expected: no output.
- [ ] **Step 3: Commit.** `git commit -am "refactor: finish behavior vocabulary — ModeLifecycle, specs, activity clock"`

---

### Task 2: Traits

**Files:**
- Create: `Modes/Trait.swift`, `Modes/ModeTraits.swift`, `CatKit/Animation/AnimationTraits.swift` (temporary home of the animation traits; Task 3 moves each into its layer's file), `CatKitTests/TraitTests.swift`.
- Modify:
  - `ModeTree.swift`: `ModeSpec`, `ResolvedMode`, resolution, `problems`.
  - Every mode and branch file.
  - `Strategies.swift`: remove `LifeProfile`; `FrameRatePreference` and `AnimationLifecycle` conform to `Trait`.
  - `CatBrain.swift`, `CatAnimator.swift`, `CatView.swift`, `Catav/UI/DesignSystem.swift`, `BehaviorCatalog.swift` (the knead check reads `Kneading`).
  - `BehaviorStrategyTests`, `ModeTreeTests`, `ExtensibilityTests`, `CatalogTests` (move to the new spec form).

**Interfaces:**
- **Produces:**
  - **`Trait`:** `public protocol Trait: Sendable { static var standard: Self { get } }`.
  - **`Traits`:** `public struct Traits: Sendable` with:
    - `public init(_ traits: [any Trait] = [])`;
    - `public subscript<T: Trait>(_ type: T.Type) -> T { get }`, which returns the stored value, else `T.standard`;
    - `func merging(_ child: Traits) -> Traits` (internal), where the child wins per key. The key is `ObjectIdentifier(type(of: trait))`.
  - **`ModeSpec`:** `public struct ModeSpec: Sendable` with `id: Mode`, `parent: Mode?` and `traits: [any Trait]`. Its init is `public init(id: Mode, parent: Mode? = nil, traits: [any Trait] = [])`.
  - **`ResolvedMode`:** `public struct ResolvedMode: Sendable` with `path: [Mode]`, `traits: Traits`, `id` and `public subscript<T: Trait>(_ type: T.Type) -> T`.
  - **`ModeTree.problems`:**
    - drop the "root must set every field" rule;
    - add "mode X sets trait T twice".
  - **Brain and presentation traits** (`ModeTraits.swift`):
    - `UsesLifecycle(_ s: some ModeLifecycle)`: `.strategy: any ModeLifecycle`, standard `NoLifecycle()`
    - `UsesActivities(_:)`: standard `HoldOffActivities(cancelsCurrent: false)`
    - `UsesGaze(_:)`: standard `LookNowhere()`
    - `UsesPose(_:)`: standard `NeutralPose()`
    - `Purrs(_ on: Bool)`: standard `false`
    - `ShowsFocus(_ on: Bool)`: standard `false`
    - `StatusText(_ text: String)`: `.text`, standard `String(localized: "Keeping you company")`
    - `FrameRatePreference`: standard `.calm`
    - `AnimationLifecycle`: standard `AnimationLifecycle()`
  - **Animation traits** (all `Equatable`; Bool traits expose `.on`):
    - `Smoothing(eyeHalfLife: 0.07, bodyHalfLife: 0.14)`
    - `AnticipatesGrab(true)`
    - `Breathing(scale: 1, period: 3.0, sighs: false)`, with all three as defaulted init parameters
    - `EarFlicks(false)`
    - `Blinking(true)`
    - `PurrTremble(false)`
    - `TailSway(0.11)` (`.amount`)
    - `Zzz(after: nil)`
    - `Kneading(after: nil)`
    - `FreePaws(halfLife: 0.1)`

    The values shown are each type's `standard`.
  - **Mode traits** (today's values; everything else is standard):

    | Mode | Traits |
    |---|---|
    | `.awake` | none |
    | `.attending` | `UsesGaze(LookAtUser())` |
    | `.resting` | `UsesActivities(SpontaneousActivities(alwaysSleepy: false))`, `UsesGaze(FollowPointer())` |
    | `.typing` | `UsesActivities(HoldOffActivities(cancelsCurrent: true))`, `UsesGaze(LookAtLastKey())`, `ShowsFocus(true)`, `UsesPose(TypingPose())`, `AnimationLifecycle(clearsActivityClipsOnEnter: true)`, `FrameRatePreference.active`, `StatusText(String(localized: "Typing with you"))` |
    | `.idle` | `StatusText("Keeping you company")` |
    | `.drowsy` | `UsesActivities(SpontaneousActivities(alwaysSleepy: true))`, `UsesPose(DrowsyPose())`, `StatusText("Getting sleepy")` |
    | `.asleep` | `UsesLifecycle(AsleepLifecycle())`, `UsesPose(AsleepPose())`, `Breathing(scale: 1.25, period: 4.3, sighs: true)`, `EarFlicks(true)`, `Blinking(false)`, `Smoothing(eyeHalfLife: 0.25, bodyHalfLife: 0.35)`, `FreePaws(halfLife: 0.25)`, `TailSway(0.04)`, `Zzz(after: 1.2)`, `AnticipatesGrab(false)`, `AnimationLifecycle(clearsActivityClipsOnEnter: true, clipOnEnter: .settleToSleep)`, `FrameRatePreference.sleeping`, `StatusText("Napping")` |
    | `.petting` | `UsesActivities(PausedActivities())`, `Purrs(true)`, `UsesPose(PettingPose())`, `Breathing(scale: 1.3)`, `PurrTremble(true)`, `Kneading(after: 2.5)`, `AnimationLifecycle(clipsClearedOnExit: [.knead])`, `.active`, `StatusText("Purring")` |
    | `.coveringEyes` | `UsesActivities(HoldOffActivities(cancelsCurrent: true))`, `UsesGaze(LookNowhere())`, `UsesPose(CoveringEyesPose())`, `Blinking(false)`, `AnimationLifecycle(clearsActivityClipsOnEnter: true)`, `.active`, `StatusText("Not looking")` |
    | `.breakNudge` | `UsesPose(BreakNudgePose())`, `AnimationLifecycle(clearsActivityClipsOnEnter: true, clipOnEnter: .bigStretch)`, `StatusText("Time for a stretch")` |
    | `.dragged` | `UsesActivities(HoldOffActivities(cancelsCurrent: true))`, `UsesPose(DraggedPose())`, `AnticipatesGrab(false)`, `AnimationLifecycle(clearsActivityClipsOnEnter: true)`, `.active`, `StatusText("Being carried")` |

    Every status text stays wrapped in `String(localized:)`. The root `.cat` sets nothing.
  - **The brain** caches `private struct Strategies { lifecycle, activities, gaze, purrs: Bool, showsFocus: Bool; init(_ mode: ResolvedMode) }` next to `state`, refreshed wherever `state` is.
  - **The animator** (still monolithic) caches each trait it reads in `modeChanged` and at init.
  - **`CatView`** reads `[FrameRatePreference.self]` in its cached frame-rate lookup.
  - **`DesignSystem`** reads `[StatusText.self].text`.

- [ ] **Step 1: Write the failing tests in `TraitTests`.**
  - **`traitsInheritPerKey`:** a tree with `.cat` (no traits), `.awake` under `.cat` with `[Breathing(scale: 2)]`, `.typing` under `.awake` with `[Blinking(false)]`, `.idle` under `.awake` with no traits, and a single transition to `.idle`. Expect:
    - `.typing`: `[Breathing.self].scale == 2` and `[Blinking.self].on == false`;
    - `.idle`: `[Breathing.self].scale == 2` and `[Blinking.self].on == true`;
    - `.cat`: `[Breathing.self] == Breathing()`.
  - **`unsetTraitsUseTheirStandard`:** in the same tree, `.idle` has `[Zzz.self].after == nil`, `[StatusText.self].text == "Keeping you company"`, `[FrameRatePreference.self] == .calm` and `[UsesPose.self].strategy is NeutralPose`.
  - **`duplicateTraitInOneSpecIsAProblem`:** `ModeTree.problems(specs:transitions:)` is non-empty for a spec with `[Blinking(false), Blinking(true)]`.
  - **`animationTraitsMatchToday`:** for each of the 8 leaves, the resolved animation traits equal the table above, with every unlisted trait at standard. This replaces `lifeProfilesMatchToday`.

  Port the other "…MatchToday" tests in `BehaviorStrategyTests` to trait reads: brain strategies, poses, `AnimationLifecycle`, frame rates and status texts. Their expected values don't change.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`Trait` and `Breathing` are undefined).
- [ ] **Step 3: Implement.** Convert the specs, brain, animator, view and menu as described under Interfaces.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: both succeed. The fixtures are untouched.
- [ ] **Step 5: Commit.** `git add -A CatKit Catav CatKitTests && git commit -m "refactor(behavior): modes are configured by per-key inherited traits"`

---

### Task 3: The animator as a pipeline of layers

**Files:**
- Create: `CatKit/Animation/AnimationLayer.swift`; 13 files in `CatKit/Animation/Layers/`; `CatKitTests/AnimationLayerTests.swift`.
- Modify: `CatAnimator.swift` (orchestration only); `BehaviorCatalog.swift` and `StandardCatalog.swift` (add `layers`); delete `AnimationTraits.swift` once each trait has moved into its layer's file.

**Interfaces:**
- **Consumes:** Task 2's traits.
- **Produces:**
  - **`PawLanding`:** `public struct PawLanding: Sendable, Equatable { public let paw: Paw; public let code: KeyCode }`.
  - **`AnimationContext`:** `public struct AnimationContext: Sendable`. The animator owns it and keeps it across frames. Its fields:
    - `now: TimeInterval`
    - `dt: CGFloat`: today's clamped `dtf`
    - `layout: CatLayout`
    - `geometry: KeyboardGeometry`
    - `reduceMotion`, `anticipatingGrab`, `inZone: Bool`
    - `modeSince: TimeInterval`
    - `rng: SplitMix64`: the shared stream, `SplitMix64(seed: 0xCA7)`; removed in Task 5
    - `landings: [PawLanding]`: appended by the paws layer, drained by the animator
    - `var motion: CGFloat { reduceMotion ? 0.5 : 1 }`
  - **`AnimationFrame`:** `public struct AnimationFrame: Sendable`, fresh each frame. Its fields:
    - `pose: Pose` (starts as `Pose(layout:)`)
    - `restPaws: [Paw: CGPoint]`
    - `pawPulls: [Paw: (point: CGPoint, weight: CGFloat)]`
    - `landBump: [Paw: CGFloat]`
    - `pressedKeys: [KeyCode]`, `landedKeys: [KeyCode]`
  - **`AnimationLayer`:** `public protocol AnimationLayer: Sendable` with four methods, all mutating, all with default empty implementations:
    - `enter(_ mode: ResolvedMode, from previous: ResolvedMode, _ ctx: inout AnimationContext)`
    - `receive(_ output: BrainOutput, _ ctx: inout AnimationContext)`
    - `pawLanded(_ landing: PawLanding, _ ctx: inout AnimationContext)`
    - `apply(_ frame: inout AnimationFrame, _ ctx: inout AnimationContext)`
  - **`LayerSpec`:** `public struct LayerSpec: Sendable { public let name: String; public let make: @Sendable (CatLayout, BehaviorCatalog) -> any AnimationLayer }`, plus `public static let standard: [LayerSpec]`, in the order below.
  - **`BehaviorCatalog`:**
    - gains `public let layers: [LayerSpec]`;
    - the init gains `layers: [LayerSpec] = LayerSpec.standard`;
    - `with(modes:)` and `adding(_:clip:)` keep the layers;
    - `public func adding(layer: LayerSpec, before name: String) -> BehaviorCatalog`;
    - `problems(...)` gains a `layers:` parameter (default `LayerSpec.standard`) and reports duplicate layer names.
  - **The 13 layers.** Each struct holds its state and cached traits, and moves today's code verbatim from `CatAnimator.swift@b504d1d`:

    | # | name | Struct | Reads | Code it takes over (line numbers in `b504d1d`) |
    |---|---|---|---|---|
    | 1 | `modePose` | `ModePoseLayer` | `UsesPose`, `Smoothing`, `AnticipatesGrab` | 57–59, 65, 99 (smoothing springs); 126–137 and 349–351 (base pose, grab, springs). Writes `frame.restPaws` |
    | 2 | `clips` | `ClipLayer` | `AnimationLifecycle`, `Kneading` | 49–55, 64; `enter`: 342–346; `receive`: 118–119, then the knead check 123; `apply`: 139–145 and 389–424 (writes `frame.pawPulls`); `start`: 381–387 (mirror draw from `ctx.rng`) |
    | 3 | `breathing` | `BreathingLayer` | `Breathing` | 148–149, the sigh lines of 151–155, and 159; 74–75 |
    | 4 | `earFlicks` | `EarFlickLayer` | `EarFlicks` | the flick lines 153 and 156–157; 72–73 |
    | 5 | `purr` | `PurrLayer` | `PurrTremble` | 162 |
    | 6 | `gaze` | `GazeLayer` | none | 66–67, 70; `receive`: 353–365; `apply`: 164–173 |
    | 7 | `landBump` | `LandBumpLayer` | none | 71; `pawLanded`: 330; `apply`: 174–182 (writes `frame.landBump`) |
    | 8 | `blink` | `BlinkLayer` | `Blinking` | 89–90; `apply`: 184 and 367–377 (`blinkFactor` receives the unclamped `eyeOpen`, as today) |
    | 9 | `limits` | `LimitsLayer` | none | 185–190 and 211 |
    | 10 | `posture` | `PostureLayer` | none | 68–69, 76–78, 87; `receive`: 274 and 277–282 for each `.press`; `apply`: 192–202 |
    | 11 | `tail` | `TailLayer` | `TailSway` | 79–80 and 104–106 (pre-roll in init); `pawLanded`: 332; `apply`: 204–208 |
    | 12 | `zzz` | `ZzzLayer` | `Zzz` | 210 |
    | 13 | `paws` | `PawsLayer` | `FreePaws` | 23–47, 61–63, 100–103; `receive`: resets `landedKeys`, then 269–321 minus the posture lines; `land`: 323–329 (appends `PawLanding(paw: <the landing arm's paw>, code:)` to `ctx.landings`); `apply`: 213–261. Writes `frame.pressedKeys` and `frame.landedKeys` |

  - **`CatAnimator.step`:**
    1. Update `ctx`: `now`, `dt`, `reduceMotion`, `anticipatingGrab` and `geometry`.
    2. If the mode changed: resolve it, set `ctx.modeSince = now`, and call `enter` on every layer.
    3. Set `ctx.inZone`.
    4. Call `receive` on every layer, then broadcast `ctx.landings` to every layer's `pawLanded` and clear them.
    5. Build `AnimationFrame` and call `apply` on every layer in order, then broadcast the landings again.
    6. Publish `pose`, `pressedKeys` and `landedKeys` from the frame.
  - **Init:** builds the layers from `catalog.layers`, then calls `enter(idle, from: idle)` on every layer so each one caches its traits.

- [ ] **Step 1: Write the failing tests in `AnimationLayerTests`.**
  - **`standardLayerOrder`:** `BehaviorCatalog.standard.layers.map(\.name) == ["modePose","clips","breathing","earFlicks","purr","gaze","landBump","blink","limits","posture","tail","zzz","paws"]`.
  - **`breathingFollowsItsTrait`:** a `BreathingLayer` entered with a mode carrying `[Breathing(scale: 2, period: 4)]`, applied at `now = 1` with `reduceMotion = false`, gives `frame.pose.breath` within 1e-9 of 2.
  - **`zzzShowsAfterItsDelay`:** a `ZzzLayer` with `Zzz(after: 1)` and `modeSince = 0` gives `pose.zzz == false` at 0.9 and `true` at 1.1.
  - **`blinkingOffNeverBlinks`:** a `BlinkLayer` with `Blinking(false)`, applied every 1/30 s for 10 s to a frame with `eyeOpen = 1`, always leaves `eyeOpen == 1`, and `ctx.rng` is unchanged (compare `next()` with a fresh `SplitMix64(seed: 0xCA7)`).
  - **`landingBumpsTheHeadAndKicksTheTail`:**
    - A `LandBumpLayer`: after `pawLanded(PawLanding(paw: .left, code: .a))`, one `apply` gives `frame.landBump[.left]! > 0.9` and `frame.pose.headOffset.dy > 0.3`.
    - A `TailLayer`: after `pawLanded`, its `apply` changes `frame.pose.tailAngles` compared with the same layer without the landing.
  - **`aCatalogWithoutPawsStillAnimates`:** build a catalog of `LayerSpec.standard` minus `"paws"` with the full `BehaviorCatalog` init, and a `CatAnimator(geometry: .make(.ansi), catalog:)` from it. Step 90 frames at 1/30 s of `.typing` outputs, with a `.press(.left, target: …, hold: false, isReturn: false, code: .a)` command every 10th frame (built as in `AnimatorTests.output`). It doesn't crash, `pressedKeys` and `landedKeys` stay empty, and the pose's `breath` still changes.
  - **`duplicateLayerNamesAreAProblem`:** `BehaviorCatalog.problems(…, layers: LayerSpec.standard + [LayerSpec.standard[0]])` is non-empty.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`LayerSpec` is undefined).
- [ ] **Step 3: Implement.** Write the layers, then the orchestration. Move each animation trait from `AnimationTraits.swift` into the file of the layer that reads it, and delete the empty file.
- [ ] **Step 4: Run the tests and confirm they pass.**
  - Run `make test && make build`. Expected: both succeed, with all 20 golden cases.
  - `git status --short CatKitTests/BehaviorGolden/Fixtures` prints nothing.
  - `wc -l CatKit/Animation/CatAnimator.swift` is under 130.
- [ ] **Step 5: Commit.** `git add -A CatKit CatKitTests && git commit -m "refactor(animation): the animator is a catalog-defined pipeline of 13 layers"`

---

### Task 4: Extensibility proof, docs and speed

**Files:** `CatKitTests/ExtensibilityTests.swift`, `README.md`.

- [ ] **Step 1: Write the test.**

  `aNewLayerAndTraitPlugIn` uses two test-only types:
  - `struct HeadDip: Trait, Equatable { var amount: CGFloat; static let standard = HeadDip(amount: 0) }`;
  - `struct HeadDipLayer: AnimationLayer`, which caches `mode[HeadDip.self]` in `enter`, and in `apply` does `frame.pose.headOffset.dy += dip.amount`.

  **Setup:**
  - Mode tree: standard, plus `watchingCorner` under `.awake` with `[HeadDip(amount: 2)]`, entered when `PointerInRightEdge()` holds, inserted at 8.
  - Two catalogs:
    - with: that tree plus `.adding(layer: LayerSpec(name: "headDip") { _, _ in HeadDipLayer() }, before: "paws")`;
    - without: that tree only.
  - Two `TestCat`s, one per catalog. Both receive `pointer((190, 50), at: 1)`.

  **Expect:**
  - at `run(until: 0.5)`, while idle, the two poses' `headOffset.dy` differ by less than 1e-9;
  - at `run(until: 2)`, in `watchingCorner`, they differ by 2 ± 1e-9.

  Run `make test`. Expected: `** TEST SUCCEEDED **`. This proves the design; if it fails, fix the extension point.
- [ ] **Step 2: Mutation check.**
  1. Temporarily make `HeadDipLayer.enter` ignore the trait (keep `amount = 0`) and run `make test`. Expected: `aNewLayerAndTraitPlugIn` fails.
  2. Revert.
- [ ] **Step 3: Speed check (Debug, same method as the state-tree work).**
  1. Add a temporary uncommitted benchmark test: best of 15, µs per `brain.tick + animator.step` frame, on the golden scenarios `zone`, `bedtimeIdle`, `petting` and `idleLong`.
  2. Run it here and in a temporary worktree at `b504d1d`; record both in the ledger.
  3. Remove the benchmark and the worktree.

  Expected: HEAD is within 10% of `b504d1d` in every scenario. If not, remove per-frame dictionary allocations from `AnimationFrame`.
- [ ] **Step 4: Update the README.**
  - **"Adding a behavior":**
    - a mode is a list of traits (only those that differ from its parent);
    - a new kind of motion is a layer plus, if it varies by mode, its own `Trait`, added to the catalog with `adding(layer:before:)`.
  - **Project layout:** add `CatKit/Animation/Layers/`.
- [ ] **Step 5: Commit.** `git add -A CatKitTests README.md && git commit -m "test(animation): a new layer and trait plug in without touching other code; docs"`

---

### Task 5: Per-layer random streams (decision D2) with one deliberate re-record

**Files:** `ClipLayer.swift`, `BreathingLayer.swift`, `EarFlickLayer.swift`, `BlinkLayer.swift`, `AnimationLayer.swift` (remove `rng` from `AnimationContext`), `AnimationLayerTests.swift`, `CatKitTests/BehaviorGolden/Fixtures/*`.

- [ ] **Step 1: Write the failing test.** `blinksDoNotDependOnClipMirroring`: two `TestCat`s; one gets `play(.lookAround, at: 0.5)` and the other doesn't.
  - **Why this isolates the random stream:** `lookAround`'s clip mirrors at random and doesn't touch the eyes. Up to 10 s, neither cat's other activity moves the eyes: the unforced cat's `tailCurl` at 4 s only moves the tail, and the forced cat's next activity comes after 11 s. So a difference in `eyeOpen` can only come from the mirror draw shifting the blink draws.
  - **Expect:** `eyeOpen` is equal (within 1e-9) at every frame from 0 to 10 s.
  - Run `make test`. Expected: fails today, because one shared stream means the mirror draw shifts every later blink.
- [ ] **Step 2: Implement.**
  - Each of the four layers owns `private var rng: SplitMix64`, seeded with a fixed constant:
    - clips `0xC11B5`
    - breathing `0xB4EA7`
    - earFlicks `0xEA4F1`
    - blink `0xB11C4`
  - Remove `AnimationContext.rng`.
- [ ] **Step 3: Check that brain outputs are unchanged, then re-record on purpose.**
  1. `cp -R CatKitTests/BehaviorGolden/Fixtures /tmp/golden-before`.
  2. `make golden-record`.
  3. Compare every scenario's tokens 0 to the `purring` flag (mode, activity, gestures, paw commands, gaze, inZone, purring) between `/tmp/golden-before` and the new fixtures with a short Python script. Expected: identical in all 20 scenarios. Only pose tokens differ.
  4. Run `make test`. Expected: `** TEST SUCCEEDED **`.
- [ ] **Step 4: Commit.**

  `git add -A CatKit CatKitTests && git commit -m "feat(animation): each layer draws from its own random stream (D2); golden traces re-recorded on purpose — brain outputs unchanged, only pose timing of blinks, sighs, flicks and mirroring moves"`
