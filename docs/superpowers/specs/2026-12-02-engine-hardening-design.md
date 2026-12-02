# Catav: engine hardening before new features (design)

*Status: approved by the user · 2026-12-02 ("Yes, fix the first three before new features and let's fix friction items", then "I approve" on the proposal below). Marked **[call]**: Claude's.*

## Intent

Building 13 features showed three weak spots where features meet, plus some friction for whoever adds the next one. Fix them now, before new features, without changing how the cat behaves: the golden traces stay byte-identical.

## 1. The brain owns randomness

**Problem.** Routines (`RoutinesFact.swift`, `random(t, …)`) and Dozing (`DozeFact.swift`, `Doze.random`) seed their random choices from the brain's clock. On the desktop cat that clock is the Mac's uptime, so the same seed doesn't give the same cat, and previews needed a workaround.

**Design.**
- `BrainFacts` carries the cat's `seed` (set by `CatBrain`).
- `facts.random(_ module: ModuleID, draw: UInt64, in: ClosedRange<Double>) -> Double` returns a number derived only from the seed, the module's id and the draw number, never the time.
- Each module keeps its own draw counter in its fact, so modules don't disturb each other's draws.
- Routines and Dozing switch to it. The README's "Adding a behavior" says to never seed from the time.

**Test.** The same seed and the same events, with the clock started at 0 and at 100 000, give identical decisions: two hours away (routines, naps), then a long typing stretch (dozing).

## 2. One sensor loop in the app

**Problem.** The cat's side is right. Forgetting the backlight level when Sync isn't wanted is deliberate: it stops an old level flashing on return. The weakness is in the app. Each polled sensor hand-codes four things:
- when to read it;
- how often;
- what to send on a change;
- what to do when it stops or starts being wanted (`pollBacklight()` and `pollVideo()` in `AppModel`, both re-run on every settings change).

**Design.**
- **`SenseLoop` in CatKit,** pure logic and testable. A sensor is declared once as a `PolledSense`:
  - `wanted(settings, catOnScreen)`;
  - `every` (loop ticks between reads);
  - `read()`;
  - `changed(old, new)`, `!=` by default;
  - `stimulus(reading)`;
  - an optional `offReading`, sent when it stops being wanted if the last sent reading differs.
- **The loop:**
  - reads a wanted sensor every `every` ticks, and at once when it becomes wanted;
  - sends only changes;
  - forgets the last reading when a sensor stops being wanted, so the next read always reports.
- **`AppModel`** declares the backlight (every second, only while Sync is wanted, no off reading) and the video sensor (every 2 s, while Popcorn is on and the cat is on screen, off reading `false`). It ticks the loop every 0.5 s and on every settings change. The two `poll…` functions and their bookkeeping go.
- **The cat's behavior is unchanged.**

**[call]** Headphones (pushed by the system) and the always-on reports (idle times, date, Secure Input, modifiers) stay as they are.

## 3. Ranking by relation

**Problem.** A mood's entry picks a number within a band (`.rest + 15`). Picking right means knowing every other feature. The "routine interrupts a video" bug came from this.

**Design.**
- **`Rank`:** a band (a `Priority`) plus `above: [Mode]` and `below: [Mode]`, written `.rest.above(.asleep).below(.watchingVideo)`.
- **Two kinds of entry:** `Entry` and `Transition` take either `rank:` (relative) or `priority:` (an explicit number, kept for tests and benchmarks).
- **The tree resolves ranks when built.** Within each band, ranked entries are ordered by their relations (transitively). They get numbers from the band's base upward in steps of 10 (fewer than 10 apart only if a band holds more than five; never past +40).
- **Problems reported at build:**
  - two ranked entries in one band with no declared order: "X and Y (band rest): say which wins";
  - a cycle;
  - a relation to a mode with no entry in that band;
  - a band with more than 41 ranked entries;
  - existing ties against fixed numbers still reported as ties.
- **Every standard entry uses `rank:`.** Today's order is kept: asleep < routine < watchingVideo < newYearsEve; typing < dozingAtKeys; coveringEyes < asleep (staying asleep). The golden traces hold mode names, not numbers, so they stay identical.
- **The README** priorities section describes ranks.

## 4. Friction

- **Settings order:**
  - `BehaviorCatalog.settingsRanking: [ModuleID]` holds Settings' display order.
  - `settingsOrderProblems(_ modules:)` reports a switchable feature missing from it.
  - A test holds the standard catalog to it, so a new feature without a place fails `make test` (today it silently goes last).
- **Golden trace format:**
  - The writer is list-driven. The columns frozen with the fixtures are `GoldenFormat.columns`.
  - Channels added later are written as `name value` when non-zero, from `GoldenFormat.added` (today: `duck`).
  - A test fails if a pose channel is in neither list, so adding one is a one-line entry, not a writer change. Fixtures unchanged.
- **Naming:**
  - `Preview` becomes `BehaviorPreview` (no clash with SwiftUI's `Preview`).
  - `PreviewStep`, `PreviewTarget` and `PreviewPlayer` keep their names.

## Constraints

- **Behavior:** the golden traces stay byte-identical. `make test`, `make build` and `make bench` stay green.
- **Privacy:** no text anywhere; no networking.
- **Workflow:** one branch, `feature/engine-hardening`. Built natively, then one fresh review of the whole branch. The user decides the merge.

## Non-goals

- New features.
- Pair-wise interaction tests between moods (weakness 4).
- Splitting the renderer (weakness 6).
- The prop `fill` encoding (weakness 5).
