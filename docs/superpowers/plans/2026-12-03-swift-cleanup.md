# Swift Cleanup (Phase 3b) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** delete the Swift engine (`CatKit/`, `CatKitTests/`, `catsnap/`) now that the Mac app runs on the Rust core. Every role they played is taken over by Rust tests, recorded fixtures and Rust tools first, so nothing loses its oracle. The app's behavior and pixels don't change.

**Architecture:**
1. Record what the Swift reference still answers (golden traces, differential answers, harness lists) into checked-in fixtures, while it exists.
2. Repoint the tools: the Core Animation parity check compares against `catav-snap`'s tiny-skia images; the golden recorder moves to Rust; the icon generator becomes a standalone Swift script.
3. Delete the reference, its targets and its make targets.

**Tech Stack:** Rust 1.92.0, Swift 6, XcodeGen. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-02-rust-core-multiplatform-design.md`:
- §5 phase 3: "cleanup removes Swift CatKit, CatKitTests and catsnap, with their roles taken by Rust tests and a Rust catsnap binary";
- §6: "after that, the Rust-recorded traces become the fixtures".

**Inputs:** `docs/superpowers/notes/2026-12-03-phase3a-handoff.md`, "Carries for phase 3b".

## Global Constraints

- **Nothing the person sees changes:**
  - `make ca-parity` passes;
  - `rust/catav-snap/tests/snap_hashes.txt` is unchanged;
  - the 20 golden traces' inflated text is unchanged;
  - `MacShell/` and `Catav/` change only where a test or a deleted dependency requires it.
- **Record before you delete.** A fixture is recorded from the Swift reference in the task that replaces it, and committed there. The deletion (Task 4) comes after every recording.
- **No new dependencies;** `flate2` already reads the golden traces.
- **Each task ends green:** `make test` (MacShellTests, plus CatKitTests while it exists, then `rust-test`) and `make build`.
- **Privacy, energy and size rules** as in phase 3a.
- **Commits:**
  - every message ends with `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`;
  - run `cd rust && cargo fmt` first.

## Review Focus

1. **The golden traces after the move.**
   - Expected: the Rust recorder reproduces every fixture's inflated text on macOS.
   - Task 1, `the_recorder_reproduces_every_fixture`.
2. **Differential answers.**
   - Expected: the recorded fixtures cover every case the live CatKit comparison covered, so no test gets weaker.
   - Task 2: each converted test names its case count and asserts it.
3. **No dangling references.**
   - Expected: nothing outside docs refers to deleted paths (scripts, Makefile, `project.yml`, the workflow, `rust/`).
   - Task 4, `scripts/check-no-swift-engine.sh` run by `make test`.
4. **The release workflow without the Swift reference.**
   - Expected: `make test` and `make dmg` work.
   - Task 4 runs `make build CONFIG=Release`.
5. **A Swift baseline for energy after `main` loses Swift.**
   - Expected: `make energy-ab` compares against Swift 1.0.0, not against itself.
   - Task 3: `SWIFT_REF` defaults to `v1.0.0`.

---

### Task 1: Rust owns the golden traces and the harness lists

**Files:**
- Move: `CatKitTests/BehaviorGolden/Fixtures/*.trace.zlib` → `rust/catav-core/tests/fixtures/golden/` (`git mv`).
- Modify:
  - `rust/catav-core/tests/golden.rs`: the new path (today it reads the old one at :42 and :128); a recorder;
  - `rust/catav-snap/tests/harness.rs`: checked-in lists instead of reading `catsnap/Scenarios.swift` and `CatKit/Render/CatTheme.swift`;
  - `Makefile`: `golden-record` runs the Rust recorder.
- Create: `rust/catav-snap/tests/data/{swift_scenarios.txt, gallery_themes.txt, theme_defaults.txt}`, or the smallest set of files that holds what `harness.rs` reads today. Record them from the Swift files now.

**Interfaces:**
- `CATAV_RECORD_GOLDEN=1 cargo test -p catav-core --test golden` writes `<name>.trace.zlib` (deflate, with `flate2`'s encoder) into the fixtures directory.

- [ ] **Step 1: Write the failing tests:**
  - `the_recorder_reproduces_every_fixture` (macOS): it records into a temp dir, and each trace's inflated text equals the committed fixture's;
  - the `golden_*` tests reading from the new path.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.** Move the files, add the recorder, record the harness lists, and switch `harness.rs` to read them.
- [ ] **Step 4: Run** `make rust-test` and `make test`. Expected: PASS. `grep -rn 'CatKit\|catsnap' rust --include='*.rs' | grep -v '//'` shows no file reads.
- [ ] **Step 5: Commit:** "rust: golden traces and harness lists live in rust/, recorded by Rust".

### Task 2: MacShellTests compare against recorded answers

**Files:**
- Modify: `MacShellTests/{SettingsBridgeTests, StatsPlacementTests, KeyboardTablesTests, PreviewTests}.swift`, so they no longer import CatKit.
- Create:
  - `MacShellTests/Fixtures/` holding CatKit's recorded answers (JSON, and the portrait PNGs);
  - a recorder: `CATAV_RECORD_SHELL_FIXTURES=1 make test FILTER=…`. It needs CatKit, so it runs only before Task 4 and is deleted in Task 4.

**Interfaces:**
- Each converted test loads `<Suite>.<test>.json` and asserts MacShell's answers equal the recorded ones for every case.
- Each asserts its case count, equal to the live test's.

- [ ] **Step 1: Write the recorder.** It runs each differential test's CatKit side over the same inputs and writes the fixtures. Record and commit them.
- [ ] **Step 2: Rewrite each differential test** to read its fixture, with no `import CatKit`. Run `make test FILTER=MacShellTests`. Expected: PASS, with case counts equal to before.
- [ ] **Step 3: Mutation check.** Break one MacShell answer in each area (settings, stats, placement, keyboard, portrait). The matching test fails. Revert.
- [ ] **Step 4: Run** `make test`. Expected: PASS.
- [ ] **Step 5: Commit:** "mac: MacShellTests check recorded CatKit answers".

### Task 3: Tools without the Swift reference

**Files:**
- Modify:
  - `scripts/ca-parity.sh`, `scripts/parity-lib.sh`: the reference side is `catav-snap`'s PNGs, with `rust/catav-snap/tests/known_deviations.txt` applied (the paper clip at 140 pt);
  - `scripts/energy-ab.sh`: `SWIFT_REF` defaults to `v1.0.0` instead of `main`;
  - `Makefile`: `snap` runs catav-snap; `snap-parity`, `snap-review` and `bench` are retired (Rust has `draw-bench`, `ca-parity` and `energy-ab`); `icon`.
- Move: `catsnap/Icon.swift` → `scripts/make-icon.swift`, a standalone script (`swift scripts/make-icon.swift <dir>`, AppKit/CoreGraphics only). Drop its CatKit import if nothing uses it; port the few CatKit symbols it uses if any.
- Delete: `scripts/snap-parity.sh`.

- [ ] **Step 1: Run** `make ca-parity SIZES="140 240"` against the new reference. Expected: every frame passes; the paper-clip frames pass as known deviations if they exceed the metric. Record the worst block per size in `docs/superpowers/notes/2026-12-03-ca-parity.md`.
- [ ] **Step 2: Run** `make icon` into a temp dir. Expected: the PNGs equal `Catav/Resources/Assets.xcassets/AppIcon.appiconset`'s byte for byte, or within 1/255 if CoreGraphics' encoder differs. Say which.
- [ ] **Step 3: Check** `make energy-ab PRESETS=idle` builds `v1.0.0`'s app for the Swift side. One round is enough; just check that it runs.
- [ ] **Step 4: Run** `make test`. Expected: PASS.
- [ ] **Step 5: Commit:** "tools: parity, icon and energy baselines without the Swift engine".

### Task 4: Delete the Swift engine

**Files:**
- Delete: `CatKit/`, `CatKitTests/`, `catsnap/`, and Task 2's recorder.
- Modify:
  - `project.yml`: no `CatKit`, `CatKitTests` or `catsnap` targets; `MacShellTests` depends on MacShell only; schemes updated;
  - `scripts/run-tests.sh` and `Makefile`: `test` runs MacShellTests, then `rust-test`, then `scripts/check-no-swift-engine.sh`;
  - `README.md`: the build and test sections;
  - `rust/PORTING.md`: a closing note that every row is ported, CatKit is gone, and the file is history;
  - `.gitignore` if needed.
- Create: `scripts/check-no-swift-engine.sh`. It fails if anything outside `docs/` mentions `CatKit/`, `CatKitTests`, `catsnap/` or `import CatKit` (in scripts, Makefile, `project.yml`, workflows, Swift, `rust/**/*.{rs,toml,sh}`). Doc comments naming CatKit as provenance are allowed. It matches paths and imports, not the bare word.

- [ ] **Step 1: Write** `check-no-swift-engine.sh` and run it. Expected: FAIL, listing today's references.
- [ ] **Step 2: Delete the engine and fix every reference.** Run it again. Expected: PASS.
- [ ] **Step 3: Run** `make test`, `make build CONFIG=Release`, `make ca-parity SIZES="140 240"` and `make rust-test`. Expected: PASS. `snap_hashes.txt` and the golden traces are unchanged.
- [ ] **Step 4: Commit:** "cleanup: the Swift engine is gone; Rust and MacShell carry its roles".

### Task 5: The last carries

**Files:**
- Modify:
  - `rust/catav-core/src/stats.rs`: `StatsBook::to_json` writes `version` 2;
  - `rust/catav-ffi/src/stats.rs` and `MacShell/Stats/StatsStore.swift`: drop their own copies of the version and use the core's. Keep reading version 1 and re-keying it on non-Gregorian calendars;
  - `MacShell/View/CatView.swift`: `demoKeyInterval` becomes `@_spi(Probe) public`, and `Catav/Debug/EnergyProbe.swift` imports it with `@_spi(Probe) import MacShell`;
  - `rust/catav-draw/tests/`: add `kept_matches_fresh`.
- Write `kept_matches_fresh` first. A long-lived renderer and a fresh one, at the same state, give equal display lists across:
  - theme, labels, width and ANSI/ISO/JIS changes;
  - night and backlight levels;
  - headphones on and off;
  - Christmas and New Year props;
  - the three option sets.

  Leave out the documented backlight smoothing.

- [ ] **Step 1: Write the failing tests:**
  - `kept_matches_fresh`. It should pass at once if the memos are right; prove it can fail by breaking one memo key temporarily;
  - `the_core_writes_stats_version_2`.
- [ ] **Step 2: Implement.**
- [ ] **Step 3: Run** `make test` and `make rust-test`. Expected: PASS.
- [ ] **Step 4: Update the handoff:** a short `docs/superpowers/notes/2026-12-03-phase3b-handoff.md` covering the end state, the carries into phase 4 (from the phase 2 and 3a notes) and the rulings.
- [ ] **Step 5: Commit:** "cleanup: stats version in the core, probe-only demo pace, kept-vs-fresh renderer test".
