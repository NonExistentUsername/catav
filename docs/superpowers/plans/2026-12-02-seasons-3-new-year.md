# Seasons delivery 3, New Year: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** New Year in the cat's corner:
- garlands of real-looking light strings around the keyboard (6 color sets × 8 light modes);
- a knitted holiday scarf;
- fireworks on New Year's Eve, which the cat glances up at;
- the number-row countdown;
- a midnight finale with confetti while the cat holds up a sparkler.

**Architecture:** One module, `CatKit/Modules/NewYear/`, built only from engine capabilities:
- props see the keyboard and have variants;
- the neck anchor;
- keyboard lighting;
- wake calls;
- the running calendar.

All timing is a pure function of the local time. The art ports the approved draft `CatKit/Render/NewYearSpike.swift`, which this delivery deletes along with its two `// SPIKE` hook lines.

**Spec:** `docs/superpowers/specs/2026-12-01-seasons-design.md` §2, §4, §7 (Delivery 3), §8, and `2026-12-02-next-features-design.md` §3 (the builder's calls).

## Global constraints

- **Golden fixtures are unchanged.** No golden scenario sends a date.
- **Settings, in this order:**
  - `when`: choice "Around New Year (Dec 27 – Jan 7)" 0 · "Holiday season (Dec 1 – Jan 15)" 1 · "Always" 2.
  - `garlands`: toggle, true.
  - `colors`: choice, shown while garlands is on: "Classic multicolor" 0 · "Warm white" 1 · "Cool white" 2 · "Red & green" 3 · "Blue & silver" 4 · "Gold" 5.
  - `lightMode`: choice, shown while garlands is on: "Combination" 0 · "Steady" 1 · "Twinkle" 2 · "Slow fade" 3 · "Chase" 4 · "In waves" 5 · "Alternating flash" 6 · "Random sparkle" 7.
  - `scarf`: toggle "Holiday scarf", true.
  - `fireworks`: toggle, true.
  - Module title "New Year"; summary "Garlands, a holiday scarf and fireworks at midnight."
- **The fireworks evening:**
  - Dec 31 from 18:00 to Jan 1 00:30, local time.
  - Under "Always", every evening.
  - Under "Holiday season", Dec 31 only.
- **The mood** runs 23:59:30–00:01:00 at `.rest + 80`.
- **The countdown:** 23:59:50 lights `0`, then `9`, `8` … `1` at 23:59:59.
- **The finale:** from 00:00:00, 12 bursts over 10 s and confetti for 15 s. The sparkler is held for 10 s.
- **Energy:** the garland and fireworks together add ≤ 333 µs per frame in the renderer bench. The garland updates its layers only when a bulb's brightness changes by more than 0.02.
- **Commit messages** end with the Claude-Session line. Stage the renderer with `/tmp/stage-renderer.sh` until Task 6 deletes the draft.

## Review focus

1. **A sleeping cat at 23:59:30:** it wakes for the countdown and finale, then dozes again. Under Nap Now it sleeps through it all, but the fireworks still show.
2. **Typing through midnight:** the fireworks, countdown and confetti play, while the glances and sparkler wait (typing outranks the mood).
3. **"Always":** the scarf and garlands show every day, and the fireworks run every evening, finale included, every midnight.
4. **The keyboard layout changes** (ANSI/ISO/JIS) while garlands show: the string follows the new outline.
5. **A theme with a bow tie:** hidden under the scarf, and back after.

---

### Task 1: The module, its windows and options

**Files:** create `CatKit/Modules/NewYear/NewYearModule.swift` and `NewYearClock.swift`; modify `StandardCatalog.swift` (after Christmas); test `CatKitTests/NewYearTests.swift`.

**Interfaces:**
- Produces:
  - `ModuleID.newYear` and the settings keys above.
  - `NewYearModule.decorated(_ facts:) -> Bool`: the scarf and garland window. "Always" needs no date.
  - `NewYearClock.secondsFromMidnight(_ facts:, at t:) -> Double?`:
    - The seconds relative to the coming or past midnight while the fireworks evening applies: −21600 at 18:00 up to +1800 at 00:30.
    - Nil otherwise, or with the module or fireworks off.
    - It works across the day change between reports (`secondsIntoDay(at:)` runs past 86400 until the next report).

- [ ] **Write the failing tests:**
  - `decorationWindows`:
    - Dec 26 no, Dec 27 yes, Jan 7 yes, Jan 8 no.
    - Holiday season: Dec 1 yes, Jan 15 yes.
    - "Always" with no date: yes.
  - `fireworksEvening`:
    - Dec 31 at 17:59:59: nil. At 18:00: −21600. At 23:59:50: −10.
    - Jan 1 at 00:00:05: +5. At 00:30:01: nil.
    - Jun 3 at 21:00 under "Always": −10800. Under "Holiday season" on Dec 30: nil.
  - `acrossTheDayChange`: a report of Dec 31 at 86399.8, read 0.4 s later, gives +0.2.
- [ ] **Run:** `make test`. Expected: the build fails.
- [ ] **Implement.** Register the module (no props yet), and update the catalog-shape tests.
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Commit:** "feat: a New Year feature — when, garlands, colors, light mode, scarf and fireworks options"

### Task 2: The garland

**Files:** `CatKit/Modules/NewYear/Garland.swift` (the prop and drawing) and `GarlandLights.swift` (color sets and modes); tests in `NewYearTests`.

**Interfaces:**
- Produces:
  - `PropID.garland`, with variant = `colors * 10 + lightMode`.
  - `GarlandLights.sets: [[Bulb]]`, 6 sets, ported from the draft's `classic` and `warmWhite`, plus:
    - Cool white: body `0xDCEBFF`, core `0xFFFFFF`, glow `0xA9CCFF`.
    - Red & green: the draft's red and green.
    - Blue & silver: blue `0x2A5FEA`, and silver with body `0xE6EBF2`, core `0xFFFFFF`, glow `0xC9D6E8`.
    - Gold: body `0xF2B632`, core `0xFFF1C2`, glow `0xFFC245`.
  - `GarlandLights.brightness(mode: Int, bulb: Int, count: Int, t: TimeInterval) -> Double`, in 0.15…1, as in design §3. Combination switches mode every 30 s through 1…7.

- [ ] **Write the failing tests:**
  - `steadyIsConstant`.
  - `chaseStepsOneBulbEvery300ms`: bulb 0 is on at t=0, bulb 1 at t=0.3, and bulb 0 is off then.
  - `alternatingSwapsEvery600ms`.
  - `slowFadeBreathesTogether`: equal for every bulb, varying over 4 s.
  - `combinationChangesEvery30s`.
  - `garlandFollowsTheKeyboard`: the drawing made from ISO and ANSI scenes covers each outline (the route's bounding box contains `scene.keyboard` inset by 2).
  - `garlandShowsInWindowAndHidesWithItsToggle`: on Dec 28 the prop is present; with garlands off it is absent.
- [ ] **Run:** `make test`. Expected: the build fails.
- [ ] **Implement:**
  - Port the draft's `route` and bulb placement on `scene.keyboard`.
  - Each bulb has a static glass body. Its glow (halo + core) sits in a per-bulb sublayer whose opacity is the brightness, and an unlit dimmer over the glass has opacity `(1 − b) · 0.55`. Set them only when they change by more than 0.02.
  - Shown and leaving fade the whole garland.
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Look:** catsnap `newYearGarland`: classic and warm, steady and chase, at 480 px and Large. It should match the draft.
- [ ] **Commit:** "feat: New Year garlands — six real light-string color sets and the eight classic light modes"

### Task 3: The holiday scarf

**Files:** `CatKit/Modules/NewYear/HolidayScarf.swift` (the prop on `.neck`, porting the draft's `scarf` and `snowflake`).

- [ ] **Write the failing tests:**
  - `scarfInWindowAndToggle`.
  - `scarfStandsInForABowTie`: with a theme wearing `.bowTie`, `themeNeckShown` is false while the scarf shows.
- [ ] **Run:** `make test`. Expected: the build fails.
- [ ] **Implement.** The scarf pops in by scaling from the knot (100, 97), and leaves by fading.
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Commit:** "feat: the knitted holiday scarf"

### Task 4: Fireworks, and the cat glancing up

**Files:**
- `CatKit/Modules/NewYear/FireworksSchedule.swift`: pure.
- `Fireworks.swift`: the prop (fill = seconds from midnight + 21600) and its drawing.
- `GlanceUpRule.swift`: the rule, the `glanceUpLeft` and `glanceUpRight` gestures, and `NewYearProjection` keeping `NewYearFact.lastBurstSeen`.

**Interfaces:**
- Produces:
  - `struct Burst { time: Double; center: CGPoint; radius: CGFloat; sparks: Int; colors: (trail: UInt32, head: UInt32, tip: UInt32); right: Bool }`.
  - `FireworksSchedule.night(seed: UInt64) -> [Burst]`: times are seconds from midnight, sorted.
    - From −21600, a burst every 45–90 s, alternating sides.
    - From −30, every 8–12 s.
    - At 0…10, 12 finale bursts.
    - From +12 to +1800, every 60–120 s.
    - Centers: left sky x 18–52, y 16–48; right sky x 148–184, y 14–44. Radius 12–21.
    - 7 palettes, including the draft's gold and teal.
  - `FireworksSchedule.active(_ bursts:, at s:) -> ArraySlice<Burst>`: bursts aged 0…2.2 s.
  - `Gesture.glanceUpLeft` and `.glanceUpRight`: priority `.ambient`, clip 1.4 s (gaze up to that side, eyes 1.15, ears −0.2, a small head lift).

- [ ] **Write the failing tests:**
  - `noFireworksBefore18`.
  - `finaleAtMidnight`: 12 bursts in 0…10, and none in −10…0 except the every 8–12 s ones.
  - `scheduleIsTheSameEachRun`, for the same seed.
  - `catGlancesAtABurst`: an idle cat on Dec 31 at 20:00 plays a glance within 0.5 s of a burst's time, on the burst's side.
  - `noGlanceWhileTyping`.
  - `fireworksPropOnlyThatEvening`.
- [ ] **Run:** `make test`. Expected: the build fails.
- [ ] **Implement the drawing:**
  - A pool of 6 burst slots in `.backdrop`. Each slot is the draft's `burst` layers (3 trails, heads, tips), updated from the burst's age. A slot is hidden when free.
  - A rocket streak rises for 0.7 s before each burst, from y 104 to the center.
  - Confetti (the draft's pieces) lives in `.foreground` from 0 to 15 s after midnight. It falls 14 units/s with tumble from the clock, and fades out from 12 to 15 s.
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Look:** catsnap `newYearFireworks` (Dec 31 at 20:00, captures as a burst blooms) and `newYearFinale` (23:59:58 → 00:00:12).
- [ ] **Commit:** "feat: New Year's Eve fireworks; the cat glances up at each burst"

### Task 5: Midnight: the mood, the countdown and the sparkler

**Files:** `CatKit/Modules/NewYear/NewYearsEveMode.swift`, `Countdown.swift` (a prop with no layers that returns lighting), `Sparkler.swift` (the activity, and the prop on `.rightPaw` porting the draft's `sparkler`).

**Interfaces:**
- Produces:
  - `Mode.newYearsEve`, parent `.awake`, with entry `MidnightNear` (−30 ≤ s < 60) at `.rest + 80`.
  - `NewYearProjection` adds `.newYear` to `wakeCalls` while −30 ≤ s < 60 and removes it after.
  - `Activity.holdSparkler`: weight 0, 10 s. The right paw rises to about (124, 86) with a small circling wave, eyes bright, eye-smile 0.4.
  - The mood's activity strategy starts it once when s ≥ 0. The projection records `sparklerUntil` from `ActivityStarted`.
  - `PropID.countdown`: shown while −10 ≤ s < 0. It lights the digit for that second in white-gold `RGBA(0xFFE7A3)`, mixed from the keycap color over the first 0.15 s of each second.
  - `PropID.sparkler`: shown while `sparklerUntil > t`.

- [ ] **Write the failing tests:**
  - `countdownLightsZeroThenOne`: at s = −10 the lit key is `.zero`, at −1 it is `.one`, and at 0 there is none.
  - `sleepingCatWakesForMidnight`: asleep at −60, in `newYearsEve` by −29, and holds the sparkler from 0.
  - `napNowSleepsThroughIt`.
  - `typingOutranksTheMood`: typing from −40 to +20 stays in `typing`, and no sparkler starts until typing stops.
  - `moodEndsAfterAMinute`: out of `newYearsEve` by 61 s.
  - `stimuliCarryNoText`: no new stimuli.
- [ ] **Run:** `make test`. Expected: the build fails.
- [ ] **Implement.** Pose: eyes 1.12, pupil 0.75, ears −0.15, eye-smile 0.15, gaze at the person. Status "Counting down to the New Year". Calm frame rate.
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Look:** catsnap `newYearMidnight`: −12 → +12, the countdown keys, and the sparkler in the raised paw.
- [ ] **Commit:** "feat: midnight — the countdown on the number row, the finale and the sparkler"

### Task 6: Clean-up, Settings, energy, docs

- [ ] **Delete the draft:** remove `CatKit/Render/NewYearSpike.swift` and the two `// SPIKE` lines, and check `grep -rn NewYearSpike` is empty.
- [ ] **Settings snapshot:** the New Year section shows Colors and Light mode only while Garlands is on.
- [ ] **Bench:** add the garland (chase) and fireworks (finale) to `RendererBenchmark`. Expected: ≤ 333 µs per frame added. Record it in the README.
- [ ] **README:** add a "Using it" line (the windows, how to see it early, the settings), and the catsnap scenario names.
- [ ] **Run:** `make test` and `make bench`. Expected: both pass.
- [ ] **Commit:** "docs: New Year"
