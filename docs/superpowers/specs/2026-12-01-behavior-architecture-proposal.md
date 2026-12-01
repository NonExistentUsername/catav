# Catav: a behavior architecture that scales to hundreds of situations (proposal)

*Status: approved by the user · 2026-12-01 ("agree with all recommendations, start phase 1. Keep in mind - keep it simple")*
*Builds on [2026-12-01-behavior-state-tree-design.md](2026-12-01-behavior-state-tree-design.md) (merged).*

## 1. The ask

The user plans "a crazy big behavior registry" that reacts to a lot of different situations. They asked how to make animations, states and behavior as modular as possible:
- each class with a single responsibility;
- OOP patterns, KISS and SOLID throughout;
- TDD throughout, and DDD where it applies.

The goal is that adding a behavior stays a small, local, well-tested change, whether it's the 10th or the 300th.

## 2. Assumptions (the user skipped the questions, so these are Claude's calls; correct any)

- **A1. Where situations come from.** From both the cat's own world (keys, pointer, petting, dragging) and the Mac (frontmost app, time of day, power, screen lock, camera in use, calendar).
  - Everything stays local: nothing is stored or sent, and typed text is never seen.
  - Each new source of information is opt-in when it needs a macOS permission.
- **A2. Behaviors stack.** The cat is in one **mode** at a time (typing, asleep, …). On top of it, several short or ambient behaviors can run on different body parts at once. For example, ears perk at an app switch while the paws keep typing.
- **A3. How behaviors are written.** In Swift, by the developer: type-checked and unit-tested. There's no runtime loading or JSON for now, but every behavior is a plain value, so a loader could be added later for simple ones.
- **A4. The product rules still hold:**
  - "never needy";
  - deterministic tests with seeded randomness;
  - the energy budget: about 0.7% CPU asleep and 4.5% typing;
  - the golden master is the referee for every refactor.

## 3. What's in the way today (recon on `main` @ f94b99a)

| Area | Today | Cost of one new behavior |
|---|---|---|
| Moods | Tree, one file per mood, one global ordered table | Small. But one flat priority list across hundreds of moods won't stay readable |
| Mood settings | `StateSpec` has 10 fixed fields; `LifeProfile` is inherited as a whole struct | A new concern means editing `StateSpec`, `ResolvedState` and `problems()` (OCP break) |
| Reactions | `enum Reaction` (5); triggers hard-coded inside `CatBrain`; reaction→clip `switch` in the animator | About 5 edits in 3 files |
| Idle actions | `enum IdleAction` (9); weights and durations are `switch` statements | 3 to 4 edits |
| Clips | `enum ClipID` plus an 18-case catalog `switch` in `Clips.swift` | 2 to 3 edits |
| Senses | Fixed: `CatBrain` has one method per input; `BrainFacts` has fixed fields; `CatView` forwards each by hand | 3 layers edited per new sense; the biggest blocker |
| Guards | `SleepDue` and `BreakDue` change facts while being checked | Order-dependent; unsafe in a big table |
| Animator | One 435-line type: springs, clips, breathing, blinks, gaze, purr, tail physics, IK, key visuals | Every procedural tweak edits the same file |
| Brain | One 291-line type: key mirroring, typing metrics, stroke detection, reactions, idle timing, transitions | Same |
| Stacking | One mood plus one-shot reactions; nothing arbitrates between body parts | Concurrent behaviors would fight over the pose |

## 4. Approaches considered for the decision model

| Approach | Good at | Weak at | Verdict |
|---|---|---|---|
| **A. Pure behavior tree** (selector/sequence nodes, as in Halo-style game AI) | Scripted sequences, reactive fallbacks | Long-lived moods with entry and exit effects; would throw away the merged state tree; hard to read at the scale of hundreds of nodes | No |
| **B. Pure utility AI** (score every behavior, run the best) | Scales without hand-ordered priorities; emergent variety | Hard to predict, test and explain; tuning-curve fiddling; fragile determinism | Use only for idle activities |
| **C. GOAP / planners** | Multi-step goals | Overkill for a cat; costly per tick | No |
| **D. Hybrid (recommended).** Keep the mode tree for moods; add **reaction rules** for events, **weighted activities** for idle life, and **channels** so behaviors stack | Each kind of behavior gets the simplest model that fits; deterministic and explainable | Four small engines instead of one | **Yes** |

**Why D:** today's code already has all four ideas (moods, reactions, idle actions, the pose); they just aren't separated or open for extension. D makes each one a small engine, and makes every behavior a value registered by a module.

## 5. The architecture

### 5.1 Domain map (DDD)

```
   macOS ──► PERCEPTION ──stimuli──► MIND ──expression──► BODY ──pose──► PRESENTATION
             (sensors:               (modes, reactions,    (layers,        (renderer, view,
              anti-corruption         activities, channels, clips, IK)      menu, purr sound)
              layer)                  attention budget)
                         └──────────── one Cat aggregate ────────────┘
```

- **Bounded contexts:**
  - **Perception** translates the OS into domain language and is the only code that imports AppKit, IOKit or EventKit.
  - **Mind** is the core domain.
  - **Body** turns intent into motion.
  - **Presentation** draws and plays sound.
  - Stats stays its own context.
- **The `Cat` aggregate root:**
  - It owns Mind and Body and enforces invariants: exactly one mode, the attention budget, one owner per channel.
  - Its API is two calls: `receive(_ stimulus:)` and `step(dt:now:) -> CatFrame`.
  - `CatView` becomes thin presentation; it no longer forwards seven different inputs.
- **Where DDD stops (KISS):** no repositories, no domain services, no event sourcing infrastructure. The domain is in-memory and per-frame.

**Ubiquitous language** (used in code, tests and docs):

| Term | Meaning |
|---|---|
| **Stimulus** | Something that happened, a domain event: `KeyPressed`, `PointerMoved`, `AppActivated(category)`, `ScreenLocked` |
| **Fact** | Something that is true now, derived from stimuli: `KeyboardActivity`, `NapRequest`, `TimeOfDay`, `FrontApp` |
| **Condition** | A pure, composable question about facts: `KeyedWithin(1.5)`, `IsLateEvening`, combined with `&&`, `\|\|`, `!` |
| **Mode** | Today's `CatMood`: the cat's one current state in the tree |
| **Trait** | A setting a mode gives one layer (breathing rate, blinks, pose …); inherited per key down the tree |
| **Gesture** | A short animation on some body channels (enterTap, earsPerk, startle) |
| **Activity** | Idle life chosen by weight (groom, yawn, stretch) |
| **Intent** | "Behavior X wants channel C with priority P to do Y" |
| **Channel** | A body region with one owner at a time: posture, paws, head, eyes, ears, tail, voice |
| **Expression** | The Mind's per-tick output: mode, traits, gestures started, paw commands, gaze, voice |

### 5.2 Perception: sensors, stimuli, facts

- **Sensors** (the Adapter / ports-and-adapters pattern) live in the **app** layer: `KeyboardSensor` (today's `KeyboardMonitor`), `PointerSensor`, `SecureInputSensor`, `FrontAppSensor`, `ClockSensor`, `PowerSensor` …
  - Each one only turns an OS signal into a `Stimulus` and calls `cat.receive(_:)`.
  - Each declares the permission it needs and what it reads. With a permission missing, the sensor is off, its facts stay at their defaults, and the behaviors that need them are never eligible. Nothing breaks.
- **Stimuli** are small value types that conform to `Stimulus`. Payloads are privacy-safe by rule: key codes, enums and app *categories*, never text or window titles. A test checks every registered sample with `Mirror`, failing on any `String` field outside an allow-list.
- **Facts** live on a typed blackboard (the same idea as SwiftUI's `EnvironmentKey`), so a module adds facts without touching any shared struct (OCP):

  ```swift
  public protocol FactKey { associatedtype Value: Sendable; static var initial: Value { get } }
  public struct Facts: Sendable { public subscript<K: FactKey>(_ key: K.Type) -> K.Value { get set } }

  enum KeyboardActivity: FactKey { static let initial = Keyboard(lastKeyAt: -.infinity, lastAt: -.infinity) }
  ```

- **Projections** update facts from stimuli (one job each: SRP), for example `struct KeyboardProjection: Projection { func apply(_ s: KeyPressed, to facts: inout Facts) }`.
- **Maintenance systems** advance facts that change with time alone (break-session timers, nap expiry) once per tick, before any decision.
  - This makes every **condition pure**: command/query separation, which fixes today's order-dependent `SleepDue`/`BreakDue`.

### 5.3 Mind: four small engines and an arbiter

Each tick runs a fixed, documented pipeline: projections → maintenance → **ModeMachine** → **ReactionEngine** → **ActivityPicker** → **KeyMirroring** → **Arbiter** → `Expression`.

1. **ModeMachine** (State pattern / hierarchical state machine; keeps today's tree):
   - **Local transition tables.** Each branch has its own small table that chooses among its children, instead of one global list. A new mode under `resting` registers into `resting`'s table only. Today's 9 rows become 4 short tables:
     - root: dragged, stay asleep, awake-if-needed, asleep, awake;
     - awake: attending, typing, resting;
     - attending: covering, petting, break;
     - resting: drowsy, idle.
   - **Priorities are numbers in named bands, not list positions**, so a module can slot in without editing anyone's list. Ties are an error.

     *Superseded by §15:* phase 4 built priority bands on one table (no per-branch tables), with the bands ordered to match the cat's behavior: `.physical` 900, `.safety` 800, `.attention` 700, `.wellbeing` 600, `.work` 500, `.rest` 400, `.ambient` 300, `.fallback` 100.

   - **Traits replace `StateSpec`'s fixed fields.** A mode is `ModeSpec(id:, parent:, traits:)`, a typed bag keyed the same way as facts. Each trait is resolved **per key** up the tree and cached on entry. This fixes whole-struct `LifeProfile` inheritance, and a new layer brings its own `TraitKey` without editing `ModeSpec` (OCP).
   - **Lifecycle effects** stay as today (`didEnter`/`willExit`/`redirect`), as a trait.
2. **ReactionEngine** (Observer / publish-subscribe, plus rules):
   - **The rule.** A `ReactionRule` has `id`, `trigger`, `when`, `gesture`, `priority`, `cooldown` and `cost`.
     - `trigger` is a stimulus pattern, like "`KeyPressed` where code == .return", or a condition's rising edge, like "`IsLateEvening` became true".
     - `when` is an extra condition.
   - **Today's reactions become rules,** one file each: enterTap, earsFlat, landing, startle, gentleWake.
3. **ActivityPicker** (utility selection, kept deliberately simple):
   - **The activity.** An `ActivitySpec` has `id`, `clip`, `eligible: Condition`, `weight: (Facts) -> Double` and `cooldown`.
   - **Today's `IdleScheduler`** becomes this engine with the nine actions registered. The weights move from a `switch` into each activity's file.
4. **KeyMirroring** keeps today's `PawPlanner` and the hold and release logic, extracted from `CatBrain` unchanged. It claims the **paws** channel at `.work` priority while typing.
5. **Arbiter** (a Mediator). *Deferred in phase 5 (§16): clips are additive, so behaviors already stack; revisit when two real behaviors fight over one body part.*
   - **Who wins.** Every engine emits `Intent`s. Each channel goes to the highest priority; on a tie the newest wins, and the mode is the baseline owner of every channel.
   - **Stacking.** This is what lets behaviors stack: an `earsPerk` gesture takes only `.ears`, so the typing paws continue.
6. **AttentionBudget**, the "never needy" policy made code:
   - **Spending.** Ambient reactions spend from a refilling budget, and none play while the person types. *As built (§16): rule gestures at `.ambient` or below, 3 in a burst, one more every 20 s; activities are spaced by their own picker.*
   - **Exempt.** Everything above `.ambient` (work, rest, wellbeing, `.attention`, safety, physical) and mode lifecycle gestures.
   - **What it prevents.** One place stops 300 behaviors from making the cat hyperactive. It's tested as a property: no stimulus stream breaks it.
7. **DecisionTrace** (Observer, off by default): every tick can explain itself. For example "mode typing (KeyedWithin 1.5 @ .work); ears → earsPerk (AppActivated, rule appSwitchGlance) beat idle; budget 4/6". It's exposed in `catsnap` and a debug overlay. At this scale, "why did the cat do that?" must stay answerable.

### 5.4 Body: clip library and a layer pipeline

- **ClipLibrary** (Registry plus Factory):
  - **`ClipID`** becomes a string-ID struct, like `CatMood`. Each clip has its own file with a `ClipSpec(id:, channels:, make: (Anchors) -> Clip)`.
  - **Body-part masks.** `channels` is the clip's mask: the body parts it may move.
  - **No `switch` in the library.**
- **AnimationPipeline** (Chain of Responsibility / pipeline of `PoseLayer`s), splitting today's 435-line animator into ~12 small value types:
  - **The layer protocol:** `protocol PoseLayer: Sendable { mutating func apply(_ frame: inout FrameState, _ ctx: FrameContext) }`.
  - **The layers, in order:**
    1. `ModeEntry`
    2. `BasePose` (springs)
    3. `Clips` (with masks)
    4. `Breathing`
    5. `SleepDetails`
    6. `Blinking`
    7. `Purr`
    8. `Gaze`
    9. `LandBump`
    10. `LeanAndReach`
    11. `TailPhysics`
    12. `Zzz`
    13. `Paws` (IK)
  - **`KeyVisuals`** moves out of the pose entirely; it's presentation state.
  - **Settings.** Each layer reads only its own trait, for example `Breathing` reads `BreathingTrait`.
  - **Order.** The pipeline order is one array in the catalog. A module may insert a layer, for example a `HeadBob` layer for a music module.
- **Randomness:** each layer gets its own named, seeded stream from `FrameContext`. For the parity phase, a shared stream reproduces today's sequence exactly (see §8, D2).

### 5.5 Composition: modules (vertical slices) and one catalog

- A **`BehaviorModule`** (Plugin pattern plus Builder) owns one feature end to end and registers everything it needs:

  ```swift
  public protocol BehaviorModule { func register(into catalog: inout CatalogBuilder) }

  struct TypingModule: BehaviorModule {
      func register(into c: inout CatalogBuilder) {
          c.projection(KeyboardProjection())
          c.mode(.typing, under: .awake, when: KeyedWithin(1.5), priority: .work, traits: [...])
          c.reaction(EnterTapRule()); c.reaction(DeleteSpreeRule())
          c.clip(EnterTapClip.spec); c.clip(EarsFlatClip.spec)
      }
  }
  ```

- **`BehaviorCatalog.standard`** is built from a module list: core, typing, sleep, petting, secure input, breaks, dragging, onboarding.
  - **Validation.** `catalog.problems()` validates everything: unique IDs, unknown references, priority ties in one table, clips with no spec, traits with no layer, stimuli no sensor produces.
  - **Injection.** The catalog is injected into `Cat` (dependency inversion); tests build catalogs from any subset of modules.
- **Folders follow features, not layers,** so a behavior lives in one place:

  ```
  CatKit/Domain/        Stimulus, Facts, Condition, Intent, Channel, Trait, Pose (vocabulary only)
  CatKit/Mind/          ModeMachine, ReactionEngine, ActivityPicker, KeyMirroring, Arbiter, AttentionBudget
  CatKit/Body/          AnimationPipeline, layers, ClipLibrary, IK, springs
  CatKit/Modules/Typing/   Sleep/   Petting/   SecureInput/   Breaks/   Dragging/   …
  CatKit/Catalog/       StandardCatalog.swift
  Catav/Sensors/        OS adapters (keyboard tap, pointer, secure input, front app, clock, power …)
  ```

## 6. Walkthrough: adding two situations

**"You switch apps: the cat glances up and its ears perk."** New folder `Modules/AppAwareness/`:
- `FrontAppSensor.swift` (app layer): NSWorkspace notification → `AppActivated(category: .code/.browser/.chat/.media/.other)`. Bundle IDs map to a category in the sensor; only the category crosses into the domain.
- `AppActivated.swift`: the stimulus.
- `FrontApp.swift`: the fact and its projection.
- `AppSwitchGlance.swift`: a reaction rule. Trigger `AppActivated`; when `!IsMode(.asleep)`; gesture `.earsPerk`; priority `.ambient`; cooldown 20 s; cost 1.
- `EarsPerkClip.swift`: clip spec, channels `[.ears, .eyes]`.
- `AppAwarenessModule.swift`: registers all of the above, plus one line adding the module to `StandardCatalog`.
- Tests: projection, rule (fires, respects cooldown and the budget), clip mask, and one scenario test.
- **No existing file changes** except the catalog's module list.

**"Late in the evening the cat gets slower and yawns more."** New folder `Modules/Evening/`:
- `ClockSensor`: emits `MinuteTicked`.
- `TimeOfDay` fact and `IsLateEvening` condition.
- A mode `eveningIdle` under `resting` at `.ambient + 10`, with traits slower breathing and a `SmoothingTrait`.
- An activity weight booster: `yawn`'s weight reads `IsLateEvening`. This is one optional hook: activities can take **weight modifiers** registered by other modules (Decorator), so Evening doesn't edit the yawn file.

## 7. How the principles map

| Principle | Where it shows |
|---|---|
| **SRP** | One sensor, projection, condition, rule, activity, clip, layer or mode per type. Engines only run things; behaviors only describe them |
| **OCP** | Typed facts, traits, ID structs and registries mean new behaviors are added, never edited in. No `switch` over open sets |
| **LSP** | Small protocols with stated contracts: conditions are pure; layers only touch their channels; rules never mutate facts |
| **ISP** | `Projection`, `Condition`, `ReactionRule`, `ActivitySpec`, `PoseLayer` and `BehaviorModule` are each 1–2 members |
| **DIP** | Mind and Body depend on protocols and the injected catalog, never on AppKit or the standard catalog |
| **KISS guardrails** | Protocols plus structs, no class inheritance. One way to add each kind of thing. No ECS, GOAP, Combine in the domain, runtime plugin loading or JSON (yet). Engines are boring loops; behaviors are values |
| **Patterns used** | State (modes), Strategy and Specification (conditions, `&&`/`\|\|`/`!`), Observer (stimuli, trace), Mediator (arbiter), Chain of Responsibility (layers), Registry/Plugin/Builder (catalog, modules), Adapter (sensors), Command (intents, paw commands), Decorator (weight modifiers), Composite (mode tree) |
| **DDD** | Bounded contexts, ubiquitous language, the `Cat` aggregate with invariants, stimuli as domain events, and sensors as the anti-corruption layer |

## 8. Testing (TDD)

- **Unit tests per behavior piece:** projection, condition, rule, activity, clip mask, layer. Each is red first.
- **A scenario DSL in domain language** for behavior-level tests (Given/When/Then):

  ```swift
  @Test func returnGetsAPawTap() {
      var cat = TestCat(modules: [.core, .typing])
      cat.receive(KeyPressed(.return), at: 1)
      #expect(cat.tick(at: 1).gestures == [.enterTap])
  }
  ```

- **Module isolation:** each module's tests run with only `.core` plus itself, which proves modules don't secretly depend on each other.
- **Catalog tests:**
  - `problems()` is empty;
  - the golden master;
  - a **fuzz/property test:** 10 minutes of random stimuli must not crash, must keep the mode always a leaf, must respect the budget, and must keep every channel with one owner;
  - a **scale test:** a synthetic catalog of 500 modes and rules must stay under a per-tick budget in Release, for example 50 µs.
- **The golden master stays the referee** for every structural phase. Re-recording happens only through a named decision in that phase's plan.

## 9. Performance and privacy

- **No per-frame allocation in engines:**
  - indexes are precomputed when the catalog is built;
  - the mode's traits are resolved only on mode change;
  - reaction rules are indexed by stimulus type, so rules for other stimuli are never looked at;
  - conditions are re-evaluated only when a fact they read changed, or on a declared time edge.
- **The Mind can tick at a lower rate than the Body if needed** (for example 20 Hz versus 60 Hz). The scale test decides.
- **Privacy is structural:**
  - only sensors touch the OS;
  - stimuli carry no content;
  - each sensor declares its permission and data use, which the Settings privacy page lists automatically.

## 10. Migration path (each phase is its own plan; parity phases must keep the golden master green)

| Phase | What changes | Behavior |
|---|---|---|
| **1. Registries and DSL** | `ClipID`, gestures and activities become ID structs with one file each; the scenario test DSL arrives | Identical |
| **2. Traits and layers** | `ModeSpec` plus per-key traits; the animator splits into a pipeline of layers; `KeyVisuals` moves out | Identical (shared random stream) |
| **3. Senses and facts** | Typed facts, projections, stimuli; `Cat.receive`; pure conditions plus maintenance systems; `CatBrain` splits into engines; `CatView` thins | Identical, except decision D1 |
| **4. Priorities** | Priority bands on one transition table (§15) | Identical |
| **5. Budget, trace, scale** | Attention budget, decision trace, scale benchmark; arbiter deferred (§16) | New capability; existing scenes unchanged |
| **6. First new situation** | Popcorn while watching video, end to end as one module, plus the props extension point ([popcorn design](2026-12-01-popcorn-design.md)); it replaced the AppAwareness pilot at the user's request | New behavior, by design |
| **7. Modules** | Behaviors as feature modules: `BehaviorModule`, a catalog builder that checks every part at once, one declaration per mode, activity, gesture and prop, anchored props, clip markers, the `.command` band, and per-module switches and options enforced as filters | Golden traces identical. Deliberate changes: turning popcorn off no longer resets the bucket; Nap Now beats a break nudge; a forced refill during a session refills the bucket; the menu shows "Watching with you" while watching |
| **8. Settings from modules** | Settings › Behavior generated from the modules' declared switches and options, one section per feature (see the modular-behaviors design) | Done: new capability; the cat itself unchanged. Old settings copied once to the module keys (old keys kept) |

Phases 1 to 4 are refactors with no visible change. Phases 5 and 6 are the first visible additions; phases 7 and 8 make adding a behavior one module.

## 11. Decisions (all four accepted as recommended)

- **D1. Pure conditions.** Making `BreakDue` pure means the break timer runs every tick in every mode (asleep, covering eyes, carried, petted, …); today it runs only when the transition table reaches its check, so it pauses whenever an earlier transition wins. **Recommend:** allow it (more correct). Built in phase 3: no golden scenario exercised it, so no re-record was needed.
- **D2. Random streams per layer.** Separate streams change *which* idle blink or sigh comes when, not how anything behaves. **Recommend:** yes, after phase 2, with one deliberate re-record.
- **D3. Names.** Rename `CatMood` → `Mode`, `StateSpec` → `ModeSpec`, `Reaction` → `Gesture` to match the vocabulary. **Recommend:** yes, in phase 1, while it's cheap.
- **D4. Pilot situation.** **Recommend:** AppAwareness. Other permission-free candidates: time of day, battery, screen lock. Calendar needs a permission, and camera-in-use probably does. "Music playing" has no reliable public macOS API: now-playing information is behind a private framework.

## 12. Phase 1 in detail (registries and vocabulary)

Guiding rule from the user: **keep it simple.** Prefer plain values to protocols, one list per kind of thing, and no new engines.

- **Vocabulary (D3):**
  - `CatMood` → `Mode`, `StateSpec` → `ModeSpec`, `ResolvedState` → `ResolvedMode`, `CatBehaviorTree` → `ModeTree`.
  - `Reaction` → `Gesture`.
  - `IdleAction` → `Activity`, and the idle-action strategy family → activity strategies.
  - `mood` properties → `mode`.
  - `CatKit/Behavior/States/` → `CatKit/Behavior/Modes/`.
  - The persisted setting `reactionsEnabled` keeps its name.
- **Activities and gestures are plain values that carry their own data.** **[call]**
  - An `Activity` holds its name, duration, weights and clip, plus `wakes`: whether playing it counts as the person being active. This replaces the special-casing of `.wave` in two places.
  - A `Gesture` holds its name and its clip.
  - There's no separate spec type and no lookup by name. One file each holds the value and its clip.
- **Clips are registered, not switched on.**
  - `ClipID` becomes a name.
  - A `ClipSpec` (id, whether it mirrors at random, how to build it) lives next to its owner: an activity's file, a gesture's file, or a mode's file for `settleToSleep`, `knead` and `bigStretch`.
- **One catalog replaces the `tree:` parameter.** **[call]** `BehaviorCatalog` holds the mode tree, the ordered activity list and the clip library, and validates them together. It's injected wherever `tree:` was. Modules (§5.5) come later; this is the object they will register into.
- **The scenario test language is `TestCat`.** A small test helper speaks in events and times (press, type, stroke, run until …) and is built on the golden-master runner. New behavior tests use it; existing tests are not migrated.
- **Golden fixtures must not change in phase 1.** The re-records from D1 and D2 belong to phases 2 and 3.

## 13. Phase 2 in detail (traits and layers)

Same rule: **keep it simple.** These are Claude's calls within the approved design. **[call]**

- **Finish the vocabulary** deferred from phase 1:
  - `StateLifecycle` → `ModeLifecycle`;
  - `ModeTree(states:)` → `ModeTree(specs:)`;
  - `actionUntil`/`nextActionAt` → `activityUntil`/`nextActivityAt`;
  - "action" parameters → "activity".
- **A trait is a small value type whose type is its key.**
  - `protocol Trait: Sendable { static var standard: Self { get } }`.
  - A mode lists only the traits that differ: `ModeSpec(.asleep, parent: .cat, traits: [Breathing(scale: 1.25, period: 4.3, sighs: true), Blinking(false), …])`.
  - Resolution merges traits **per key** from the root down. An unset trait is its type's `standard`, so the root no longer has to set everything.
- **Strategy slots become traits too, so there is one way to configure a mode:** `UsesPose(TypingPose())`, `UsesGaze(…)`, `UsesActivities(…)` and `UsesLifecycle(…)`.
- **The life profile splits into one trait per layer:** `Smoothing`, `AnticipatesGrab`, `Breathing`, `EarFlicks`, `Blinking`, `PurrTremble`, `TailSway`, `Zzz`, `Kneading` and `FreePaws`. `AnimationLifecycle`, `FrameRatePreference` and `StatusText` are traits as well.
- **Traits are read when a mode begins, never per frame.**
  - Each animation layer reads its own traits in `enter(_:)`.
  - The brain caches its five (lifecycle, activities, gaze, purrs, focus) on mode change.
  - The view caches the frame rate.
- **The animator becomes a pipeline of 13 small layers.** Each is a value type with its own state, behind `protocol AnimationLayer` with four methods, all defaulting to nothing:
  - `enter`: a new mode began;
  - `receive`: what the brain said this frame;
  - `pawLanded`: a paw landed on a key;
  - `apply`: add this layer's part to the frame.

  The layers, in order:
  1. mode pose
  2. clips
  3. breathing
  4. ear flicks
  5. purr
  6. gaze
  7. land bump
  8. blink
  9. limits
  10. posture (lean, reach, head follows body)
  11. tail
  12. zzz
  13. paws

  The animator only orchestrates. It also broadcasts paw landings to every layer: a landing bumps the head and kicks the tail (Observer pattern).
- **Key lights stay with the paws layer.** This departs from §5.4's "move key visuals out": the paws read whether a key is still lit to decide on the key-repeat tremble, so splitting them would couple two layers more, not less. The layer still publishes `pressedKeys` and `landedKeys` as outputs.
- **The layer list is in the catalog.** `BehaviorCatalog.layers` is an ordered list of named layer factories, so a module can insert a layer (`adding(layer:before:)`) without touching the animator. Names must be unique.
- **Order:**
  1. Refactor with one shared random stream, so the golden master proves parity.
  2. Apply D2 as the last step: each layer that draws random numbers gets its own seeded stream, and the golden traces are deliberately re-recorded once. Brain outputs (mode, activities, gestures, paw commands, gaze) must be unchanged by that re-record; only pose values may move.

## 14. Phase 3 in detail (senses, facts, reactions)

Same rule: **keep it simple.** These are Claude's calls within the approved design. **[call]**

- **One door in.**
  - `CatBrain.receive(_ stimulus: any Stimulus, at:)` replaces the brain's twelve input methods.
  - A stimulus is a small value type: `KeyInput`, `PointerMoved`, `ActivityReport`, `SecureInputChanged`, `BedtimeChanged`, `NapRequested`, `ModifiersReported`, `TransientInputReset`, `DragBegan`, `DragEnded`, `ActivityRequested`.
  - A new sense adds its own stimulus type; nothing else changes.
- **Privacy by construction.** `KeyInput` carries the key code, kind, modifiers and a "types text" flag, never the characters. Characters stay in the view, which needs them for the key pop-up. A test fails if any core stimulus has a `String` field.
- **Facts.**
  - The core facts stay typed fields of `BrainFacts`. They're read every tick, and fields are fast and allocation-free. This departs from §5.2's all-dynamic blackboard.
  - Modules add their own facts through an open, typed bag: `facts[FrontApp.self]`, with the same "type is the key" pattern as traits.
- **Projections** keep facts up to date: one per sense, each a small value type, listed in the catalog.
  - A projection's `receive` reads stimuli. Its `tick` does the time-only upkeep: nap expiry, and the break timer.
  - The core four are keyboard, pointer, system (idle times, Secure Input, bedtime) and requests (nap, drag, a requested activity).
  - Reaction rules and engines see the facts as they were **before** a stimulus, then the projections update them in catalog order (each sees what earlier ones wrote). This is how "a drag that ends makes a landing" can check that a drag was in progress.
- **Conditions are pure.**
  - `TransitionGuard` becomes `Condition`, with `holds(_ facts: BrainFacts, at:) -> Bool` (no `inout`).
  - Nap expiry and the break timer move into projection upkeep that runs every tick, before the mode is chosen.
  - **D1:** the break timer now runs every tick in every mode (asleep, covering eyes, carried, petted, …), not only when the transition table reaches its check. No golden scenario combines a break reminder with those modes, so the recordings should not change. Any change is investigated, not re-recorded blindly.
- **Reaction rules are listed in the catalog.**
  - A rule answers "which gesture, if any, for this stimulus?" and "…this tick?". Both default to none.
  - The core rules are Return nod, delete-spree ears and landing.
  - Each rule declares the gestures it can play, and so does each mode lifecycle (asleep's startle and gentle wake), so the catalog can check their clips. `CatBrain.emittedGestures` goes away.
- **The brain splits.** `KeyMirror` (paw commands and held keys) and `ActivityEngine` (requested and spontaneous activities) become their own types. `CatBrain` only orchestrates: receive, tick, mode changes, output.
- **The `Cat` aggregate.** `Cat` owns the brain and the animator, with `receive` and `step(dt:now:) -> CatFrame`. The view, `TestCat` and the golden runner all use it, so the brain → animator wiring exists once.
  - `CatView` keeps only presentation and its keyboard entry point (key pop-ups need the characters). Every other input becomes `receive(_ stimulus)`.
- **Golden fixtures must stay byte-identical** through this phase; D1 is expected to be invisible in them.

## 15. Phase 4 in detail (priorities)

Same rule: **keep it simple.** Claude's calls, for the user to confirm. **[call]**

- **Priority bands on the one transition table; no per-branch tables (yet).** This departs from §5.3.
  - **The problem being solved:** a new mode should slot in without anyone counting list positions. Today every test that adds a mode writes `inserting(…, at: 8)`.
  - **Why bands alone:** they solve that on their own. The table stays one list, read top to bottom in priority order.
  - **What per-branch tables would cost:** each parent would need a condition meaning "any of my children wants in". For example, `awake` would need covering-or-petting-or-break-or-typing, which duplicates conditions for no gain at today's size.
  - **When to revisit:** if the table grows past about 50 rows.
- **`Priority` is a number with named bands; a higher number wins.** The bands are ordered to match today's behavior, which differs from §5.3's first sketch: being carried outranks covering eyes.

  | Band | Value | Meaning |
  |---|---|---|
  | `.physical` | 900 | the cat is being handled (carried) |
  | `.safety` | 800 | privacy and safety (eyes covered at a password) |
  | `.attention` | 700 | the person engages the cat directly (petting) |
  | `.wellbeing` | 600 | looking after the person (break nudge) |
  | `.work` | 500 | typing along |
  | `.rest` | 400 | sleep |
  | `.ambient` | 300 | background moods (drowsy; later evening, music…) |
  | `.fallback` | 100 | idle |

  Offsets place a transition inside a band: `.ambient + 20`. "Stay asleep" is `.safety + 50`: a sleeping cat stays asleep unless it is carried.
- **Every transition states its priority,** and the tree sorts by it. Two transitions with the same priority are a problem the tree reports when it's built, so the order is never decided by registration order. `adding(transition:)` replaces `inserting(_:at:)`.
- **Behavior is identical:** the sorted standard table is exactly today's order, and golden fixtures stay byte-identical.

## 16. Phase 5 in detail (attention budget, decision trace, scale)

Same rule: **keep it simple.** Claude's calls, for the user to confirm. **[call]**

- **Defer per-body-part arbitration (§5.3 Arbiter, channels).** This departs from the approved plan.
  - **Behaviors already stack:** every animation clip is additive, so a gesture on the ears and typing paws already play together.
  - **What arbitration would add:** a rule that one clip "owns" a body part. That changes today's animation wherever two clips overlap (Return pressed during ears-flat, kneading during a stretch), so the recordings would have to be re-recorded. It also needs cross-fades, or the ears would pop when ownership switches.
  - **What already limits overlap:** the attention budget below keeps the overlap that would matter (many ambient reactions at once) from happening in the first place.
  - **When to revisit:** when two real behaviors visibly fight over one body part.
- **Gestures get a priority** (`Gesture.priority`, default `.work`). The standard gestures stay at `.work`, so nothing standard changes. Future arbitration can use the same field.
- **The attention budget is "never needy" made code.**
  - **Which gestures it covers:** those a reaction rule plays at `.ambient` priority or below. Higher bands (work, rest, wellbeing, attention, safety, physical) are never limited, and neither are mode lifecycle gestures or activities. Activities are already spaced 8–25 s apart by their picker.
  - **Allowance:** at most **3 in a burst, refilled one every 20 s.**
  - **Typing:** none play while the person is typing (a key within the typing window).
  - **Held-back gestures are dropped, not queued.**
  - **Effect on recordings:** every standard gesture is above `.ambient`, so they don't change.
- **The decision trace answers "why did the cat do that?"**
  - **What's recorded:** when tracing is on, each tick's `BrainOutput` lists its decisions. These are: a mode change (from, to, the winning transition's priority and condition), an activity started (spontaneous or requested), a gesture played (and which rule or lifecycle played it), and a gesture held back (and why: typing or budget).
  - **Cost when off:** none; the list is empty.
  - **Output:** `catsnap --trace` prints the decisions per frame. There is no on-screen overlay yet.
- **Scale benchmark:** `make bench`, Release only, never part of `make test`.
  - **The setup:** the standard cat plus 500 extra modes, 500 transitions and 500 reaction rules, built so that none of them fire. That is the worst case: every condition and every rule is checked and fails.
  - **The budget:** below 50 µs per frame while typing.
  - **If it's over:** rules and projections get indexed by stimulus type. Not before.
- **Spec cleanup:** §5.3's first-sketch bands (and `.userDirected`, now `.attention`) and §10's phase-4 row point to §15. `Priority` documents that offsets up to ±50 stay inside a band.

## 17. Non-goals and anti-goals

- **Non-goals:**
  - no new behaviors during phases 1 to 4;
  - no JSON or runtime plugins;
  - no change to rendering, the keyboard model or IK maths.
- **Anti-goals:**
  - a framework that is harder to read than the behaviors it hosts (every engine stays under about 150 lines);
  - behavior drift during refactor phases;
  - a needy, twitchy cat;
  - any per-frame cost increase that shows up in the energy budget.
