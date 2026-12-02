# Idle routines: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** While you're away, the cat lives its day: it eats from a bowl, washes thoroughly, visits the litter box (ducking behind the keyboard) and naps, waking between naps for a routine (design §6).

**Architecture:** One module, `CatKit/Modules/Routines/`:
- a projection holds the schedule and raises a wake call;
- a `routine` mode plays the due routine's activity (weights 0: only here);
- props: the food bowl and the litter puffs;
- clips use the engine's duck channel (engine Tasks 4–5).

**Spec:** `docs/superpowers/specs/2026-12-02-next-features-design.md` §6.

## Global constraints

- **Golden fixtures unchanged:** nothing starts before 90 s of idleness.
- **Nap Now** is never interrupted.
- **The module** is on by default. "How often" defaults to Sometimes (1). Eats, Washes and Visits the litter box are all on.
- **Never commit** the New Year draft files.
- **Commit messages** end with the Claude-Session line.

## Review focus

1. **You return mid-routine** (a key, the pointer, petting): it ends at once, the bowl leaves, and a ducked cat pops back up, with no stuck duck.
2. **All three routine toggles off:** the cat naps as before. The module off: the same.
3. **Bedtime:** routines are rare and naps dominate.
4. **A very long absence (8 h):** routines respect their cooldowns, and naps fill the rest.
5. **A routine due while a video plays** (popcorn mode) or on New Year's Eve: the higher mood wins and the routine waits.

---

### Task 1: The schedule, the wake call and the routine mode

**Files:**
- Create `CatKit/Modules/Routines/`:
  - `RoutinesModule.swift`
  - `RoutinesFact.swift` (fact and projection)
  - `RoutineMode.swift`
  - `RoutineActivities.swift`, with placeholder clips: eat 30 s, wash 24 s, litter 16 s.
- Modify `StandardCatalog.swift`.
- Test: `CatKitTests/RoutinesTests.swift`.

**Interfaces:**
- **The module:**
  - `ModuleID.routines`, title "Routines while you're away", summary "Eats, washes and visits the litter box between naps."
  - `RoutinesModule.often = SettingKey<Double>(.routines, "often", default: 1)` (Rarely 0, Sometimes 1, Often 2).
  - Toggles `eats`, `washes` and `litter`, all default true.
- **The fact:** `enum Routine: String { eat, wash, litter }`; `Routines: Fact { due: Routine?, playingUntil: TimeInterval?, last: [Routine: TimeInterval], nextPickAt: TimeInterval?, napWakeAt: TimeInterval? }`.
- **The mode:** `Mode.routine`, `ModeSpec.routine` (parent `.resting`, entry when `due != nil` at `.rest + 25`; `.rest + 20` is taken by watchingVideo).
- **The activities:** `Activity.eatMeal`, `.wash` and `.litterTrip`, each with weight 0 and sleepyWeight 0.

**Schedule rules (`RoutinesProjection.tick`, all times brain seconds):**
- **Module off, or no toggle on:** clear `due` and the wake call.
- **Picking (`idle` = `t - lastInputAt`):** when awake (no `asleepSince`) with `idle >= max(90, drowsy delay)` and `t >= nextPickAt ?? 0`, pick:
  - **Weights:**
    - nap: 1.2, ×3 at bedtime;
    - eat: 0.5 if 2 h since it last ran;
    - wash: 0.7 if 30 min since;
    - litter: 0.35 if 3 h since.
    - Each routine's weight is × (0.5, 1, 2) by "How often", and 0 if its toggle is off.
  - **A routine** sets `due`.
  - **A nap** sets `nextPickAt = nil` (the cat goes on to sleep as today).
  - **After a routine,** `nextPickAt = end + 30…90`, and nap's weight ×1.5 for each routine already done in this absence.
- **While asleep:** once `asleepSince` is known, set `napWakeAt = asleepSince + 900…1800` if nil. At `napWakeAt`, if no Nap Now and a routine is pickable, pick among routines only: set `due` and add the wake call.
- **When the routine mode starts the activity:** `ActivityStarted` sets `playingUntil` and `last[r] = t`. When `t >= playingUntil`, clear `due`, `playingUntil` and the wake call.
- **Input during a routine** (`lastInputAt` newer than the pick): clear everything. Typing or petting take over anyway.
- **Randomness:** `SplitMix64(seed: UInt64(bitPattern: Int64(pickTime * 1000)))`.

- [ ] **Write the failing tests:**
  - `nothingBefore90Seconds`: the default config, idle 89 s: never `routine`.
  - `aRoutinePlaysAndEnds` (a forced seed where wash wins, via how-often Often and only Washes on): idle reaches `routine` with the `wash` activity started, then leaves `routine` when the clip ends.
  - `togglesAreHonoured`: with only Eats on, every routine is `eatMeal`.
  - `cooldowns`: two eats are at least 2 h apart over a 6 h idle run at 2 fps.
  - `wakesBetweenNaps`: asleep 1800 s, then a routine while asleep, then asleep again.
  - `napNowIsNeverInterrupted`: Nap Now held 2 h: never `routine`.
  - `typingEndsItAtOnce`: a key during eat goes to `typing` within a tick.
  - `goldenFixturesUnchanged`: covered by the suite.
- [ ] **Run:** `make test`. Expected: build fails.
- [ ] **Implement.** `RoutineActivities: ActivityStrategy` starts the `due` routine's activity when none is playing (`clock.activityUntil`), and otherwise nothing. Register the module after the backlight; update the catalog-shape tests.
- [ ] **Run:** `make test`. Expected: all pass, fixtures unchanged.
- [ ] **Commit:** "feat: routines while you're away — the schedule, the wake call between naps, the routine mood"

### Task 2: The art: the bowl, the meal, the wash, the litter trip

**Files:**
- `CatKit/Modules/Routines/FoodBowl.swift` (prop, `.foreground`, fill = kibble left)
- `LitterPuffs.swift` (prop, `.onKeyboard`, puffs above the keyboard's top edge from the clock)
- the real clips in `RoutineActivities.swift`
- `catsnap/Scenarios.swift`

- [ ] **Write the failing tests:**
  - `bowlShowsWhileEating`: the bowl prop is present only while `eatMeal` plays, and its fill goes 1 → 0 over the meal.
  - `puffsShowDuringTheLitterTrip`.
  - `duckReturnsToZero`: `pose.duck` is 1 at some point during the litter trip and back to 0 within 0.5 s of its end.
  - `typingDuringTheLitterTripPopsTheCatUp`: duck 0 within 0.5 s of a key.
- [ ] **Run:** `make test`. Expected: fails.
- [ ] **Implement the clips** (paws pulled wide while eating; Ink-style art):
  - **eatMeal, 30 s:**
    - 0–1.5 s: looks down at the bowl (eyes and gaze down, ears forward).
    - 1.5–2.2 s: paws spread to the keyboard's top-edge ends of the bowl (x 80 / 120).
    - Then the head lowers to dy +24 with eyes closed, and munches: 9 head bobs of ±1.2 at 2.6 Hz, mouth 0.3.
    - Every ~7 s, a pause: head up to dy +12, chewing, a glance at the person.
    - 27–30 s: licks its lips (tongue 1 twice), and the paws return.
  - **wash, 24 s:** the groom's lick-and-wipe on the right side twice (licks, three wipes over the ear), then the same mirrored with the left paw, chest licks (head down and turned, tongue), and a slow blink with an eye-smile.
  - **litterTrip, 16 s:**
    - 0–1.2 s: glances left and right.
    - 1.2–2.0 s: hops down (duck 0 → 1, with a little rise first).
    - 2.0–11 s: hidden. At 3.5 s and 4.2 s the ear tips peek (duck 0.88).
    - Scratch marker at 5–9 s.
    - 11–12 s: pops up (duck 1 → 0 with an overshoot), then a proud look: eye-smile, ears up, tail up.
  - **The food bowl:**
    - A ceramic bowl about 24 × 9 on the keyboard's top edge, centered, drawn in front of the head.
    - Glaze in the theme's accent tone (cream with a blue band), rim highlight top-left, inner shadow.
    - Kibble mound scaled by fill.
    - Two or three kibbles hop on each munch, from the pose clock.
  - **Litter puffs:** soft sand-colored puffs (0xD8C7A3 with lighter tops) rising 6–14 units above the keyboard's top edge, three per scratch, fading in 0.6 s.
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Look:** add catsnap scenarios `routineEat`, `routineWash` and `routineLitter` (forced activities). Check every phase at 480 px; iterate the art until it reads clearly at the Small size.
- [ ] **Commit:** "feat: routine art — the food bowl, a thorough wash, the litter-box trip"

### Task 3: Settings and docs

- [ ] **Settings snapshot:** the Routines section shows "How often" and the three toggles.
- [ ] **README:** a "Using it" line.
- [ ] **Commit:** "docs: routines"
