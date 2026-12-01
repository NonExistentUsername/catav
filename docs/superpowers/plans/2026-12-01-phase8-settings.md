# Phase 8: Per-Feature Settings Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Settings › Behavior is generated from the feature modules: one section per switchable feature, with its switch and its declared options. The person's existing choices carry over, and the app reads every feature setting from the modules.

**Architecture:**
- **CatKit:** each declared option knows its module and storage key, and `ModuleSettingsStore` loads and saves `ModuleSettings` in `UserDefaults`, with a one-time copy of the old keys.
- **The app:** it keeps one `modules: ModuleSettings` instead of ten separate settings. It hands that to the cat's config and reads it for the purr synth, bedtime, the video sensor and the menu.
- **The Behavior tab** is a `ForEach` over the catalog's switchable modules.

**Tech Stack:** Swift 6, SwiftUI (grouped `Form`), Swift Testing, XcodeGen.

**Spec:** `docs/superpowers/specs/2026-12-01-modular-behaviors-design.md` §6 (approved)

## Global Constraints

- **Keep it simple** (user).
- **Golden fixtures** (`CatKitTests/BehaviorGolden/Fixtures/`) stay byte-identical, and `make test` passes at every commit. The cat's brain doesn't change.
- **Storage:**
  - a module's switch is stored under `catav.<module>.on`;
  - an option under `catav.<module>.<key>` (`"catav." + SettingKey.storageKey`).
- **Migration copies, never deletes:** an old key is copied to its new key only when the new key is absent. Old keys stay, so an older installed build that shares the preferences keeps working.
- **Only explicitly set values are stored.** Anything unset follows the module's default, so future default changes still reach people who never touched an option.
- **Settings look:** the same grouped macOS form style as the other tabs. Each feature section has:
  - a switch row with its title and summary, like today's two-line toggles;
  - its options, shown only while the switch is on (and their own `shownWhen` toggle is on).
- **Privacy and energy rules are unchanged.** The video sensor runs only while Popcorn is on and the cat is visible.
- **Commits:** local only, on `feature/phase8-settings`.

## Review Focus

1. **Existing choices carry over on first launch.** For example: sleep after 5 minutes, breaks on every 25 minutes, purr on at 0.8, bedtime off, popcorn off. Migration never overwrites a value already stored under the new key, and it keeps the old keys. Pinned by `legacyValuesCarryOver` and `migrationNeverOverwritesAndKeepsOldKeys` (Task 1).
2. **A stored value outside the declared choices** (for example, an older sleep delay of 45 s) round-trips unchanged, and Settings shows it as a "Custom" entry rather than an empty picker. Pinned by `saveThenLoadRoundTrips` (Task 1) and the visual check (Task 2).
3. **A feature that's off takes its app-side effects with it:**
   - Sleep off → no bedtime, and Nap Now isn't in the menu;
   - Petting off → no purr, even with "Purr when petted" on;
   - Popcorn off → the video sensor isn't polled.

   Pinned by `bedtimeFollowsSleepOptions` (Task 1) and Task 2's wiring.
4. **An option hidden by its `shownWhen` toggle, or by the feature's switch, keeps its value,** and shows the same value when visible again. Pinned by `saveThenLoadRoundTrips` (Task 1).
5. **A change in Settings reaches the running cat at once.** `observeSettings` tracks `settings.modules`. Checked in Task 2's wiring step.

---

### Task 1: Options know their module and key; storing and migrating them

**Files:**
- Modify: `CatKit/Behavior/ModuleSettings.swift` (`SettingSpec.module`, `SettingSpec.storageKey`, untyped access, `entries`).
- Create:
  - `CatKit/Behavior/ModuleSettingsStore.swift`;
  - `CatKitTests/ModuleSettingsStoreTests.swift`.
- Modify: `CatKit/Modules/Sleep/SleepModule.swift` (`isBedtime`).

**Interfaces:**
- **Produces:**
  - `SettingSpec.module: ModuleID` and `SettingSpec.storageKey: String`, taken from the key it was declared with.
  - `ModuleSettings.subscript(spec: SettingSpec) -> SettingValue`, get and set. It falls back to `spec.defaultValue`.
  - `ModuleSettings.entries: [(key: String, value: SettingValue)]`: the explicitly set values. Switches are keyed by module name, options by `storageKey`.
  - The store:

    ```swift
    public enum ModuleSettingsStore {
        public static func load(from defaults: UserDefaults, modules: [any BehaviorModule]) -> ModuleSettings
        public static func save(_ settings: ModuleSettings, to defaults: UserDefaults, modules: [any BehaviorModule])
        public static func migrateLegacyKeys(in defaults: UserDefaults)
    }
    ```

  - `SleepModule.isBedtime(_ settings: ModuleSettings, minuteOfDay: Int) -> Bool`. It's false when Sleep is off or Bedtime is off. Otherwise it checks the From–To window, which wraps past midnight when From > To, as `AppSettings.isBedtime` does today.
- **Legacy keys, verbatim** (old → new; bool or number):

  | Old key | New key | Type |
  |---|---|---|
  | `catav.sleepDelay` | `catav.sleep.fallAsleepAfter` | number |
  | `catav.bedtimeEnabled` | `catav.sleep.bedtime` | bool |
  | `catav.bedtimeStart` | `catav.sleep.bedtimeStart` | number |
  | `catav.bedtimeEnd` | `catav.sleep.bedtimeEnd` | number |
  | `catav.reactionsEnabled` | `catav.reactions.on` | bool |
  | `catav.breakRemindersEnabled` | `catav.breakReminders.on` | bool |
  | `catav.breakInterval` | `catav.breakReminders.every` | number |
  | `catav.purrEnabled` | `catav.petting.purr` | bool |
  | `catav.purrVolume` | `catav.petting.purrVolume` | number |
  | `catav.popcornWhileWatching` | `catav.popcorn.on` | bool |

- `save` writes switches only for switchable modules, and only the entries that are set. `load` reads only keys that exist.

- [ ] **Step 1: Write the failing tests in `ModuleSettingsStoreTests`.** Each test uses a fresh `UserDefaults(suiteName: "catav.tests.\(UUID())")!` and removes its domain afterwards.
  - **`optionsKnowTheirModuleAndKey`:** `SleepModule().settings[0].module == .sleep` and `.storageKey == "sleep.fallAsleepAfter"`.
  - **`untypedAccessMatchesTyped`:** setting `.number(300)` through the spec subscript gives a typed read of 300; unset, it gives the key's default.
  - **`legacyValuesCarryOver`** (Review Focus 1):
    - old keys: `sleepDelay` 300, `bedtimeEnabled` false, `bedtimeStart` 1320, `bedtimeEnd` 420, `reactionsEnabled` false, `breakRemindersEnabled` true, `breakInterval` 1500, `purrEnabled` true, `purrVolume` 0.8, `popcornWhileWatching` false;
    - after `migrateLegacyKeys` and `load(standardModules)`, a `BrainConfig` with `modules` set to the loaded settings has `sleepDelay == 300`, `!reactionsEnabled`, and `breakReminder == 1500`;
    - the settings also show `petting.purr` true, `purrVolume` 0.8, `sleep.bedtime` false with start 1320 and end 420, and Popcorn off.
  - **`migrationNeverOverwritesAndKeepsOldKeys`:** `catav.sleep.fallAsleepAfter` = 60 is already set, with old `catav.sleepDelay` = 300. After migrating, the new key still reads 60, and `catav.sleepDelay` still exists.
  - **`saveThenLoadRoundTrips`** (Review Focus 2 and 4):
    - settings with Sleep "Fall asleep after" 45 (not a declared choice), Petting purr off but volume 0.3, and Break reminders on with every 1500;
    - after save and load they're equal;
    - an untouched option has no stored key.
  - **`bedtimeFollowsSleepOptions`** (Review Focus 3):
    - the defaults (23:00–06:00) give true at minute 1410 and at 120, and false at 720;
    - Bedtime off → false;
    - Sleep off → false;
    - a same-day window (600–900) → true at 700, false at 1000.
- [ ] **Step 2: Run the tests and confirm they fail.** Run `make test` (read its stdout). Expected: `** TEST BUILD FAILED **` (`ModuleSettingsStore` is undefined).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests and confirm they pass.** Run `make test`. Expected: success, with fixtures clean.
- [ ] **Step 5: Commit.** `git commit -m "feat: options know their module and key; a store that loads, saves and migrates them"`

---

### Task 2: The app reads features from the modules; a generated Behavior tab

**Files:**
- Modify:
  - `Catav/App/AppSettings.swift`: `modules: ModuleSettings` replaces `sleepDelay`, `bedtimeEnabled`, `bedtimeStart`, `bedtimeEnd`, `reactionsEnabled`, `breakRemindersEnabled`, `breakInterval`, `purrEnabled`, `purrVolume` and `popcornWhileWatching`. Its init migrates, then loads; its `didSet` saves. `brainConfig` sets `c.modules = modules`. `isBedtime` delegates to `SleepModule.isBedtime`.
  - `Catav/App/AppModel.swift`:
    - purr starts only when Petting is on and `purr` is on, at `purrVolume`;
    - the video sensor is gated on Popcorn's switch;
    - `observeSettings` tracks `settings.modules`;
    - `applyEnvironment` uses the new bedtime.
  - `Catav/UI/MenuBarView.swift`: the Nap Now row is shown only while Sleep is on.
  - `Catav/UI/Settings/SettingsView.swift`: `BehaviorSettings` is generated.
  - `Catav/UI/CatPreview.swift`, `Catav/Debug/UISnapshot.swift`: whatever no longer compiles.

**Interfaces:**
- **Consumes:** Task 1's `ModuleSettingsStore`, `SettingSpec.module`/`storageKey`, the spec subscript and `SleepModule.isBedtime`.
- **`BehaviorSettings`** iterates `BehaviorCatalog.standard.modules.filter(\.switchable)` in order. For each module, a `Section` holds:
  - `Toggle(isOn: <switch>) { Text(title); Text(summary) }`;
  - while the switch is on, each spec whose `shownWhen` toggle is on (or that has none), rendered by kind:
    - **toggle:** `Toggle(title)`;
    - **choice:** `Picker(title)` over the labelled values. If the current value isn't among them, add `Text("Custom (\(value formatted %g))").tag(value)`;
    - **slider:** `LabeledContent(title) { Slider(in: range).frame(width: 220) }`;
    - **timeOfDay:** `DatePicker(title, .hourAndMinute)`, bound through minutes from midnight like the current `minutes(_:)` helper.
  - a footnote, if any, as secondary caption text under its control.

  The form scrolls; set the frame height so the default state (Break reminders off, purr off) fits without scrolling.

- [ ] **Step 1: Implement the model change and wiring.** Run `make build`. Expected: `** BUILD SUCCEEDED **`.
- [ ] **Step 2: Implement the generated `BehaviorSettings`.**
- [ ] **Step 3: Run the tests.** Run `make test && make build`. Expected: both succeed, with fixtures clean.
- [ ] **Step 4: Visual check.**
  1. Run `build/DerivedData/Build/Products/Debug/Catav.app/Contents/MacOS/Catav -CatavSnapshotUI /tmp/catav-ui`. It renders and quits without showing a window.
  2. View `settings-behavior-light.png` and `-dark.png`. Expected:
     - six sections in module order: Sleep, Idle life, Petting, Reactions to typing, Break reminders, Popcorn while watching videos;
     - two-line switch rows;
     - Sleep shows "Fall asleep after" and Bedtime, plus From/To while Bedtime is on;
     - Petting's volume shows only while "Purr when petted" is on;
     - nothing clipped, in both appearances.
  3. Iterate until it reads cleanly.
- [ ] **Step 5: Check the wiring by reading `AppModel`.**
  - `observeSettings` touches `settings.modules`;
  - `pollVideo` gates on Popcorn's switch;
  - the purr path requires Petting on and purr on;
  - Nap Now is hidden while Sleep is off.

  Record each line reference in the report.
- [ ] **Step 6: Commit.** `git commit -m "feat(app): Settings › Behavior generated from the feature modules; the app reads features from them"`

---

### Task 3: Docs

**Files:** `README.md`; `docs/superpowers/specs/2026-12-01-behavior-architecture-proposal.md` (§10 phase 8 row).

- [ ] **Step 1: Update `README.md`.**
  - **"Using it":** Settings › Behavior has one section per feature, each with its switch.
  - **"Adding a behavior":** a module's declared options appear in Settings › Behavior automatically, stored under `catav.<module>.<key>`.
- [ ] **Step 2: Mark the phase 8 row done in the proposal's §10.**
- [ ] **Step 3: Commit.** `git commit -m "docs: per-feature Settings"`
