# Phase 7: Easy-to-Add Behavior Modules (the engine) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new behavior is a short, single-folder module whose parts register in any order and are checked once. The system enforces each module's on/off switch and declared options. Today's behaviors are regrouped into feature modules, and recorded behavior stays byte-identical.

**Architecture:**
- **Fixes and simplifications first:**
  - a commands priority band;
  - clip markers announced to layers;
  - the cat's own actions as stimuli, so strategies only read facts;
  - one-declaration activities, gestures and modes;
  - one-line conditions;
  - one `Prop` type with anchors.
- **The structure:**
  - a `CatalogBuilder` that `BehaviorModule`s register into, tagging ownership;
  - `BehaviorCatalog.standard = CatalogBuilder.build([Core, Sleep, IdleLife, Petting, Reactions, BreakReminders, Popcorn])`;
  - switches act as filters by owner; options live in `BrainConfig`.

**Tech Stack:** Swift 6 (strict concurrency), Swift Testing, Core Animation, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-modular-behaviors-design.md` (approved; builder check: nothing important left)

## Global Constraints

- **Keep it simple** (user). Every new mechanism has a consumer in this phase.
- **Golden fixtures** (`CatKitTests/BehaviorGolden/Fixtures/`) stay **byte-identical at every commit**. Scenario Swift code may change to new APIs. `make test` passes at every commit.
- **Phase 7 is CatKit plus the minimal app changes needed to compile.** The app keeps its hand-written Settings screen.
- **Privacy:** stimuli carry no text (`stimuliCarryNoText` covers every new stimulus). No networking.
- **Energy:** with every switch at its default, the per-tick cost of switches is one empty-set check.
- **Switches are filters on what starts, not cancellations.** Anything in progress finishes.
- **The "only projections write facts" rule** covers module-written parts (strategies, conditions, rules, props). Engine internals keep their writes.
- **Commits:** local only, on `feature/phase7-modules`.

## Review Focus

1. **A module switched off while the cat is in its mood:** the cat leaves cleanly on the next tick, and the mood's clips are cleared as on any exit. Pinned by `sleepOffWhileAsleepWakesCleanly` (Task 8).
2. **Idle life off:** the activity picker has no candidates. It must return nothing: no crash, no fallback to the off activities, also when drowsy. Pinned by `idleLifeOffNeverPicksAnything` (Task 8).
3. **A clip restarted before it ends:** the old clip reports ended-cut, the new one reports started, and its markers fire. Pinned by `restartingAClipEndsTheOldOneCut` (Task 2).
4. **A layer anchored to a layer that a later module registers:** it resolves at build, whatever the module order. Pinned by `layerAnchoredToALaterModulesLayerResolves` (Task 4).
5. **Option values outside their declared choices** (the golden scenarios use a sleep delay of 12 s; old stored values) must round-trip unchanged. Pinned by `optionsAcceptValuesOutsideTheirChoices` (Task 8).

---

### Task 1: Commands beat moods

**Files:**
- Modify:
  - `CatKit/Behavior/Modes/Priority.swift` (`.command`, doc comment);
  - `CatKit/Behavior/Modes/Conditions.swift` (`NapInForce`);
  - `CatKit/Behavior/Modes/StandardTree.swift` (the new transition);
  - `CatKit/Modules/Popcorn/WatchingVideo.swift` (drop the `napAt` check).
- Test: `CatKitTests/BehaviorStrategyTests.swift`, `CatKitTests/ModeTreeTests.swift`.

**Interfaces:**
- **Produces:**
  - `Priority.command = Priority(750)`;
  - `public struct NapInForce: Condition` (holds when `f.napAt != nil`);
  - the standard transition `Transition(to: .asleep, when: NapInForce(), priority: .command)`.
- `SleepDue` is unchanged (nap **or** idle). It stays on the `.rest` transition and the "stays asleep" transition.

- [ ] **Step 1: Write the failing tests.**
  - **`standardTableOrder`:** expected targets become `[.dragged, .asleep, .coveringEyes, .asleep, .petting, .breakNudge, .typing, .asleep, .drowsy, .idle]`, and priorities `[.physical, .safety + 50, .safety, .command, .attention, .wellbeing, .work, .rest, .ambient, .fallback]`.
  - **`napBeatsABreakNudge`** (TestCat, `breakReminder = 3`):
    - keys every 0.5 s from 0.5 to 6 → `.breakNudge` at 7;
    - a nap at 7.5 → `.asleep` at 8.
  - **`commandTiesAreRejected`:** `ModeTree.problems` with two transitions at `.command` reports "share priority".
  - Popcorn's `napNowWinsOverWatching` stays as is.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `standardTableOrder` and `napBeatsABreakNudge` fail.
- [ ] **Step 3: Implement.** Also drop `f.napAt == nil &&` from `WatchingVideo`.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: `** TEST SUCCEEDED **`; `git status CatKitTests/BehaviorGolden/Fixtures` is clean.
- [ ] **Step 5: Commit.** `git commit -m "feat: a commands band — Nap Now beats every mood without modules knowing about it"`

---

### Task 2: Clip markers and clip events

**Files:**
- Modify:
  - `CatKit/Animation/Clips.swift` (`ClipMarker`, `Clip.markers`);
  - `CatKit/Animation/AnimationLayer.swift` (`ClipEvent`, the `clipEvent` hook, `AnimationContext.clipEvents`);
  - `CatKit/Animation/CatAnimator.swift` (deliver clip events like landings);
  - `CatKit/Animation/Layers/ClipLayer.swift` (emit events);
  - `CatKit/Modules/Popcorn/PopcornActivities.swift` (markers);
  - `CatKit/Modules/Popcorn/PopcornMotionLayer.swift` (use events, drop `heldWindow`).
- Test: create `CatKitTests/ClipEventTests.swift`; modify `CatKitTests/PopcornTests.swift`.

**Interfaces:**
- **Produces:**
  - `public struct ClipMarker: Sendable, Equatable { public let name: String; public let at: Double }`;
  - `Clip.init(id:duration:keys:loops:markers: [ClipMarker] = [])`;
  - `public enum ClipEvent: Sendable, Equatable { case started(ClipID), marker(ClipID, String), ended(ClipID, cut: Bool) }`;
  - `AnimationLayer.clipEvent(_ event: ClipEvent, _ ctx: inout AnimationContext)`, a default no-op;
  - `AnimationContext.clipEvents: [ClipEvent]`.
- **Event rules:**
  - `.started` comes when a clip starts.
  - `.marker` fires once when playback passes `at`, including across a long frame. Non-looping clips only.
  - `.ended(cut: false)` when a clip ends at its duration.
  - `.ended(cut: true)` when it's removed early by a mode's enter/exit clearing, or replaced by a restart of the same id.
  - The animator delivers queued clip events after `receive` and after `apply`, exactly as it does landings.
- **Popcorn's markers:**
  - `eatPopcorn`: `"grab"` at 0.44, `"eat"` at 0.92;
  - `refillPopcorn`: `"bottom"` at 0.45.

- [ ] **Step 1: Write the failing tests in `ClipEventTests`.** Use an animator with a test clip `"probe"` (duration 1, marker `"mid"` at 0.5) started through a forced activity.
  - **`markersFireOnceEvenWhenAFrameJumpsPastThem`:** steps at 0, 0.2 and 0.9 → exactly one `.marker(probe, "mid")`, then `.ended(probe, cut: false)` after 1.0.
  - **`aClipCutShortReportsEndedCut`:** start the probe, then switch to a mode with `clearsActivityClipsOnEnter` (typing, via a key) at 0.3 → `.ended(probe, cut: true)` and no marker.
  - **`restartingAClipEndsTheOldOneCut`** (Review Focus 3): restart the probe at 0.3 → `.ended(cut: true)`, then `.started`, then the marker at 0.8.
  - **In `PopcornTests`, `aBiteCutShortShowsNoKernel`:** video on at 0; a key at the first bite's start + 0.6 (typing clears activity clips) → no frame after the key has `holding`/`held` set.

    Until Task 6, read `held != nil`.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`ClipMarker` is undefined).
- [ ] **Step 3: Implement.**
  - ClipLayer keeps each active clip's last sampled elapsed time to detect crossings.
  - `PopcornMotionLayer` handles events:
    - shows the kernel from `"grab"` to `"eat"`, and drops it on `.ended`;
    - adds one piece to the fill from `.started(eatPopcorn)` to `"grab"`;
    - holds fill 0 from `.started(refillPopcorn)` to `"bottom"`;
    - measures the drop curve from the `.started(refillPopcorn)` delivery time.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: success, with fixtures clean. The existing `popcornMotionRefillsBehindTheKeyboardAndHoldsAKernel` still passes.
- [ ] **Step 5: Commit.** `git commit -m "feat: clip markers and clip events — layers sync to the clip actually playing"`

---

### Task 3: The cat's own actions are events; strategies read only

**Files:**
- Modify:
  - `CatKit/Behavior/Senses/Stimulus.swift` (`ActivityStarted`);
  - `CatKit/Behavior/CatBrain.swift` (send it);
  - `CatKit/Behavior/Modes/Strategies.swift`, `CommonStrategies.swift` and `ActivityEngine.swift` (read-only facts);
  - `CatKit/Modules/Popcorn/PopcornFact.swift` and `PopcornSnacking.swift`.
- Test: `CatKitTests/PopcornTests.swift`, `StimulusTests.swift`, `BehaviorStrategyTests.swift`.

**Interfaces:**
- **Produces:**
  - `public struct ActivityStarted: Stimulus, Equatable { public let activity: Activity }`. `CatBrain.tick` passes it through `receive(_:at:)` in the same tick an activity starts (forced or spontaneous), before prop sources run.
  - `ActivityStrategy.tick(_ clock: inout ActivityClock, picker: inout ActivityPicker, facts: BrainFacts, at t: TimeInterval) -> Activity?` (read-only facts again).
- **Popcorn's projection, on `ActivityStarted`** (only while a session exists):
  - **eat:** `piecesLeft -= 1`, `bites += 1`, and `nextSnackAt = t + eat.duration + (piecesLeft == 0 ? 2 : interval)`;
  - **refill:** `piecesLeft = capacity` and `nextSnackAt = t + refill.duration + 2`.
  - `interval = min(25, 8 + 1.2 * bites) * (0.85 + 0.3 * jitter)`, where `jitter` is a deterministic function of `bites` and `sessionSince` in 0..<1:

    ```swift
    static func jitter(bites: Int, session: TimeInterval) -> Double {
        let x = sin(Double(bites) * 12.9898 + session * 78.233) * 43758.5453
        return x - x.rounded(.down)
    }
    ```

- **`PopcornSnacking`** reads only:
  - its conditions: session exists, `t >= nextSnackAt`, `t >= clock.activityUntil`;
  - it returns `refillPopcorn` when `piecesLeft == 0`, else `eatPopcorn`;
  - it sets `clock.activityUntil = t + a.duration` and `clock.nextActivityAt = clock.activityUntil + 8`.

- [ ] **Step 1: Write the failing tests.**
  - **`popcornCountsOnActivityStarted`:** a `PopcornProjection` with a session, receiving `ActivityStarted(.eatPopcorn)` → `piecesLeft == 14`, `bites == 1`, and `nextSnackAt > t + 1.6`.
  - **`aVideoSessionDoesNotShiftIdlePicks`:**
    - Two `TestCat`s (`sleepDelay = 900`, fps 10), each with a pointer move every 20 s. Without them, both cats would go drowsy at 60 s, where sleepy weighting changes which activity a draw picks. Cat A gets video on at 1 and off at 20; cat B gets no video. Run both to 200 s.
    - Let `a` = A's started activities excluding popcorn's, and `b` = B's. Expect `a.count >= 3 && a == Array(b.prefix(a.count))`.
  - Add `ActivityStarted(activity: .groom)` to `stimuliCarryNoText`'s samples.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`ActivityStarted` is undefined).
- [ ] **Step 3: Implement.** Existing strategy tests go back to passing `facts()` directly.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: success, with fixtures clean; all popcorn tests pass.
- [ ] **Step 5: Commit.** `git commit -m "feat: the cat's own actions are stimuli — strategies only read facts; popcorn keeps its own pace"`

---

### Task 4: Modules and the catalog builder

**Files:**
- Create:
  - `CatKit/Behavior/Module.swift` (`ModuleID`, `BehaviorModule`);
  - `CatKit/Behavior/CatalogBuilder.swift`;
  - `CatKit/Behavior/CoreModule.swift`.
- Modify:
  - `CatKit/Behavior/BehaviorCatalog.swift` (modules, owners);
  - `CatKit/Behavior/Modes/ModeTree.swift` (`Transition.owner`);
  - `CatKit/Behavior/StandardCatalog.swift`;
  - `CatKit/Modules/Popcorn/PopcornModule.swift`.
- Test: create `CatKitTests/CatalogBuilderTests.swift`; modify `CatalogTests.swift` and `ExtensibilityTests.swift` (uses of `.core`).

**Interfaces:**
- **Produces:**
  - `public struct ModuleID: Hashable, Sendable, CustomStringConvertible { public let name: String; public init(_ name: String) }`, with `static let core` and `static let popcorn`.
  - The protocol:

    ```swift
    public protocol BehaviorModule: Sendable {
        var id: ModuleID { get }
        var title: String { get }
        var summary: String { get }
        var switchable: Bool { get }        // default true
        var enabledByDefault: Bool { get }  // default true
        func register(into catalog: inout CatalogBuilder)
    }
    ```

  - `public struct CatalogBuilder` with:
    - `add(_ mode: ModeSpec)`, `add(_ transition: Transition)`;
    - `add(_ activity: Activity, clip: ClipSpec)`, `add(clip: ClipSpec)`;
    - `add(projection: some Projection)`, `add(reaction: some ReactionRule)`;
    - `add(layer: LayerSpec)` (appends), `add(layer: LayerSpec, before: String)`, `add(layer: LayerSpec, after: String)`;
    - `add(prop: PropSpec)`, `add(propSource: some PropSource)`;
    - `public static func build(_ modules: [any BehaviorModule]) -> BehaviorCatalog` (a precondition listing every problem);
    - `public static func problems(_ modules: [any BehaviorModule]) -> [String]`.
  - **Build rules:**
    - Parts keep registration order, and module order is the global order.
    - Layer anchors resolve after every module has registered.
    - The tree is built from the collected specs and transitions, and checked once with the catalog's rules plus: duplicate module ids, an unknown layer anchor, a transition whose target no module registered.
  - `BehaviorCatalog.modules: [any BehaviorModule]`; `BehaviorCatalog.owner(of mode: Mode) -> ModuleID`; `BehaviorCatalog.owner(of activity: Activity) -> ModuleID`.
  - `Transition.owner: ModuleID` (default `.core`, set by the builder from the target mode's owner). The owners of reactions and prop sources are kept in parallel arrays inside the catalog.
  - `BehaviorCatalog`'s existing `init` and `adding(…)` stay for tests, and parts they add are owned by `.core`.
  - `CoreModule` registers today's core in today's order (everything `BehaviorCatalog.core` held).
  - `PopcornModule` becomes a `BehaviorModule` (`id: .popcorn`, title "Popcorn while watching videos").
  - `BehaviorCatalog.standard = CatalogBuilder.build([CoreModule(), PopcornModule()])`. `BehaviorCatalog.core` is removed, and tests that used it build `[CoreModule()]`.

- [ ] **Step 1: Write the failing tests in `CatalogBuilderTests`.**
  - **`partsInAnyOrderBuildTheSameCatalog`:** a test module that registers its prop source before its prop, and a transition before its mode, builds. Its catalog has the same activity names, layer names and transition targets as the same module registering in the natural order.
  - **`allProblemsAreReportedTogether`:** a module with an unknown layer anchor and a duplicate activity → `problems` holds both.
  - **`duplicateModuleIDsAreRejected`.**
  - **`layerAnchoredToALaterModulesLayerResolves`** (Review Focus 4): module A adds `"a"` after `"b"`, which module B (listed after A) adds → layers end `…, "b", "a"`.
  - **`standardIsCorePlusPopcorn`:** `standard.modules.map(\.id) == [.core, .popcorn]`, `owner(of: .watchingVideo) == .popcorn`, `owner(of: .groom) == .core`.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`CatalogBuilder` is undefined).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: success, with fixtures clean.
- [ ] **Step 5: Commit.** `git commit -m "feat: behavior modules and a catalog builder — parts in any order, checked once, every problem at once"`

---

### Task 5: One declaration per activity, gesture and mode; one-line conditions

**Files:**
- Modify:
  - `CatKit/Animation/Clips.swift` (`Clip` without an id parameter; `ClipSpec` stamps it; `ClipSpec(_ name: String, …)`);
  - `CatKit/Behavior/Activity.swift`, `Gesture.swift` (own their clip);
  - every file in `CatKit/Behavior/Activities/` and `CatKit/Behavior/Gestures/`;
  - `PopcornActivities.swift`;
  - `CatKit/Behavior/Modes/ModeTree.swift` (`Entry`, `ModeSpec.entries`);
  - every mode file and `StandardTree.swift` (entries replace the transition list);
  - `Strategies.swift` (`Condition.name`, `When`);
  - `CatBrain.swift` (trace uses `name`);
  - `CatalogBuilder.swift` and `CoreModule.swift` (`add(_ activity:)`; clips of activities, gestures and lifecycle gestures collected automatically);
  - `PopcornModule.swift`, `WatchingVideo.swift` (`When`).
- Test: `CatalogTests.swift`, `ExtensibilityTests.swift`, `ReactionTests.swift`, `ForelegTests.swift`, `ModeTreeTests.swift`, `DecisionTraceTests.swift`.

**Interfaces:**
- **Produces:**
  - `Clip.init(duration:keys:loops: = false, markers: = [])`. The `id` is set by the `ClipSpec` that builds it.
  - `ClipSpec.init(_ name: String, mirrorsRandomly: Bool = false, build:)`.
  - `Activity.init(name:weight:sleepyWeight:wakes: = true, clip: ClipSpec)`:
    - `duration` is the clip's duration on the standard layout;
    - `clip: ClipID` stays a property;
    - `clipSpec: ClipSpec` is new;
    - equality and hashing use name, duration, weights and `wakes`.
  - `Gesture.init(name:priority: = .work, clip: ClipSpec)`.
  - `CatalogBuilder.add(_ activity: Activity)` registers its clip. Gestures' clips are collected from every rule's `gestures` and every mode lifecycle's `gestures`.
  - The old `ClipID` statics remain **only** for lifecycle clips (`settleToSleep`, `knead`, `bigStretch`), which are registered with `add(clip:)`.
  - `public struct Entry: Sendable { public init(from: Set<Mode> = [.cat], when: some Condition, priority: Priority) }` and `ModeSpec.init(id:parent:traits:entries: [Entry] = [])`. `ModeTree.init(specs:transitions: = [])` adds each spec's entries as transitions to that spec (explicit `transitions` stay for tests).
  - `Condition.name: String` (default: the type name). `public struct When: Condition { public init(_ name: String, _ holds: @escaping @Sendable (BrainFacts, TimeInterval) -> Bool) }`. The decision trace prints `name`.
  - `WatchingVideo` becomes `When("WatchingVideo") { f, t in f[Popcorn.self].settled(at: t) }`, so the trace text stays `(420 WatchingVideo)`.

- [ ] **Step 1: Write the failing tests.**
  - **`anActivityIsOneDeclaration`:** `Activity(name: "chirp", weight: 1, sleepyWeight: 1, clip: ClipSpec("chirp") { _ in Clip(duration: 0.8, keys: [ClipKey(0), ClipKey(0.8)]) })` has `duration == 0.8` and `clip == ClipID("chirp")`. A builder with only it (plus core) builds, with no `add(clip:)`.
  - **`aModeCarriesItsEntries`:** a `ModeSpec` with `entries: [Entry(when: When("Always") { _, _ in true }, priority: .ambient - 50)]` appears in `tree.transitions` with that priority.
  - **`oneLineConditionsNameTheTrace`:** a tracing TestCat whose catalog has that mode records `"… (250 Always)"`.
  - **`activitiesCarryTodaysData`:** same values as today (via the new init).
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **`.
- [ ] **Step 3: Implement.** Rewrite each activity and gesture file as one declaration. Check every rewritten clip's duration and keys against today's, value for value.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: success, with fixtures clean.
- [ ] **Step 5: Commit.** `git commit -m "refactor: one declaration per activity, gesture and mode; one-line named conditions"`

---

### Task 6: One `Prop` type with anchors

**Files:**
- Modify:
  - `CatKit/Behavior/Props.swift` (`Prop`, `PropAnchor`; remove `PropSource`);
  - `CatKit/Render/PropLayers.swift` (`PropDrawing.parts`, `PropPart`; remove `PropSpec`);
  - `CatKit/Animation/Layers/PropsLayer.swift` (`PropPose.holding` replaces `held`);
  - `CatKit/Render/CatRenderer.swift` (anchors);
  - `BehaviorCatalog.swift`, `CatalogBuilder.swift`, `CatBrain.swift`;
  - `CatKit/Modules/Popcorn/PopcornBucket.swift`, `PopcornMotionLayer.swift`, `PopcornModule.swift`.
- Test: `CatKitTests/PropsTests.swift`, `PopcornTests.swift`.

**Interfaces:**
- **Produces:**
  - `public enum PropAnchor: Sendable { case scene, head, leftPaw, rightPaw }`.
  - The `Prop` protocol:

    ```swift
    public protocol Prop: Sendable {
        var id: PropID { get }
        /// nil = not shown. Pure: reads facts only.
        func state(_ facts: BrainFacts, at t: TimeInterval) -> PropState?
        @MainActor func makeDrawing(_ layout: CatLayout) -> any PropDrawing
    }
    ```

  - `@MainActor public struct PropPart { public let anchor: PropAnchor; public let layer: CALayer }`.
  - `@MainActor public protocol PropDrawing: AnyObject { var parts: [PropPart] { get }; func apply(_ pose: PropPose) }`.
  - `PropPose` has `id`, `fill`, `shown`, `drop` and `holding: Bool`.
  - **Renderer placement:**
    - **scene parts** go between the body and the keyboard;
    - **head parts** go into a container at the top of the head group, so they follow the head's transform;
    - **paw parts** go above the paws, drawn in canvas coordinates around `layout.restPawL`/`restPawR` and translated each frame by `pawTarget - restPaw`.
  - `BehaviorCatalog.props: [any Prop]` and `CatalogBuilder.add(prop: some Prop)`. The brain computes props with `props.compactMap { $0.state(facts, at: t) }`, skipping allocation when there are none.
  - **Popcorn:** `struct PopcornBucket: Prop`. Its drawing has a scene part (the bucket) and a `.leftPaw` part (the kernel, centered on `restPawL` offset by the old `heldOffset`, visible when `holding`). `PopcornMotionLayer` sets `holding` from `"grab"` to `"eat"`.

- [ ] **Step 1: Write the failing tests in `PropsTests`.**
  - **`rendererPlacesPartsAtTheirAnchors`:** a test prop with scene, head and left-paw parts.
    - With `pose.pawL.target` moved by (+10, −5), the paw part's transform translates by (10, −5).
    - With `pose.headOffset` changed, the head part's superlayer transform changes while the scene part's doesn't.
  - Update `propSourcesFeedBrainOutput`, `rendererDrawsAndHidesProps` and `catalogRejectsPropsWithoutSpecs` to the new type. The last becomes `duplicatePropIDsAreRejected`.
  - Popcorn's tests read `holding` instead of `held`.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`PropAnchor` is undefined).
- [ ] **Step 3: Implement.** Keep the bucket's art byte-for-byte: same coordinates, colors and kernel geometry. Render `make snap SCENARIO=popcorn` and compare it with the committed look (bite and refill sheets).
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: both succeed, with fixtures clean.
- [ ] **Step 5: Commit.** `git commit -m "refactor: one Prop type with anchors (scene, head, paws); the held kernel rides the paw"`

---

### Task 7: Today's behaviors regrouped into feature modules

**Files:**
- Create one folder per module, each with a `<Name>Module.swift`: `CatKit/Modules/Sleep/`, `IdleLife/`, `Petting/`, `Reactions/`, `BreakReminders/`.
- Move each module's mode, activity, gesture, rule and condition files into its folder:

  | Module | Its parts |
  |---|---|
  | Sleep | asleep, drowsy; startle, gentleWake; settleToSleep; `SleepDue`, `NapInForce`, `IdleBeyondDrowsyDelay` |
  | IdleLife | the 8 spontaneous activities |
  | Petting | petting mode; knead; `StrokeLingers` |
  | Reactions | `EnterTapRule`, `DeleteSpreeRule`; enterTap, earsFlat |
  | BreakReminders | breakNudge mode; bigStretch; `BreakDue` |

- `CoreModule` keeps: the engine; the projections; branches `cat`, `awake`, `attending`, `resting`; `idle`, `typing`, `dragged`, `coveringEyes`; landing and `LandingRule`; `wave`; all standard layers.
- Modify:
  - `StandardCatalog.swift` (the module list);
  - remove `StandardTree.swift`'s `ModeTree.standard`; callers use `BehaviorCatalog.standard.modes`;
  - `Catav/UI/DesignSystem.swift`: `statusText` reads `BehaviorCatalog.standard.modes`. This also fixes popcorn's "Watching with you", which today falls back to the root's text.
- Test: `CatalogBuilderTests.swift`, plus tests that referenced `ModeTree.standard`.

**Interfaces:**
- **Consumes:** Tasks 4–6.
- **Produces:**
  - `ModuleID.sleep`, `.idleLife`, `.petting`, `.reactions`, `.breakReminders`;
  - the module types `SleepModule`, `IdleLifeModule`, `PettingModule`, `ReactionsModule`, `BreakRemindersModule`;
  - `standard = build([CoreModule(), SleepModule(), IdleLifeModule(), PettingModule(), ReactionsModule(), BreakRemindersModule(), PopcornModule()])`.
- **Titles and summaries, verbatim:**

  | Module | Title | Summary |
  |---|---|---|
  | Sleep | "Sleep" | "Dozes off when you're away; sleepier at bedtime." |
  | Idle life | "Idle life" | "Grooms, stretches, yawns, and watches your pointer." |
  | Petting | "Petting" | "Stroke the cat by moving the pointer back and forth over its head." |
  | Reactions | "Reactions to typing" | "Ears forward when you're in the zone, flattened after a run of deletes." |
  | Break reminders | "Break reminders" | "After long stretches of typing, the cat stretches and looks at you." (`enabledByDefault: false`) |
  | Popcorn | "Popcorn while watching videos" | "Snacks beside the keyboard while a video plays." |

- **Order requirement:** IdleLife registers the 8 activities in today's order (`lookAround, earTwitch, groom, stretch, yawn, tailCurl, sitShift, slowBlink`). Projections and layers stay in Core in today's order.

- [ ] **Step 1: Write the failing test `standardIsSevenFeatureModules`.**
  - `standard.modules.map(\.id) == [.core, .sleep, .idleLife, .petting, .reactions, .breakReminders, .popcorn]`;
  - `owner(of: .asleep) == .sleep`;
  - `owner(of: .groom) == .idleLife`;
  - `owner(of: .petting) == .petting`;
  - `owner(of: .breakNudge) == .breakReminders`;
  - `owner(of: .typing) == .core`;
  - the activity names, in order, equal today's list followed by `wave`, `eatPopcorn` and `refillPopcorn`. **Ruling:** `wave` may move to Core's position. It has weight 0, so no random draw changes.
- [ ] **Step 2: Run the test and confirm it fails.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`SleepModule` is undefined).
- [ ] **Step 3: Implement.** Move files with `git mv`.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: success, with fixtures byte-identical (`git status CatKitTests/BehaviorGolden/Fixtures` clean).
- [ ] **Step 5: Commit.** `git commit -m "refactor: today's behaviors as feature modules (Sleep, Idle life, Petting, Reactions, Break reminders) — no behavior change"`

---

### Task 8: Switches and options, enforced by the system

**Files:**
- Create:
  - `CatKit/Behavior/ModuleSettings.swift` (`SettingSpec`, `SettingKind`, `SettingKey`, `SettingValue`, `ModuleSettings`);
  - `CatKitTests/SwitchesTests.swift`.
- Modify:
  - `CatKit/Behavior/Module.swift` (`settings`);
  - `CatKit/Behavior/CatBrain.swift` (`BrainConfig.modules`, computed old fields; filter transitions, rules and props by owner);
  - `ModeTree.swift` (`winningTransition(…, off:)`);
  - `ActivityPicker.swift` and `ActivityEngine.swift` (exclude off activities; return nil when none);
  - `CommonStrategies.swift` (`SpontaneousActivities` handles nil; `FollowPointer` returns `.none` when Idle life is off);
  - the module files (declare options);
  - `CatKitTests/BehaviorGolden/GoldenScenarios.swift` (a `.config(BrainConfig)` event);
  - `CatKitTests/Support/TestCat.swift` (`set(_ config:, at:)`);
  - `Catav/App/AppSettings.swift` only if `brainConfig` no longer compiles.
- Remove: `PopcornSwitchedOff` and its handling. The app keeps sending `VideoPlayingChanged(on: false)` when popcorn turns off.

**Interfaces:**
- **Consumes:** Task 7's module ids.
- **Produces:**
  - `public enum SettingValue: Sendable, Equatable { case bool(Bool), number(Double) }`.
  - `public struct SettingKey<Value: Sendable>: Sendable { public let module: ModuleID; public let name: String; public let defaultValue: Value }`, for `Bool` and `Double`. The storage key is `"\(module).\(name)"`.
  - `public enum SettingKind: Sendable { case toggle, choice([(label: String, value: Double)]), slider(ClosedRange<Double>), timeOfDay }`.
  - `public struct SettingSpec: Sendable { key name, title, footnote?, kind, defaultValue: SettingValue, shownWhen: String? (another key's name) }`.
  - `BehaviorModule.settings: [SettingSpec]` (default `[]`).
  - `public struct ModuleSettings: Sendable, Equatable` with:
    - `func isOn(_ id: ModuleID, default: Bool) -> Bool` and `mutating func set(_ id: ModuleID, on: Bool)`;
    - `subscript(_ key: SettingKey<Double>) -> Double` and `subscript(_ key: SettingKey<Bool>) -> Bool`, both get/set, falling back to `defaultValue`;
    - any value is accepted, not just declared choices.
  - `BrainConfig.modules: ModuleSettings`. **Old fields become computed:**
    - `sleepDelay` ↔ `modules[SleepModule.fallAsleepAfter]` (default 120);
    - `reactionsEnabled` ↔ `modules.isOn(.reactions, default: true)`;
    - `breakReminder: TimeInterval?` ↔ on(`.breakReminders`, default false) ? `modules[BreakRemindersModule.every]` (default 3000) : nil. Its setter sets both.
  - **The brain filters by owner** with `off: Set<ModuleID>`, recomputed in the `config` setter (and at init) from the catalog's switchable modules. It's empty by default and checked first, so there's no per-tick cost:
    - transitions whose `owner` is off are skipped, via `ModeTree.winningTransition(current:facts:at:off: Set<ModuleID> = [])`;
    - rules owned by off modules are skipped in `react` and `tick`;
    - props owned by off modules are skipped;
    - the picker excludes activities whose owner is off.
  - **Declared options, verbatim:**

    | Module | Option | Kind | Default | Shown when |
    |---|---|---|---|---|
    | Sleep | `fallAsleepAfter` "Fall asleep after" | choice 30, 60, 120, 180, 300, 600, 900 s, labelled "30 seconds" … "15 minutes" | 120 | |
    | Sleep | `bedtime` "Bedtime" | toggle | true | |
    | Sleep | `bedtimeStart` "From" | timeOfDay | 1380 | `bedtime` |
    | Sleep | `bedtimeEnd` "To" | timeOfDay | 360 | `bedtime` |
    | Petting | `purr` "Purr when petted" | toggle | false | |
    | Petting | `purrVolume` "Volume" | slider 0.05…1 | 0.5 | `purr` |
    | Break reminders | `every` "Every" | choice 1500, 3000, 5400 s, "25 minutes", "50 minutes", "1 hour 30 minutes" | 3000 | |

- [ ] **Step 1: Write the failing tests in `SwitchesTests`.**
  - **`eachModuleOffStopsItsMoods`:**
    - Sleep off with `sleepDelay = 6` → never `.asleep` in 20 s;
    - Popcorn off with video on → never `.watchingVideo` and no props;
    - Petting off with strokes → never `.petting`;
    - Break reminders on (`breakReminder = 3`) but switched off after → no `.breakNudge`.
  - **`sleepOffWhileAsleepWakesCleanly`** (Review Focus 1): asleep by 7 s (`sleepDelay = 6`); `set(config with Sleep off, at: 8)` → mode `!= .asleep` by 8.1; `pose.zzz == false` by 9.
  - **`idleLifeOffNeverPicksAnything`** (Review Focus 2): Idle life off, `sleepDelay = 900`, 400 s idle including drowsy → `startedActivities.isEmpty` and no crash.
  - **`offRulesAreSilent`:** Reactions off; a Return key → no `.enterTap` gesture; a delete spree → no `.earsFlat`.
  - **`offPropsSlideAwayAndResume`:** video on at 0; Popcorn off at 10 → no props from 10.1. Back on at 15 → the bucket is present again by 15.1 with the same fill as at 9.9.
  - **`inProgressThingsFinish`:** a groom forced at 1; Idle life off at 1.5 → the groom clip still plays to its end (`pose` differs from neutral at 3).
  - **`optionsAcceptValuesOutsideTheirChoices`** (Review Focus 5): `config.sleepDelay = 12` → `config.modules[SleepModule.fallAsleepAfter] == 12` and `config.sleepDelay == 12`.
  - **`oldConfigFieldsMapOntoOptions`:**
    - `breakReminder = 3` → Break reminders on with every 3;
    - `breakReminder = nil` → off;
    - `reactionsEnabled = false` → Reactions off;
    - `BrainConfig()` → all defaults, with `breakReminder == nil`.
  - **`switchesAtTheirDefaultsChangeNothing`:** `BrainConfig().modules` reports every module at its `enabledByDefault`.

  The golden fixtures remain the proof that defaults change nothing.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`ModuleSettings` is undefined).
- [ ] **Step 3: Implement.**
  - Move the core reads of `reactionsEnabled` into the Reactions module, or keep them behind the computed field:
    - "in the zone" in `CatBrain`;
    - the delete spree in `KeyboardProjection`;
    - the check in `EnterTapRule`.

    Whichever keeps the fixtures identical with less code. Ledger the choice.
  - `SpontaneousActivities` with no candidate returns nil and leaves the clock untouched.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: success, with fixtures byte-identical.
- [ ] **Step 5: Commit.** `git commit -m "feat: module switches and declared options, enforced by the system (filters by owner)"`

---

### Task 9: Benchmark, authoring example, docs

**Files:**
- Modify:
  - `CatKitTests/ScaleBenchmark.swift` (a 100 µs limit with its rationale; new APIs);
  - `CatKitTests/ExtensibilityTests.swift` (a whole-module example);
  - `README.md` ("Adding a behavior", "Project layout", the bands);
  - `docs/superpowers/specs/2026-12-01-behavior-architecture-proposal.md` (§10: rows for phases 7 and 8).

**Interfaces:**
- **Consumes:** all of the above.

- [ ] **Step 1: Write `aCompleteModuleInOneFile` in `ExtensibilityTests`.** In a single test-file-local module `ZoomiesModule`:
  - a mood `zoomies` under `awake`, with `Entry(when: When("PointerShaken") { … }, priority: .ambient - 40)`;
  - an activity `zoom`, with its clip, played by the mood's strategy;
  - an option `SettingKey<Bool>` `"fast"`, default false.

  Build `[standard modules…, ZoomiesModule()]` and show that:
  - the mood starts and the activity plays (TestCat);
  - switching the module off stops it;
  - `ZoomiesModule().settings` lists the option.
- [ ] **Step 2: Run the test and confirm it passes.** Run `make test`. Expected: success. This test documents the API; it may pass on first run once Task 8 exists.
- [ ] **Step 3: Benchmark.**
  - `#expect(scaled < 100)`, with a comment: "100 µs/frame ≈ 0.6 % of one core at 60 fps, for 5× more behaviors than we expect to ship".
  - Run `make bench`. Expected: `BENCH scaled` < 100, and the test passes.
- [ ] **Step 4: Docs.**
  - **README "Adding a behavior":** a module folder with a `BehaviorModule`. Its parts, each one declaration:
    - modes with entries;
    - activities and gestures with their clips;
    - `When` conditions;
    - projections that keep the module's state (and hear `ActivityStarted`);
    - rules, props with anchors, layers with `before`/`after`;
    - options.

    Then: the bands, including `.command`; clip markers; switches as filters. `ExtensibilityTests.aCompleteModuleInOneFile` is the worked example.
  - Update the "Project layout" rows for `CatKit/Modules/`.
  - In the spec, add the rows for phases 7 and 8.
- [ ] **Step 5: Commit.** `git commit -m "docs, test: the whole-module example, a 100 µs bench limit, adding a behavior as a module"`
