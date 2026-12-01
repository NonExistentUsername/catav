# Keyboard backlight: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** The cat's keyboard is backlit in sync with the Mac's real keyboard backlight, off, or at a custom brightness (design §5).

**Architecture:**
- **The app** (`Catav/`) reads the level through CoreBrightness dynamically, about once a second, and only while it's needed. It sends `KeyboardBacklightChanged` on change.
- **The module** (`CatKit/Modules/Backlight/`) keeps the level and reports a `keyboardBacklight` prop whose drawing returns `KeyboardLighting` (engine Task 3).

**Spec:** `docs/superpowers/specs/2026-12-02-next-features-design.md` §5. The spike on this Mac (Mac16,8): `copyKeyboardBacklightIDs`, `brightnessForKeyboard:`, `isBacklightDimmedOnKeyboard:` and `isBacklightSuppressedOnKeyboard:` all work.

## Global constraints

- Golden fixtures are unchanged.
- No polling unless the module is on and set to Sync.
- The reader never crashes: any missing class, selector or ID means "no backlight".
- Never commit the New Year draft files.
- Commit messages end with the Claude-Session line.

## Review focus

1. Switching Sync → Off → Custom → Sync live: the polling starts and stops, and the glow follows without a flash.
2. The Mac's backlight auto-dims after inactivity: the cat's keyboard dims too (dimmed counts as 0).
3. A Mac without a backlit keyboard: Sync shows nothing and nothing errors.
4. The prop is reported on every tick: it must not allocate per tick beyond today's props.
5. Custom at 10 %: still visible.

---

### Task 1: The module: stimulus, fact, prop and lighting

**Files:**
- Create `CatKit/Modules/Backlight/`:
  - `KeyboardBacklightModule.swift`
  - `KeyboardBacklightChanged.swift` (stimulus + fact + projection)
  - `KeyboardBacklightProp.swift`
- Modify `StandardCatalog.swift`.
- Test: `CatKitTests/BacklightTests.swift`.

**Interfaces:**
- Produces:
  - `ModuleID.keyboardBacklight`.
  - `KeyboardBacklightModule.mode = SettingKey<Double>(.keyboardBacklight, "mode", default: 0)`: a choice "Sync with this Mac" 0, "Off" 1, "Custom" 2. Footnote: "Sync needs a Mac with a backlit keyboard."
  - `KeyboardBacklightModule.brightness = SettingKey<Double>(..., "brightness", default: 0.6)`: a slider 0.1…1, `shownWhen: mode, equals: 2`.
  - `KeyboardBacklightChanged: Stimulus { level: Double? }`.
  - `KeyboardBacklight: Fact { reported: Double? }`.
  - `PropID.keyboardBacklight`.
  - `KeyboardBacklightModule.wantsReadings(_ settings: ModuleSettings) -> Bool` (on and Sync), for the app.
  - `static func shown(_ level: Double) -> CGFloat { pow(level, 0.6) }`.

- [ ] **Write the failing tests:**
  - `syncFollowsTheMac`: a report of 0.5 gives the prop's fill 0.5. A report of nil, or no report, gives no prop.
  - `offShowsNothing` and `customUsesTheSlider` (0.3 gives fill 0.3).
  - `lightingFollowsTheLevelSmoothly`: the drawing's lighting is `shown(level) · shown(pop-in)`. After a jump from 0.2 to 1 it is between them at 0.2 s and at the target by 0.5 s.
  - `stimulusCarriesNoText`: add `KeyboardBacklightChanged` to the privacy test's list.
  - `wantsReadingsOnlyForSync`.
- [ ] **Run:** `make test`. Expected: build fails.
- [ ] **Implement.** The drawing has no layers (`parts: []`) and keeps its own smoothed level with half-life 0.12 s, using the pose clock for dt. Register the module after Dozing; update the catalog-shape tests.
- [ ] **Run:** `make test`. Expected: all pass, fixtures unchanged.
- [ ] **Commit:** "feat: a keyboard backlight feature — sync with the Mac, off, or custom"

### Task 2: The app reads the Mac's level

**Files:**
- Create `Catav/Input/KeyboardBacklightReader.swift`.
- Modify `Catav/App/AppModel.swift` (the activity poll).

**Interfaces:**
- Produces: `final class KeyboardBacklightReader { func level() -> Double? }`.
  - It returns nil if CoreBrightness, the class, the selectors or the keyboard ID aren't available.
  - It returns 0 when the backlight is dimmed or suppressed.
  - Otherwise it returns the brightness, clamped to 0…1.

- [ ] **Write the failing test** (CatKit side, `BacklightTests`): `changesOnlyPastOnePercent`, for `KeyboardBacklightModule.shouldReport(old:new:)`: nil→0.5 yes, 0.5→0.505 no, 0.5→0.52 yes, 0.5→nil yes.
- [ ] **Run:** `make test`. Expected: build fails.
- [ ] **Implement:**
  - The reader: `dlopen` CoreBrightness, then `NSClassFromString("KeyboardBrightnessClient")`. Call methods through IMP casts, as in the spike. The ID is the first one from `copyKeyboardBacklightIDs`.
  - AppModel, on its existing activity poll timer: when `wantsReadings`, read the level at most once a second (a timestamp gate), and send the stimulus when `shouldReport`. Turning Sync off clears the last value.
- [ ] **Run:** `make test` and `make build`. Expected: all pass, the app builds.
- [ ] **Try it:** run the built app with `-CatavEnergyProbe`? No: run a tiny check via `swift` against the reader file in the app target? Instead, add `-CatavBacklightProbe`, which prints the level 5 times, a second apart, and quits. Run it. Expected: the same value as the spike (≈0.05 here), or nil on a Mac without a backlight.
- [ ] **Commit:** "feat: the app reads the Mac's keyboard backlight for Sync"

### Task 3: Look, Settings and docs

- [ ] **Look:** add catsnap scenarios `backlight` (custom 0.25 and 1 at the default size and Large; dark and light keyboards). Check:
  - the legends glow without blooming into mush;
  - the gaps glow faintly;
  - the light keyboard theme still reads.
- [ ] **Settings snapshot:** the Keyboard backlight section shows the choice, and Brightness only for Custom.
- [ ] **Bench:** `make bench` still passes. The backlight is drawn only on change, so the cost is about 0.
- [ ] **README:** "Using it" gets a line, and "Privacy" says the app reads the keyboard's backlight level, a number.
- [ ] **Commit:** "docs: keyboard backlight"
