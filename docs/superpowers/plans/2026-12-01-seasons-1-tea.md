# Seasons, Delivery 1: Calendar and Winter Tea Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** In winter, the cat watches videos with a steaming mug of tea instead of popcorn: the signed-off mug, sips and a refill. This rests on a calendar foundation that Christmas and New Year reuse.

**Architecture:**
- **Calendar:** the app sends a numbers-only `LocalTime` stimulus each activity poll, and a Core projection keeps a `CalendarDay` fact.
- **Popcorn gains a "Snack" option** (Auto, Popcorn, Tea). The snack is fixed when a viewing session starts.
- **Tea** is the same session, pace and counts as popcorn, with a `TeaMug` prop and `sipTea` / `refillTea` activities.
- **Motion:** the popcorn motion layer becomes a shared snack motion layer used by both props.
- **The clock:** props get an animation clock (`PropPose.clock`), so the steam can drift.

**Tech Stack:** Swift 6, Core Animation, Swift Testing, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-seasons-design.md` (approved; tea art signed off: "looks great")

## Global Constraints

- **Keep it simple** (user).
- **Golden fixtures** stay byte-identical, and `make test` passes at every commit. With no `LocalTime` received, the date is unknown, so nothing is seasonal and the snack is popcorn.
- **The mug's art is signed off.** Port `CatKit/Render/TeaSpike.swift`'s geometry and colors verbatim; the spike file is deleted when ported. The popcorn bucket's look and motion stay unchanged.
- **Privacy:** `LocalTime` carries only numbers. `stimuliCarryNoText` covers it.
- **Energy:** steam animates only while the mug is shown, at the current mood's frame rate. Nothing new is polled: `LocalTime` rides the existing 0.5 s poll.
- **Commits:** local only, on `feature/seasons`.

## Review Focus

1. **An unknown date** (the first moments after launch, every test, every golden scenario) gives popcorn and nothing seasonal. Pinned by `unknownDateIsNotASeason` (Task 1) and the unchanged popcorn tests.
2. **The snack is fixed for a session:** a date crossing into March, or the setting changing mid-session, doesn't swap the cup until the next session. Pinned by `snackIsFixedForTheSession` (Task 2).
3. **A southern-hemisphere person** gets tea from June to August, not December. Pinned by `winterFollowsTheHemisphere` (Task 1).
4. **A sip cut short** (typing starts, or the session ends) puts the mug back down, never leaving it floating at the paw. Pinned by `aSipCutShortPutsTheMugDown` (Task 3).
5. **A date jump** (the Mac wakes days later, or the time zone changes) just updates the fact. Pinned by `dateJumpsJustUpdate` (Task 1).

---

### Task 1: Calendar foundation

**Files:**
- Create:
  - `CatKit/Behavior/Senses/LocalTime.swift` (the stimulus);
  - `CatKit/Behavior/Senses/CalendarFact.swift` (`CalendarDay` fact, `CalendarProjection`, `Hemisphere`);
  - `CatKitTests/CalendarTests.swift`.
- Modify:
  - `CatKit/Behavior/CoreModule.swift` (register `CalendarProjection` after today's projections);
  - `Catav/App/AppModel.swift` (send `LocalTime` in `pollActivity`);
  - `CatKitTests/StimulusTests.swift`;
  - `CatKitTests/CatalogBuilderTests.swift` (the projection order).

**Interfaces:**
- **Produces:**
  - `public struct LocalTime: Stimulus, Equatable { public var month: Int; public var day: Int; public var secondsIntoDay: Double; public var southern: Bool }`.
  - `public struct CalendarDay: Fact, Equatable`:
    - fields `known: Bool`, `month`, `day`, `secondsIntoDay`, `southern`;
    - `public var isWinter: Bool`: Dec–Feb north, Jun–Aug south; false when unknown;
    - `public func within(from: (month: Int, day: Int), through: (month: Int, day: Int)) -> Bool`: inclusive, wraps past New Year, false when unknown;
    - `public func secondsUntilMidnightEnding(month: Int, day: Int) -> Double?`: seconds left on that date before midnight, nil on other dates.

    It's named `CalendarDay` so it doesn't shadow Foundation's `Calendar`, which CatKit already uses.
  - `public struct CalendarProjection: Projection`, which keeps the fact from `LocalTime`.
  - `public enum Hemisphere { public static func isSouthern(region: String?) -> Bool }`. Its list: AU, NZ, AR, CL, UY, PY, ZA, NA, BW, LS, SZ, MZ, MG, BR, BO, PE, FJ.
  - **App:** each `pollActivity` sends `LocalTime` with the current local month, day and seconds into the day, plus `Hemisphere.isSouthern(region: Locale.current.region?.identifier)`.

- [ ] **Step 1: Write the failing tests in `CalendarTests`.**
  - **`unknownDateIsNotASeason`** (Review Focus 1): `CalendarDay.initial` gives `!isWinter`, `!within(from: (12, 1), through: (1, 15))`, and `secondsUntilMidnightEnding(month: 12, day: 31) == nil`.
  - **`winterFollowsTheHemisphere`** (Review Focus 3):
    - north: Dec 15, Jan 10 and Feb 28 → winter; Mar 1 and Jul 10 → not;
    - south: Jul 10 → winter; Dec 15 → not.
  - **`windowsWrapPastNewYear`:** `within(from: (12, 27), through: (1, 7))` is true on Dec 31 and Jan 7, false on Jan 8 and Dec 26. `within(from: (12, 20), through: (12, 26))` is true on Dec 20 and Dec 26, false on Dec 27.
  - **`secondsToMidnight`:** Dec 31 at 86390 s → 10; Dec 30 → nil.
  - **`dateJumpsJustUpdate`** (Review Focus 5): a brain receiving `LocalTime` for Dec 31, then for Jan 2, has the fact on Jan 2.
  - **`southernRegions`:** "AU" → true, "US" → false, nil → false.
  - Add `LocalTime(month: 12, day: 24, secondsIntoDay: 0, southern: false)` to `stimuliCarryNoText`.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test` (read its stdout). Expected: `** TEST BUILD FAILED **` (`LocalTime` is undefined).
- [ ] **Step 3: Implement.** Update `standardKeepsTodaysOrders` (the projections list gains `"CalendarProjection"` after `"RequestsProjection"`).
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: both succeed, with fixtures clean.
- [ ] **Step 5: Commit.** `git commit -m "feat: a calendar fact from the Mac's local date (numbers only)"`

---

### Task 2: The Snack option and tea in the brain

**Files:**
- Create:
  - `CatKit/Modules/Popcorn/TeaActivities.swift` (`sipTea` and `refillTea`, with clips and markers);
  - `CatKit/Modules/Popcorn/TeaMug.swift` (the prop; this task gives it a placeholder drawing, and Task 3 ports the art);
  - `CatKitTests/TeaTests.swift`.
- Modify:
  - `PopcornFact.swift`: the snack is fixed at session start, and sips and tea refills are counted like bites and popcorn refills;
  - `PopcornSnacking.swift`: picks by snack;
  - `PopcornBucket.swift`: shown only for popcorn;
  - `PopcornModule.swift`: the `snack` option, the activities and the prop; the summary becomes "Snacks beside the keyboard while a video plays — tea in winter.";
  - `CatKitTests/CatalogBuilderTests.swift` and `CatalogTests.swift` (catalog shape).

**Interfaces:**
- **Consumes:** Task 1's `CalendarDay`.
- **Produces:**
  - `public enum Snack: Sendable { case popcorn, tea }`, with `Popcorn.snack: Snack` (default `.popcorn`).
  - `PopcornModule.snack = SettingKey<Double>(.popcorn, "snack", default: 0)`, declared as a choice titled "Snack":
    - 0 = "Auto (tea in winter)";
    - 1 = "Popcorn";
    - 2 = "Tea".
  - When a session starts, the projection sets `snack` to `.tea` for choice 2, or for choice 0 when `facts[CalendarDay.self].isWinter`; otherwise `.popcorn`.
  - `Activity.sipTea` and `Activity.refillTea` (weights 0, `wakes: false`):
    - **sip clip:** about 1.8 s, with markers `"grab"` (the paw takes the mug), `"eat"` (the sip) and `"down"` (the mug is back on the desk);
    - **refill clip:** 1.0 s, with marker `"bottom"`.
  - `PropID.teaMug`, `struct TeaMug: Prop`. Its state is the fill while settled with `snack == .tea`; `PopcornBucket` shows only with `snack == .popcorn`.

- [ ] **Step 1: Write the failing tests in `TeaTests`.** Each helper cat receives `LocalTime` for a given date before the video starts.
  - **`autoMeansTeaInWinter`:**
    - Auto on Dec 15 (north) → after 4 s, `output.props` has `.teaMug` and not `.popcornBucket`;
    - Auto on Jul 10 → the bucket;
    - "Popcorn" on Dec 15 → the bucket;
    - "Tea" on Jul 10 → the mug.
  - **`teaKeepsPopcornsPace`:** "Tea", video on at 0, run to 340 s →
    - the first `sipTea` at 30 s;
    - the 16th snack activity is `refillTea`;
    - the fill goes 1 → 14/15 after the first sip.
  - **`snackIsFixedForTheSession`** (Review Focus 2): Auto, Dec 15, video on at 0. `LocalTime` for Mar 1 at 10 s, and a config with "Popcorn" at 12 s → still the mug at 20 s. Video off at 25, wait out the 20 s gap, video on at 50 → the bucket by 54.
  - **`unknownDateMeansPopcorn`:** Auto with no `LocalTime` → the bucket.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`Snack` is undefined).
- [ ] **Step 3: Implement.** The placeholder mug drawing is an empty scene part (Task 3 ports the art).
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: success, with fixtures clean; every existing popcorn test passes unchanged.
- [ ] **Step 5: Commit.** `git commit -m "feat: a Snack option — tea in winter, same session and pace as popcorn"`

---

### Task 3: The mug, its steam, and shared snack motion

**Files:**
- Modify:
  - `CatKit/Animation/Layers/PropsLayer.swift` (`PropPose.clock`);
  - `CatKit/Modules/Popcorn/TeaMug.swift` (the drawing, ported from `TeaSpike`);
  - `PopcornMotionLayer.swift`, renamed to `SnackMotionLayer.swift`;
  - `PopcornModule.swift` (two motion layers);
  - `catsnap/Scenarios.swift` (`tea` and `teaRefill` scenarios, and a `.localTime(month:day:)` event).
- Delete: `CatKit/Render/TeaSpike.swift`.
- Test: `CatKitTests/TeaTests.swift`, `PropsTests.swift`.

**Interfaces:**
- **Consumes:** Task 2's activities, markers and prop.
- **Produces:**
  - **`PropPose.clock`:** a `TimeInterval`, the animation time, which `PropsLayer` sets to `ctx.now` on every prop.
  - **`SnackMotionLayer(prop: PropID, bite: ClipID, refill: ClipID)`:** today's popcorn motion, generalized. It's registered twice, as `"popcornMotion"` (bucket, eat, refill) and `"teaMotion"` (mug, sip, refill). Its behavior:
    - one piece more until `"grab"`;
    - `holding` from `"grab"` to `"down"`; for popcorn, `"eat"` ends holding as today;
    - an empty heap or cup until `"bottom"`;
    - the same refill drop curve;
    - a cut clip ends `holding`.
  - **The mug's drawing**, with the spike's coordinates and colors and cx = 45:
    - a scene part (the mug at rest);
    - a `.leftPaw` part (the same mug, centered on `restPawL` plus an offset so the paw wraps its side), shown while `holding`, with the scene mug hidden;
    - the tea surface interpolated by fill between the spike's full and low positions;
    - steam wisps swaying and fading over time from `pose.clock`: each wisp with its own phase, sway about ±1.5 units, period about 2.6 s;
    - `leaving` and `drop` handled as the bucket does.

- [ ] **Step 1: Write the failing tests.**
  - **`aSipCutShortPutsTheMugDown`** (Review Focus 4): "Tea", video on at 0. A key at the first sip's start + 0.8 s (typing cuts activity clips) → no frame after 0.1 s past the key has `holding` on the mug.
  - **`steamDrifts`** (`@MainActor`): a mug drawing applied at `clock` 0 and at 1.3 has a different first steam wisp path.
  - **`mugIsHeldDuringASip`:** during a sip, the mug's `holding` is true between the `"grab"` and `"down"` marker times.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: failures (no steam, no holding yet).
- [ ] **Step 3: Implement.** Port the art verbatim, then delete `TeaSpike.swift`. The bucket's motion must still pass every popcorn test.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: success, with fixtures clean.
- [ ] **Step 5: Visual check.**
  1. Run `make snap SCENARIO=tea SNAPARGS="--size 480"`. The scenario: a winter date, video on at 0.5, with captures around the pop-in (3.2–4.2 s) and the first sip (30.4–32.4 s).
  2. Run `make snap SCENARIO=teaRefill`.
  3. Expected:
     - the mug matches `build/tea/full.png`;
     - the paw lifts the mug to the mouth, the cat sips with closed eyes, and the mug goes back;
     - the steam moves between frames;
     - the refill dips behind the keyboard and returns full.
  4. Iterate the sip keyframes until it reads cleanly. Also run `make snap SCENARIO=popcorn` and check the bucket is unchanged.
- [ ] **Step 6: Commit.** `git commit -m "feat: the tea mug — signed-off art, drifting steam, sips and refills"`

---

### Task 4: App, Settings and docs

**Files:** `README.md`; a Settings snapshot check (no code expected).

- [ ] **Step 1: Check Settings.** Render with `-CatavSnapshotUI /tmp/catav-ui`. Expected: the Popcorn section shows the "Snack" choice, nothing is clipped, and Settings' height is adjusted if needed.
- [ ] **Step 2: Update the README.**
  - **"Watching a video":** in winter (by your Mac's region), the cat sips tea instead; Settings › Behavior › Snack.
  - **"Privacy, precisely":** the cat gets the local date and time as numbers, for seasonal touches.
- [ ] **Step 3: Run the tests.** Run `make test && make build`. Expected: success.
- [ ] **Step 4: Commit.** `git commit -m "docs: winter tea"`
