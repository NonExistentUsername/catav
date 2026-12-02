# Engine hardening: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Fix the three weak spots found while building the features, and the friction for the next one, without changing how the cat behaves:
- randomness owned by the brain;
- one sensor loop in the app;
- moods ranked by relation;
- the Settings-order check, the list-driven golden format, and `BehaviorPreview`.

**Architecture:** Each fix is engine-level and tested on its own. The golden traces are the proof that behavior is unchanged.

**Tech stack:** Swift 6, Swift Testing (`make test`), XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-02-engine-hardening-design.md`

## Global constraints

- **Behavior:** the golden fixtures (`CatKitTests/BehaviorGolden/Fixtures`) stay byte-identical: `git status CatKitTests/BehaviorGolden` is clean after every task.
- **Builds:** `make test`, `make build` and `make bench` stay green.
- **Privacy:** no typed text stored, logged or sent; no networking.
- **Commit messages** end with `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`.
- **Merging:** never merge or push; the user decides.

## Review focus

1. **Two modules drawing in the same tick** get independent numbers (the module id is part of the derivation). Pinned by `modulesDrawIndependently` (Task 1).
2. **The cat hidden while a video plays** sends `false` once, and showing it again reads at once. Pinned by `hidingTheCatSendsTheOffReadingOnce` (Task 2).
3. **Backlight Sync → Custom → Sync** never reports a stale level: the loop forgets on unwanted and reports the first fresh read. Pinned by `comingBackReportsTheFirstReadingEvenIfUnchanged` (Task 2).
4. **Ranked entries in a band that also holds fixed-number entries** (tests and extensions use `.ambient - 40` and the like) keep working. Pinned by the existing `ExtensibilityTests` and `ranksLiveBesideFixedNumbers` (Task 3).
5. **Switching a module off** doesn't change the order of the others: relations are static, switches only filter. Pinned by `switchesDoNotReorder` (Task 3).

---

### Task 1: The brain owns randomness

**Files:**
- Modify:
  - `CatKit/Behavior/Modes/BrainFacts.swift`
  - `CatKit/Behavior/CatBrain.swift`
  - `CatKit/Modules/Routines/RoutinesFact.swift`
  - `CatKit/Modules/Dozing/DozeFact.swift` and the caller of `Doze.wake`
  - `README.md`
- Test: `CatKitTests/RandomnessTests.swift`

**Interfaces:**
- **`BrainFacts.seed: UInt64`**, set by `CatBrain.init` from its `seed`.
- **`public static func random(seed: UInt64, _ module: ModuleID, draw: UInt64, in range: ClosedRange<Double>) -> Double`** on `BrainFacts`, plus the instance shorthand `facts.random(_:draw:in:)`. The result is a pure function of `(seed, module.name, draw)`: SplitMix64 seeded with the seed mixed with an FNV-1a hash of the name and the draw.
- **Draw counters:** `Routines.draws: UInt64` and `Doze.draws: UInt64`. Every choice uses the counter and then increments it.
  - `Routines.draws` survives the reset of a new absence.
  - `Doze.wake(at:)` becomes `wake(at:seed:)`.
  - `RoutinesProjection.random(t, …)` and `DozeProjection.random(d, …)` go.
  - Values computed once and stored (e.g. `napWakeAt`) stay computed once.

- [ ] **Step 1: Write the failing tests** in `RandomnessTests.swift`:
  - `sameSeedSameCatWhateverTheClock`:
    - Drive two `Cat`s (`seed: 42`), one with `start: 0` and one with `start: 100_000`. Feed both the same events at the same offsets, at 2 fps:
      - 2 h with no input, after an `ActivityReport` at 0.5 s;
      - then 10 min of typing, a key every 0.25 s, with `DozingModule.after = 120`.
    - Record `(t - start, mode, startedActivity?.name)` on every change.
    - The two records are equal, and they include a `routine` mode and a `dozingAtKeys` mode.
  - `modulesDrawIndependently`: `random(seed: 7, .routines, draw: 3, in: 0...1)` is unchanged whether or not `random(seed: 7, .dozing, draw: 3, …)` was called before. They differ from each other, and each is repeatable.
- [ ] **Step 2: Run** `make test`. Expected: the build fails (`random(seed:…)` missing). After stubbing, `sameSeedSameCatWhateverTheClock` fails because the records differ.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `make test`. Expected:
  - all pass;
  - fixtures unchanged;
  - `RoutinesTests` and `DozingTests` pass. If one depended on a specific old draw, re-derive its expectation from the new numbers and record a ruling.
- [ ] **Step 5: README** ("Adding a behavior", the sense bullet): "Random choices come from `facts.random(module, draw:in:)` with a counter kept in your fact, never from the time, so a cat with a given seed behaves the same whenever its clock started."
- [ ] **Step 6: Commit:** "refactor: the brain owns randomness — modules draw from the cat's seed and their own counter, never the clock"

### Task 2: One sensor loop in the app

**Files:**
- Create: `CatKit/Input/SenseLoop.swift`
- Modify: `Catav/App/AppModel.swift`
- Test: `CatKitTests/SenseLoopTests.swift`

**Interfaces:**
- **`PolledSense<Reading: Equatable>`:**
  - `init(every: Int, wanted: @escaping @MainActor (ModuleSettings, Bool) -> Bool, read: @escaping @MainActor () -> Reading, changed: @escaping (Reading?, Reading) -> Bool = { $0 != $1 }, stimulus: @escaping (Reading) -> any Stimulus, offReading: Reading? = nil)`.
  - The `Bool` passed to `wanted` is whether the cat is on screen.
- **`@MainActor public final class SenseLoop`:**
  - `init(send: @escaping (any Stimulus) -> Void)`
  - `func add<R>(_ sense: PolledSense<R>)`
  - `func tick(settings: ModuleSettings, catOnScreen: Bool)`
- **Per sense, per tick:**
  - If wanted:
    - read when it was unwanted on the previous tick (at once), or when `every` ticks have passed since its last read;
    - send `stimulus(reading)` when `changed(last, reading)`, then `last = reading`.
  - If unwanted after being wanted:
    - send `stimulus(offReading)` when `offReading` is set and `last` differs from it;
    - set `last = nil`.
- **`AppModel`** builds one loop in `start()` with two senses and calls `tick` every 0.5 s (in `pollActivity`) and on every settings change (in `observeSettings`):
  - **backlight:** `every: 2`; `wanted: { s, _ in KeyboardBacklightModule.wantsReadings(s) }`; `read: backlightReader.level`; `changed: KeyboardBacklightModule.shouldReport`; `stimulus: KeyboardBacklightChanged(level:)`; no off reading.
  - **video:** `every: 4`; `wanted: { s, onScreen in s.isOn(PopcornModule()) && onScreen }`; `read: videoSensor.poll`; `stimulus: VideoPlayingChanged(on:)`; `offReading: false`.
- **Removed from `AppModel`:** `pollBacklight`, `pollVideo`, `videoPlaying`, `popcornEnabled` and `lastBacklight`.

- [ ] **Step 1: Write the failing tests** in `SenseLoopTests.swift`. Use a fake reader returning scripted values, and collect what's sent.
  - `readsOnlyWhileWanted`: unwanted for 10 ticks gives 0 reads; wanted gives a read every `every` ticks.
  - `sendsOnlyChanges`: readings `1, 1, 2` send `1` and `2`.
  - `becomingWantedReadsAtOnce`: with `every: 4`, a sense that becomes wanted on tick 3 is read on tick 3.
  - `hidingTheCatSendsTheOffReadingOnce`: a video sense reading `true`, then `catOnScreen = false`, sends `false` once; later unwanted ticks send nothing. Shown again, it reads on that tick.
  - `comingBackReportsTheFirstReadingEvenIfUnchanged`: a backlight sense reading 0.5, made unwanted and then wanted again with the reading still 0.5, sends 0.5 again (`last` was forgotten). Nothing is sent while unwanted (no off reading).
- [ ] **Step 2: Run** `make test`. Expected: the build fails (`SenseLoop` missing).
- [ ] **Step 3: Implement `SenseLoop`**, then move `AppModel` onto it.
- [ ] **Step 4: Run** `make test` and `make build`. Expected: both pass.
- [ ] **Step 5: Check by hand** with `make build` and the backlight probe (`-CatavBacklightProbe` prints readings). The loop isn't involved there, so this only checks that the build and launch are fine. Record in the ledger that the app's sense wiring is covered by the loop tests and a reading of the code.
- [ ] **Step 6: Commit:** "refactor: one sensor loop — the backlight and video sensors are declarations; the loop reads them only while wanted, at once when they become wanted"

### Task 3: Ranking by relation

**Files:**
- Modify:
  - `CatKit/Behavior/Modes/Priority.swift` (`Rank`)
  - `CatKit/Behavior/Modes/ModeTree.swift` (resolution and problems)
  - the standard entries:
    - `CatKit/Behavior/Modes/DraggedMode.swift`, `TypingMode.swift`, `IdleMode.swift`, `CoveringEyesMode.swift`
    - `CatKit/Modules/BreakReminders/BreakNudgeMode.swift`
    - `CatKit/Modules/Sleep/AsleepMode.swift` (three entries), `DrowsyMode.swift`
    - `CatKit/Modules/NewYear/NewYearsEveMode.swift`
    - `CatKit/Modules/Popcorn/WatchingVideo.swift`
    - `CatKit/Modules/Dozing/DozingAtKeysMode.swift`
    - `CatKit/Modules/Routines/RoutineMode.swift`
    - `CatKit/Modules/Petting/PettingMode.swift`
  - `README.md`
- Test: `CatKitTests/RankTests.swift`; update the priority assertions in `ModeTreeTests` and `BehaviorStrategyTests` to orders.

**Interfaces:**
- **`public struct Rank: Sendable`:**
  - `band: Priority`, `above: [Mode]`, `below: [Mode]`.
  - On `Priority`: `func above(_ modes: Mode...) -> Rank`, `func below(_ modes: Mode...) -> Rank`.
  - On `Rank`: the same two, chainable. `init(_ band: Priority)`.
- **`Entry`** gains `init(from:when:rank:)` and **`Transition`** gains `init(from:to:when:rank:)`. The existing `priority:` initializers stay as fixed numbers. Both store `rank: Rank?`; `priority` is resolved by the tree.
- **Resolution (`ModeTree`, before sorting):**
  - Group ranked transitions by `rank.band`.
  - Order each group by the relations, transitively: `above: [m]` means after every ranked transition to `m` in the band; `below` means before.
  - Assign `band + step·i` from the lowest, with step 10 if the group has at most 5 entries, else `40 / (n - 1)` (integer, at least 1).
- **New problems from `ModeTree.problems`** (exact strings):
  - `"\(a) and \(b) (band \(band)): say which wins"`: two ranked transitions in a band with no order between them, the first such pair by registration order.
  - `"ranks cycle in band \(band) through \(m)"`
  - `"\(m) ranks against \(other), which has no entry in band \(band)"`
  - `"band \(band) holds more than 41 ranked entries"`
  - Existing ties (a ranked number equal to a fixed one) are still reported as a shared priority.
- **The standard entries** (today's order kept):

  | Mode (entry) | Rank |
  |---|---|
  | dragged | `.physical` |
  | coveringEyes | `.safety` |
  | asleep (stays asleep) | `.safety.above(.coveringEyes)` |
  | asleep (Nap Now) | `.command` |
  | petting | `.attention` |
  | breakNudge | `.wellbeing` |
  | typing | `.work` |
  | dozingAtKeys | `.work.above(.typing)` |
  | asleep (sleep due) | `.rest` |
  | routine | `.rest.above(.asleep).below(.watchingVideo)` |
  | watchingVideo | `.rest.above(.asleep)` |
  | newYearsEve | `.rest.above(.watchingVideo)` |
  | drowsy | `.ambient` |
  | idle | `.fallback` |

- [ ] **Step 1: Write the failing tests** in `RankTests.swift`:
  - `relationsOrderABand`: three ranked test entries in `.ambient` (a above b, b above c) resolve to 300, 310 and 320 for c, b, a.
  - `anUnorderedPairIsReported`: two ranked entries in one band with no relation give exactly `"x and y (band 300): say which wins"`.
  - `aCycleIsReported`: `"ranks cycle in band 300 through x"`.
  - `aRelationToAnAbsentEntryIsReported`: `"x ranks against y, which has no entry in band 300"`.
  - `ranksLiveBesideFixedNumbers`: a ranked entry at `.ambient` plus a fixed `.ambient - 40` gives no problems, with 300 and 260.
  - `switchesDoNotReorder`: with Popcorn off, routine still sits between asleep and watchingVideo in `catalog.modes.transitions` order (relations are static).
  - `theStandardOrderIsKept`: the order of the standard transitions' targets by priority equals today's: dragged, asleep (stays), coveringEyes, asleep (Nap Now), petting, breakNudge, dozingAtKeys, typing, newYearsEve, watchingVideo, routine, asleep, drowsy, idle.

  Record today's order from `BehaviorCatalog.standard.modes.transitions` before changing anything, and paste it as the expected list.
- [ ] **Step 2: Run** `make test`. Expected: the build fails (`rank:` missing).
- [ ] **Step 3: Implement** `Rank` and resolution, convert the standard entries, and update `ModeTreeTests` and `BehaviorStrategyTests` where they assert numbers. Assert orders instead, and record a ruling.
- [ ] **Step 4: Run** `make test`. Expected: all pass, and golden fixtures unchanged. That is the proof that the order is the same.
- [ ] **Step 5: README:**
  - Rewrite the priorities paragraph: bands as before; within a band, `rank: .rest.above(.asleep).below(.watchingVideo)`; the catalog numbers them and reports any pair you haven't ordered.
  - Update the Zoomies example to `rank: .ambient.below(.drowsy)`, if the example module still builds that way, else keep its fixed number and say why.
- [ ] **Step 6: Commit:** "refactor: moods ranked by relation — a mood says what it beats and yields to; the tree numbers them and names any pair left unordered"

### Task 4: Friction — the Settings order and the golden format

**Files:**
- Modify:
  - `CatKit/Behavior/StandardCatalog.swift`
  - `CatKitTests/SwitchesTests.swift`
  - `CatKitTests/BehaviorGolden/GoldenScenarios.swift`
- Test: in those files.

**Interfaces:**
- **`BehaviorCatalog.settingsRanking: [ModuleID]`:** the existing order list, made a static. `settingsOrder` uses it.
- **`static func settingsOrderProblems(_ modules: [any BehaviorModule]) -> [String]`** returns `"\(id) has no place in Settings › Behavior (BehaviorCatalog.settingsRanking)"` for each switchable module not in `settingsRanking`.
- **`GoldenFormat`** (in `GoldenScenarios.swift`):
  - `static let columns: [WritableKeyPath<Pose, CGFloat>]`: today's `Pose.scalarChannels` without `\.duck`, in order.
  - `static let added: [(name: String, key: WritableKeyPath<Pose, CGFloat>)] = [("duck", \.duck)]`.
  - The writer writes `columns` where it writes scalar channels today, and at the end `name value` for each `added` channel that is non-zero. The `duck` special cases go.

- [ ] **Step 1: Write the failing tests:**
  - `aFeatureWithoutASettingsPlaceIsReported`: `settingsOrderProblems(standardModules + [a switchable test module "extra"])` equals `["extra has no place in Settings › Behavior (BehaviorCatalog.settingsRanking)"]`; the standard modules give `[]`.
  - `everyPoseChannelIsInTheTraceFormat`: every key in `Pose.scalarChannels` is in `GoldenFormat.columns` or `GoldenFormat.added`, exactly once.
- [ ] **Step 2: Run** `make test`. Expected: the build fails (`settingsOrderProblems` and `GoldenFormat` missing).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `make test`. Expected: all pass, fixtures unchanged.
- [ ] **Step 5: Commit:** "chore: a feature without a place in Settings fails the tests; the golden trace format is list-driven (new pose channels are one line)"

### Task 5: Friction — `BehaviorPreview`

**Files:** `CatKit/Behavior/Preview.swift` → `CatKit/Behavior/BehaviorPreview.swift`, and every use: modules' `*Previews.swift`, `Module.swift`, `CatalogBuilder.swift`, `PreviewPlayer.swift`, the tests, `catsnap/main.swift`, `Catav/UI/Settings/BehaviorPreviewStage.swift` (drop the `CatKit.` qualification) and `README.md`.

- [ ] **Step 1: Rename** the type `Preview` to `BehaviorPreview`, with `git mv` for the file. `PreviewStep`, `PreviewTarget` and `PreviewPlayer` keep their names.
- [ ] **Step 2: Run** `make test` and `make build`. Expected: both pass. A rename has no failing test of its own, so the compiler and the suite are its proof.
- [ ] **Step 3: Commit:** "chore: Preview → BehaviorPreview (no clash with SwiftUI's Preview)"
