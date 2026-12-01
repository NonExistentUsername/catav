# Seasons, Delivery 2: Christmas Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Around Christmas (or as the person chooses), the cat wears the signed-off Santa hat while gentle snow falls in its corner, settling on the keyboard edge and its ear tips. Now and then the cat shakes the snow off its ears.

**Architecture:**
- **Engine: five more prop anchors,** so props can sit at the right depth:
  - behind the whole cat (far flakes);
  - in front of everything (near flakes);
  - on top of the keyboard but under the paws (the drift);
  - on each ear, rotating with it (the ear caps).
- **A `Christmas` feature module:**
  - a `When` option and Santa hat and Snow toggles;
  - a projection that records when Christmas became active;
  - three props: hat, falling snow, settled snow;
  - an animation layer for the shake-off.

**Tech Stack:** Swift 6, Core Animation, Swift Testing, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-seasons-design.md` (approved; the Christmas art signed off). Delivery 1 (calendar) is merged.

## Global Constraints

- **Keep it simple** (user).
- **Golden fixtures** stay byte-identical, and `make test` passes at every commit. With an unknown date and "Around Christmas" (the default), nothing shows.
- **The art is signed off.** Port `CatKit/Render/ChristmasSpike.swift`'s geometry and colors verbatim (hat, brim, pom-pom, flakes, drift, ear caps), and delete the spike file and its three hooks in `CatRenderer.swift`.
- **Everything stays in the cat's corner** (the user chose A).
- **Energy:** snow animates only while shown, at the mood's frame rate, as one batched shape per depth (not a layer per flake). Nothing new is polled.
- **Privacy:** no new stimuli.
- **Commits:** local only, on `feature/christmas`.

## Review Focus

1. **Turning Christmas off, or the window ending,** makes the hat and snow leave cleanly, and turning it back on brings them back. Pinned by `windowAndSwitchesShowAndHide` (Task 2).
2. **"Always" with an unknown date** still shows, because the person forced it. "Around Christmas" with an unknown date shows nothing. Pinned by `alwaysNeedsNoDate` (Task 2).
3. **Ear caps follow the ears when they flick or flatten,** never floating in mid-air. Pinned by `earPartsRotateWithTheEars` (Task 1).
4. **The shake-off never happens while typing or asleep.** The caps just reset. Pinned by `shakeOffOnlyWhenResting` (Task 3).
5. **The hat together with headphones:** the hat draws on top. Pinned by `hatDrawsOverHeadphones` (Task 2).

---

### Task 1: Five more anchors

**Files:**
- Modify:
  - `CatKit/Behavior/Props.swift` (`PropAnchor` cases);
  - `CatKit/Render/CatRenderer.swift` (the containers and `container(_:)`).
- Test: `CatKitTests/PropsTests.swift`.

**Interfaces:**
- **Produces:** `PropAnchor` gains five cases:
  - `.backdrop`: the bottom of the canvas, behind the shadow and body;
  - `.foreground`: the top of the canvas, above the paws and the existing paw parts;
  - `.onKeyboard`: right after the keyboard container, below the head and arms;
  - `.leftEar`, `.rightEar`: inside the ear groups `earL` / `earR`, after the ear shapes, so they rotate with the ear.

  Parts are drawn in canvas coordinates as at rest, as for every anchor.

- [ ] **Step 1: Write the failing tests.**
  - **`anchorsDrawAtTheirDepth`:** a test prop with one part per new anchor, in a renderer. Compare indexes in `canvas.sublayers` (or each container's position among its siblings):
    - backdrop is below the body;
    - onKeyboard is above the keyboard container and below the head group;
    - foreground is above everything else.
  - **`earPartsRotateWithTheEars`** (Review Focus 3): with `pose.earL = 0.6`, the left-ear part's canvas position (via `convert`) of the point (72, 23) moves compared with `earL = 0`, while the head part's doesn't.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test` (read its stdout). Expected: `** TEST BUILD FAILED **` (the anchors are undefined).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: success, with fixtures clean.
- [ ] **Step 5: Commit.** `git commit -m "feat: props can sit behind the cat, in front of everything, on the keyboard, or on an ear"`

---

### Task 2: The Christmas module

**Files:**
- Create, in `CatKit/Modules/Christmas/`:
  - `ChristmasModule.swift` (options, registration);
  - `ChristmasFact.swift` (the `Christmas` fact and `ChristmasProjection`);
  - `SantaHat.swift`;
  - `FallingSnow.swift`;
  - `SettledSnow.swift`.

  Each prop file gets a placeholder drawing in this task; Task 3 ports the art.
- Create `CatKitTests/ChristmasTests.swift`.
- Modify: `CatKit/Behavior/StandardCatalog.swift` (`ChristmasModule()` after `HeadphonesModule()`), and the catalog-shape tests.

**Interfaces:**
- **Consumes:** Task 1's anchors; Delivery 1's `CalendarDay`.
- **Produces:**
  - `ModuleID.christmas`; `ChristmasModule`, titled "Christmas", with the summary "A Santa hat and gentle snow around Christmas.", on by default.
  - **Options:**
    - `ChristmasModule.when`: `SettingKey<Double>(.christmas, "when", default: 0)`, a choice titled "When":
      - 0 = "Around Christmas (Dec 20–26)";
      - 1 = "Holiday season (Dec 1 – Jan 15)";
      - 2 = "Always";
    - `ChristmasModule.hat`: `SettingKey<Bool>(…, "hat", default: true)`, "Santa hat";
    - `ChristmasModule.snow`: `SettingKey<Bool>(…, "snow", default: true)`, "Snow".
  - `public static func isActive(_ facts: BrainFacts) -> Bool`:
    - choice 2 → true;
    - choice 1 → `CalendarDay.within((12, 1), (1, 15))`;
    - otherwise `within((12, 20), (12, 26))`.
  - **`Christmas` fact and projection:** the fact is `activeSince: TimeInterval?`. `ChristmasProjection.tick` sets it when `isActive` turns true and clears it when false; it reads the fact and the calendar each tick.
  - **Props.** `fill` carries the settled-snow amount; the others use 1.
    - **`SantaHat`** (`PropID.santaHat`): shown while active and the hat option is on.
    - **`FallingSnow`** (`PropID.fallingSnow`): shown while active and the snow option is on.
    - **`SettledSnow`** (`PropID.settledSnow`): shown under the same conditions as `FallingSnow`.
      - Its `fill` is the ear caps' amount: `((t - activeSince) mod 600) / 600`, building over 10 minutes, then resetting.
      - The drift's amount is the drawing's own: it rises 0 → 1 over 1200 s from the clock when the drawing first appeared (Task 3).

- [ ] **Step 1: Write the failing tests in `ChristmasTests`.** A helper sends `LocalTime` for a given date.
  - **`windowAndSwitchesShowAndHide`** (Review Focus 1):
    - Dec 24 → `santaHat` and `fallingSnow` in `output.props` within 0.1 s; Dec 27 → none;
    - with the snow toggle off, only the hat; with the hat toggle off, only snow;
    - with the module switch off, nothing; switched back on, back again.
  - **`seasonChoices`:** Dec 5 is "Around Christmas" → none, "Holiday season" → shown; Jul 4 is "Always" → shown.
  - **`alwaysNeedsNoDate`** (Review Focus 2): with no `LocalTime`, "Always" shows and "Around Christmas" doesn't.
  - **`earSnowBuildsAndResets`:** Dec 24, always active from t = 0: the settled-snow `fill` is about 0.5 at 300 s, about 0.98 at 590 s, and below 0.05 at 605 s.
  - **`hatDrawsOverHeadphones`** (Review Focus 5, `@MainActor`): in a renderer pose with both props, the santa hat's head part comes after the headphones part in the head container's sublayers.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: `** TEST BUILD FAILED **` (`ChristmasModule` is undefined).
- [ ] **Step 3: Implement.** Update the catalog-shape tests for the new module, projection and props.
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: success, with fixtures clean.
- [ ] **Step 5: Commit.** `git commit -m "feat: a Christmas feature — when, hat and snow options; the hat and snow props"`

---

### Task 3: The art, the snowfall and the shake-off

**Files:**
- Modify: `SantaHat.swift`, `FallingSnow.swift`, `SettledSnow.swift` (the drawings, ported from the spike).
- Create: `CatKit/Modules/Christmas/SnowShakeLayer.swift`.
- Modify:
  - `ChristmasModule.swift` (register the layer after `"props"`);
  - `catsnap/Scenarios.swift` (`christmas` and `christmasShake` scenarios).
- Delete: `CatKit/Render/ChristmasSpike.swift`, and its three hooks in `CatRenderer.swift`.
- Test: `CatKitTests/ChristmasTests.swift`.

**Interfaces:**
- **Consumes:** Task 2's props.
- **Produces:**
  - **`SantaHat` drawing:** one `.head` part with the spike's hat (cone, fold, brim shadow, arched fur brim, pom-pom), verbatim. It pops in about the brim's center and leaves by lifting and fading, like headphones.
  - **`FallingSnow` drawing:**
    - a `.backdrop` part (the far flakes) and a `.foreground` part (the near flakes);
    - each is one `CAShapeLayer` whose path is rebuilt from `pose.clock`;
    - the flakes (count, sizes and colors as in the spike) fall at 6–10 canvas units per second, sway ±2 units horizontally, and wrap from bottom to top. The same seed (2026) gives the starting positions;
    - near flakes avoid nothing while moving (they drift past the face).
  - **`SettledSnow` drawing:**
    - an `.onKeyboard` part (the drift, whose height scales with the drift amount from the drawing's own clock since it first appeared, 0 → 1 over 1200 s);
    - `.leftEar` and `.rightEar` parts (the caps, scaled by `fill`).
  - **`SnowShakeLayer`** (`"snowShake"`, after `"props"`):
    - when the settled snow's `fill` drops by more than 0.5 between frames (the caps reset) and the current mode is under `.resting`, it plays a 0.6 s head shake: `headTilt ±0.12` and the ears flicking twice;
    - it adds no motion in other modes.

- [ ] **Step 1: Write the failing tests.**
  - **`snowFalls`** (`@MainActor`): a `FallingSnow` drawing applied at clock 0 and at 1 has a different far-flake path.
  - **`shakeOffOnlyWhenResting`** (Review Focus 4):
    - idle cat, active from 0, run to 602 s at fps 10 → `pose.headTilt` swings past ±0.08 within 0.6 s after 600 s;
    - typing from 595 to 605 → no swing beyond ±0.03 in 600–601.
  - **`settledSnowGrows`** (`@MainActor`): the drift path's height at drift 0.1 is less than at drift 1.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test`. Expected: failures (the drawings are placeholders, and there's no shake layer).
- [ ] **Step 3: Implement.** Port the art verbatim, then delete the spike file and its hooks (`grep -n ChristmasSpike CatKit` must print nothing).
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test && make build`. Expected: success, with fixtures clean.
- [ ] **Step 5: Visual check.**
  1. Run `make snap SCENARIO=christmas SNAPARGS="--size 480"` (Dec 24, idle) and compare a frame with `build/xmas/both.png`: the hat, flakes, drift under the paws and the ear caps should match.
  2. Run `make snap SCENARIO=christmasShake` (the caps reset at 600 s): the head shakes.
  3. Run `make snap SCENARIO=headphones` with Christmas "Always" if needed: the hat sits over the band.
- [ ] **Step 6: Commit.** `git commit -m "feat: Christmas art — the signed-off hat, falling and settled snow, and the shake-off"`

---

### Task 4: Settings and docs

**Files:** `README.md`.

- [ ] **Step 1: Check Settings.** Render with `-CatavSnapshotUI /tmp/catav-ui`. Expected: a Christmas section with When, Santa hat and Snow, nothing clipped (the form scrolls).
- [ ] **Step 2: Measure the energy cost** (the spec's budget), without touching the person's installed app.
  - Add a `CATAV_BENCH`-gated test that runs a `CatRenderer` offscreen for 600 frames (an idle cat), with the Christmas props present and absent, timing `apply` in µs per frame.
  - At 30 fps, one percentage point of one core is about 333 µs per frame.
  - Expected: the increase is under 333 µs per frame.
  - Run `make bench` and record both numbers in the README.
- [ ] **Step 3: Update the README.** In "Using it": the Christmas line, and how to see it early ("Always" or "Holiday season").
- [ ] **Step 4: Commit.** `git commit -m "docs: Christmas"`
