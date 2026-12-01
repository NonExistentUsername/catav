# Dozing while typing: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** After a long typing stretch the cat nods off at the keys while its paws keep typing, jerks awake now and then, and is "caught napping" when you stop (design §4).

**Architecture:** One module, `CatKit/Modules/Dozing/`:
- a projection keeps the stretch and the doze cycle;
- a child mode of typing poses the sleepy cat;
- a gesture plays the start;
- a module layer adds the head bob.

The key mirror is mode-independent, so the paws need no change.

**Spec:** `docs/superpowers/specs/2026-12-02-next-features-design.md` §4.

## Global constraints

- **Golden fixtures** unchanged.
- **Mirroring:** every key still lands while it dozes.
- **Defaults:** the module is on by default, and "Nods off after" defaults to 45 min (2700 s).
- **Never commit** the New Year draft files.
- **Commit messages** end with the Claude-Session line.

## Review focus

1. Typing through a password field (cover eyes) while dozing: privacy wins, and the dozing pose never covers it.
2. The break reminder at 50 min: the nudge outranks the doze (wellbeing 600 > work + 10).
3. The module switched off mid-doze: the cat wakes at once, with no stuck Zzz.
4. A pause under 2 minutes: the stretch continues. A longer pause starts a new stretch.
5. Bedtime: half the stretch.

---

### Task 1: The stretch, the cycle and the mode

**Files:**
- Create `CatKit/Modules/Dozing/`:
  - `DozingModule.swift`
  - `DozeFact.swift`
  - `DozingAtKeysMode.swift`
  - `CaughtNappingGesture.swift`
- Modify `StandardCatalog.swift` (after Christmas).
- Test: `CatKitTests/DozingTests.swift`.

**Interfaces:**
- Produces:
  - `ModuleID.dozing`; `DozingModule.after = SettingKey<Double>(.dozing, "after", default: 2700)`, a choice: "20 minutes" 1200, "45 minutes" 2700, "90 minutes" 5400.
  - `Doze: Fact` with `stretchStart: TimeInterval?`, `lastKey: TimeInterval`, `dozingUntil: TimeInterval?` and `alertUntil: TimeInterval`.
  - `DozeProjection`.
  - `Mode.dozingAtKeys`; `ModeSpec.dozingAtKeys` (parent `.typing`, entry from `[.typing]` at `.work + 10` when `Doze.dozingUntil > t`).
  - `Gesture.caughtNapping`, priority `.work`.

**Cycle rules (the projection):**
- A key-down at `t`:
  - If `t - lastKey >= 120` or there's no stretch, the stretch starts at `t`.
  - `lastKey = t`.
- `tick`:
  - The module off, or the stretch shorter than `after` (halved at bedtime): `dozingUntil = nil`.
  - Otherwise, if not dozing and `t >= alertUntil`: `dozingUntil = t + 20…40`.
  - When a doze ends: `alertUntil = t + 60…180`.
  - Random from `SplitMix64(seed: UInt64(stretchStart * 1000))` advanced by the count of dozes so far.
- Typing stopping is handled by the mode (typing leaves after 1.5 s), not the cycle.

- [ ] **Write the failing tests:**
  - `noDozeBeforeTheStretch`: typing 4 keys per second for 1190 s with `after = 1200` stays in `typing`.
  - `nodsOffAfterTheStretch`: the same typing past 1200 s reaches `dozingAtKeys` by 1201.
  - `wakesNowAndThenAndNodsOffAgain`: from 1200 to 1600, the mode leaves `dozingAtKeys` (for `typing`) within 41 s of entering, and enters again later.
  - `caughtNappingWhenTypingStops`: typing stops at 1210; within 2 s the output has a `caughtNapping` gesture and the mode isn't `dozingAtKeys`.
  - `pawsKeepTyping`: every key from 1200 to 1230 lands (`TestCat` landed keys equal those sent).
  - `aShortPauseKeepsTheStretch` / `aLongPauseStartsOver`: a 100 s pause keeps it; a 130 s pause resets it.
  - `bedtimeHalvesTheStretch`: bedtime on, 600 s, dozing.
  - `switchOffWakesAtOnce`: the module off at 1210 leaves `dozingAtKeys` by 1210.2.
- [ ] **Run:** `make test`. Expected: build fails.
- [ ] **Implement:**
  - **The mode's traits:**
    - `UsesPose(DozingAtKeysPose())`: from `TypingPose` with eyes 0, head dy +6, headTilt −0.06, ears 0.25, lidTilt 0.15, pupil 0.6.
    - `Zzz(after: 2)`, `Blinking(false)`, `Breathing(scale: 1.2, period: 4.0, sighs: false)`.
    - `UsesLifecycle(DozingLifecycle())`, whose `willExit` returns `[.gestureFirst(.caughtNapping)]`.
    - `StatusText("Typing in its sleep")`.
    - It inherits the active frame rate.
  - **The `caughtNapping` clip, 0.9 s:** eyes go 1.25 at 0.08 s, then a head snap up (headY −3), ears −0.4, a quick head shake (headTilt ±0.1 at 0.25 s and 0.4 s), and a blink at 0.7 s.
  - Register the module in `standardModules` after Christmas.
  - Update the catalog-shape tests.
- [ ] **Run:** `make test`. Expected: all pass, fixtures unchanged.
- [ ] **Commit:** "feat: the cat can nod off at the keys after a long stretch of typing"

### Task 2: The bob, the look, and the docs

**Files:**
- `CatKit/Modules/Dozing/DozeBobLayer.swift`
- `catsnap/Scenarios.swift`
- `README.md`

- [ ] **Write the failing test** `headBobsWhileDozing`: in `dozingAtKeys` the head's `headOffset.dy` varies by at least 1.5 over 6 s. In `typing` it doesn't vary from the layer.
- [ ] **Run:** `make test`. Expected: fails.
- [ ] **Implement** `DozeBobLayer` (after "modePose"), active while the mode path contains `.dozingAtKeys`:
  - It adds `1.2 · sin(2π t / 3)`, plus a deeper dip every 4th cycle (+2.5, then a little catch back up). Scaled by `ctx.motion`.
  - It fades in over 1 s.
- [ ] **Run:** `make test`. Expected: all pass.
- [ ] **Look:** add catsnap scenario `dozing` (with config `after 60`, typing from 1 s to 75 s; captures 58–75 s), and check the art: sleepy at the keys, paws typing, the Zzz clear of the keys.
- [ ] **Update the README** "Using it": a line for dozing.
- [ ] **Commit:** "feat: a dozing cat's head bobs as it types; docs"
