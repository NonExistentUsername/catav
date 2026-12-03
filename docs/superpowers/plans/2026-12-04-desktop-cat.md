# The Cat on Windows and Linux (Phase 4a) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `catav-desktop`, a pure-Rust app for Windows 10/11 and Linux (X11 and XWayland) that shows the cat in a screen corner and mirrors typing, within the user's CPU target. It ships with password-field protection, a tray, corner memory, single-instance, and push CI on all three platforms. Phase 4b (a separate plan) adds Settings and the stats popover in egui, the remaining sensors, keycap labels in the active layout, the hide shortcut, launch at login and the first-run window.

**Architecture:**
1. **A shared crate.** A new platform-neutral crate, `catav-shell`, takes the app logic that today lives only in `catav-ffi` or the Swift shell: drivers, input bounds, settings validation, stats, SenseLoop, frame pacing, pause rules, demo typing, local time and the password gate. `catav-ffi` and `catav-desktop` both use it.
2. **The Rust raster on the desktop.** `catav-desktop` draws with tiny-skia. Frames are redrawn and presented only where something changed (dirty rects), unchanged frames are skipped, and the frame-rate policy is the desktop's.
3. **The cat window.** It uses platform presenters: a Win32 layered window, and an X11 ARGB window with a SHAPE input region. winit owns the event loop.

**Tech Stack:**
- Rust 1.92.0;
- `winit` 0.30, `tray-icon` 0.28 (`ksni` on Linux), `muda` 0.22, `windows` 0.101;
- `x11rb` 0.13 (winit's), `softbuffer` 0.4 (only if its X11 alpha path works, else x11rb SHM);
- `evdev` 0.13, `atspi` 0.30 on `zbus` 5;
- a Noto Sans subset (OFL-1.1);
- GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-02-rust-core-multiplatform-design.md` (§4 "The desktop app (catav-desktop)", "Packages and CI"; §5 phase 4; §6).

**Inputs every implementer reads for their task:**
- `docs/superpowers/notes/2026-12-03-desktop-map.md`: the reusable APIs, what to extract, the gaps, render cost, test gating and surprises;
- `docs/superpowers/notes/2026-12-03-desktop-ecosystem.md`: crates, presenters, CPU strategy, CI and risks;
- `docs/superpowers/notes/2026-12-03-phase3b-handoff.md`: carries into phase 4.

## Global Constraints

- **The user's decisions (2026-12-04):**
  - Frame rates on Windows/Linux: **idle 20 fps, typing 30 fps, asleep 10 fps**, each within the core's `FrameRatePreference` range.
  - CPU target on a typical laptop, app CPU, Large size: **≤ 3 % idle, ≤ 1.5 % asleep, ≤ 10 % typing**, each % of one core.
  - Windows is checked by push CI from Task 1 on, and by the user's two early probes on their Windows PC (Task 7).
  - Linux has no physical test machine. It targets popular desktops: **GNOME (Ubuntu, Fedora) through XWayland, KDE Plasma 6, Cinnamon (Linux Mint), Xfce**. It is verified by CI (Xvfb) and local Docker.
  - If the exact raster misses the CPU target, the inexact bitmap reuse (ecosystem study §7 "d-CPU") needs the user's OK first.
- **The Mac is unaffected:**
  - `make test` stays green, and the Mac app's behavior and pixels don't change;
  - `snap_hashes.txt`, the golden traces and `make ca-parity` are unchanged;
  - `catav-ffi`'s C ABI and op stream are unchanged; `catav-ffi` only moves its logic onto `catav-shell`.
- **Privacy (spec §2, §4):**
  - Key-letter pop-ups are **off by default** on Windows and Linux.
  - While a password field has focus, no key reaches the brain, its stats or its pop-ups, and the cat covers its eyes as for Secure Input.
  - No typed text is stored, logged or sent, and the app does no networking.
- **Dependencies (spec §6):**
  - Each must be MIT/Apache/BSD/zlib-compatible.
  - `ksni` (Unlicense) is allowed by name in `deny.toml`. The bundled font is OFL-1.1 data shipped with its license file.
  - No GTK. No GPU or wgpu stack.
  - A new crate beyond the stack above needs a reason in its task report.
- **Size (spec §4):** the desktop binary is ≤ 8 MB on Linux x86-64 and on Windows. Measure in every task that adds dependencies.
- **Workspace rules:**
  - cargo runs from `rust/`;
  - the release profile is unchanged, plus `opt-level = 3` for `catav-shell` and `catav-desktop`;
  - `clippy.toml`'s float-order bans bind core ports; the desktop crate may opt out with a documented `#![allow]` only where OS values are concerned.
- **The core stays deterministic:** OS code lives only in `catav-desktop`. `catav-shell` has no OS crates and no threads.
- **Commits:**
  - every message ends with `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`;
  - run `cd rust && cargo fmt` first;
  - CI and `make test` stay green after every task;
  - never push: ask the user to push when CI must run.

## Review Focus

1. **AltGr on Windows** (Polish, German "@", Ukrainian layouts).
   - Expected: AltGr characters count as typing, and they pop up when pop-ups are on.
   - Task 8: `altgr_text_counts_as_typing`.
2. **ISO keyboards.**
   - Expected: the paw lands on the key that was pressed, including the key left of Z and the top-left key.
   - Task 8: `iso_keys_map_by_physical_position`.
3. **A password field focused while keys are held.**
   - Expected: nothing after the focus reaches the brain, stats or pop-ups; held keys are released; the eyes are covered.
   - Task 9: `password_focus_drops_keys_and_covers_eyes`.
4. **DPI changes.** A window moving between 100 % and 150 % displays, or a resize.
   - Expected: crisp at the new scale, with no stale pixels left by dirty rects.
   - Task 5: `render_region_equals_full_render` and `scale_change_forces_full_redraw`.
5. **A second launch.**
   - Expected: no second cat; the running one shows itself.
   - Task 10: `second_instance_signals_the_first`.

---

### Task 1: Push CI on macOS, Linux and Windows

**Files:**
- Create:
  - `.github/workflows/ci.yml`: on push to any branch and on pull requests; a matrix of `macos-latest`, `ubuntu-latest` and `windows-latest`;
  - `.gitattributes` (`* text=auto eol=lf`, so tests' data files keep LF on Windows);
  - `rust/deny.toml` (licenses and the allowed duplicates).
- Modify:
  - `rust/catav-draw/tests/{text.rs, shadows.rs, layer_ops.rs}`: the tests that load `MacFonts` run on macOS only, or use a portable stub font where the test isn't about SF;
  - `rust/catav-draw/benches/render.rs`: a font stub when `MacFonts` is missing, so the bench runs on Linux and Windows.

**Interfaces:**
- **The workflow:**
  - the SHA-256 checkout step from `release.yml` (`actions/checkout` can't fetch this repo), on every OS, with `bash` as the shell;
  - the toolchain from `rust/rust-toolchain.toml`;
  - Linux installs `pkg-config libxkbcommon-dev`.
- **Steps:**
  - all OSes: `cargo test` for `catav-core`, `catav-draw` and `catav-snap`'s portable tests;
  - macOS also runs `cargo clippy --all-targets -- -D warnings` and the whole workspace;
  - Linux also runs `cargo deny check`;
  - a non-gating `bench` job on `ubuntu-latest` and `windows-latest` runs `CATAV_BENCH=1` `draw-bench` and prints the per-frame µs.

  These x86 server numbers are a first CPU signal before Task 7.

- [ ] **Step 1: Run the portable suite in Docker** (the ecosystem study §8 command, `rust:1.92-slim-bookworm`, linux/arm64). Expected: it fails only in the MacFonts tests. List them.
- [ ] **Step 2: Gate or port those tests,** and add the bench's font stub. Run Docker again. Expected: PASS.
- [ ] **Step 3: Write `ci.yml`, `.gitattributes` and `deny.toml`.** Validate the YAML (`actionlint` if present, else a YAML parse). `cargo deny check` passes locally (install `cargo-deny` into `~/.cargo/bin` if absent).
- [ ] **Step 4: Run** `make test`. Expected: PASS.
- [ ] **Step 5: Commit:** "ci: push CI on macOS, Linux and Windows; Mac-font tests gated". The controller then asks the user to push the branch and checks the run.

### Task 2: `catav-shell`, the shared app logic

**Files:**
- Create: `rust/catav-shell/{Cargo.toml, src/lib.rs, src/driver.rs, src/preview.rs, src/bounds.rs, src/settings.rs, src/stats.rs, src/senses.rs, src/pacer.rs, src/demo.rs, src/local_time.rs, src/labels.rs, src/prefs.rs, src/gate.rs}` and `tests/` for each.
- Modify:
  - `rust/catav-ffi/src/*.rs`, now marshalling over `catav-shell`;
  - `rust/Cargo.toml` (the member and `opt-level = 3`).

**Interfaces** (the desktop map §2 lists each piece's source with `file:line`):
- **`CatDriver`:** a live session or a preview, plus the `Renderer` and the last frame info. It has:
  - `step(now, pointer) -> FrameInfo`;
  - `handle_key`, `receive`;
  - `set_paused(on) -> PurrEnded`;
  - `set_physical_layout` (both geometry owners), `set_width(pt, scale)`;
  - `display_list()`;
  - and it takes the `RenderOptions` it was made with.
- **`PreviewDriver`:** `new(module_id, preview_id, ..)`, `start`, `set_options`, `is_done`, `step`.
- **`bounds`:** `time_ok`, `bounded`, and the `MAX_*` constants.
- **`settings_from_map(map, catalog) -> Result<ModuleSettings, _>`**, plus `FileStorage: SettingsStorage`, which stores a JSON file through an atomic write and coerces like `MemoryStorage`.
- **`StatsTracker`:** the book and the metrics; `record_key(&KeyEvent, LocalDay, at)`, `record_wpm`, `report(day)`, `to_json`/`from_json`.
- **`SenseLoop`:** `trait Sensor { type Reading; fn read(&mut self) -> Self::Reading }` and `PolledSense { every, wanted, changed, stimulus, off_reading }`, the Swift `SenseLoop`'s rules exactly. It also takes `battery_changed`, ported from `Catav/Input/BatterySensor.swift`.
- **`FramePacer`:**
  - `target_fps(&FrameRatePreference, &Policy) -> f32`. `Policy::Mac` (preferred) or `Policy::Desktop` (idle 20, typing 30, asleep 10; each clamped into the preference's range);
  - `on_key()`: the first key after a nap raises the rate at once.
- **`DemoTyper`:** CatView's `runDemo` timing.
- **`local_time`:** a `zone.tab`/`zone1970.tab` parser (with an `include_str!` copy for Windows) and the `LocalTime` builder.
- **`labels_for(geometry, translate)`.**
- **`AppPrefs`:** the serde form of `Catav/App/AppSettings.swift`'s keys, with `show_key_popups` defaulting to **false** on the desktop.
- **`KeyGate`:** `password_focused(bool)`, and `admit(&KeyEvent) -> Admit::{Pass, Drop}`. While focused, every key is dropped, and on focus, held keys are released.

- [ ] **Step 1: Write the failing tests** in `catav-shell/tests/`. Port the Swift `SenseLoopTests` (5) and the `CatView` frame-rate and demo rules. Add:
  - `desktop_policy_rates` (20/30/10, clamped into each mode's range);
  - `gate_drops_everything_while_focused`;
  - `file_storage_round_trips_and_coerces`.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-shell`. Expected: FAIL.
- [ ] **Step 3: Implement.** Move the code with the FFI tests (`ffi_cat`, `ffi_preview`, `ffi_stats`, `ffi_settings`) green before and after.
- [ ] **Step 4: Run** `make test` and the Docker portable suite. Expected: PASS, with the FFI tests unchanged.
- [ ] **Step 5: Commit:** "shell: catav-shell, the app logic the Mac and desktop share".

### Task 3: The core for PC keyboards and platforms

**Files:**
- Modify:
  - `rust/catav-core/src/keyboard/keyboard_geometry.rs`: `PhysicalLayout::{PcAnsi, PcIso}`, appended so the FFI's bytes 0–2 keep their meaning;
  - `rust/catav-core/src/behavior/cat_brain.rs` (or the facts): `BrainConfig.shortcut_modifier: ModifierSet`, default `COMMAND`;
  - `rust/catav-core/src/modules/reactions/{shortcuts.rs, reactions_previews.rs}`;
  - `rust/catav-core/src/input/key_event.rs`: the AltGr rule;
  - module strings that say "this Mac" or "⌘";
  - an availability list.
- Create: `rust/catav-core/tests/pc_keyboard.rs`.

**Interfaces:**
- **The PC layouts.** The bottom row is Ctrl, Win, Alt, space, Alt/AltGr, Ctrl, with no fn key. Fit 14.5 units and drop the right Win and Menu. Key symbols are the words Ctrl, Win, Alt, Shift, Tab, Caps, Enter and Bksp; check each fits a 1.0 u key at the label sizes in `keyboard_layers.rs:350-364`, and add a 4-character size if needed.
  - The core keeps the Mac key codes as its physical-key namespace.
  - Win maps to `ModifierKind::Command`, Alt to `Option`.
- **`shortcut_modifier`:** Copy, Paste and Save react to Ctrl on the desktop. The golden traces don't change, because the default stays `COMMAND`.
- **Platform strings:** `Platform::{Mac, Desktop}` in the catalog's builder, choosing "this Mac" or "this computer", and "⌘C" or "Ctrl+C".
- **`Availability`:** the desktop passes the modules its senses can't serve (backlight, video, music in phase 4). `ModuleSettings::is_on` reads them as off, and the catalog marks them unavailable (phase 4b's Settings shows "not available on this system").
- **AltGr:** `produces_character` treats Ctrl+Alt with a character as typing on the desktop platform only. The Mac is unchanged.

- [ ] **Step 1: Write the failing tests:**
  - `pc_layouts_draw_every_cap` (count and no overlaps; JIS stays Mac-only);
  - `ctrl_shortcuts_on_desktop` (Ctrl+C is Copy with `shortcut_modifier = CONTROL`, ⌘ unchanged on the Mac);
  - `unavailable_modules_read_off`;
  - `altgr_text_counts_as_typing` (Review Focus 1, core half);
  - the golden traces unchanged.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `make test`, `make ca-parity SIZES="140 240"` and the Docker suite. Expected: PASS; Mac output unchanged.
- [ ] **Step 5: Commit:** "core: PC keyboards, Ctrl shortcuts, platform strings, availability, AltGr".

### Task 4: Fonts on Windows and Linux

**Files:**
- Modify: `rust/catav-draw/src/fonts.rs`. The shaping loop (`MacFonts::shape`, `fonts.rs:168-235`) becomes generic over a face source (`FaceFonts<S>`); `MacFonts` stays the Mac's source.
- Create:
  - `rust/catav-draw/src/fonts/{windows.rs, linux.rs, bundled.rs}`;
  - `rust/catav-draw/assets/fonts/{NotoSans-Subset.ttf, NotoSansJP-JIS.ttf, OFL.txt}`, subset as in the ecosystem study §6: Latin, Latin-1, Latin Ext-A, Cyrillic, Ukrainian Ґ, punctuation, €, plus the JIS "英数", "かな" and "カナ";
  - `rust/catav-draw/tests/fonts_portable.rs`.

**Interfaces:**
- **`Fonts` implementations:**
  - `WindowsFonts::load()`: Segoe UI (`SegUIVar.ttf` if present, else `segoeui.ttf` and `seguisb.ttf`) from the Fonts folder, memory-mapped;
  - `LinuxFonts::load()`: the file from `fc-match -f '%{file}' system-ui`, then `sans-serif`, through `std::process`, memory-mapped;
  - `BundledFonts`: always available, used per glyph when a face lacks a glyph, and alone when no system font is found.
- **Weights:** `FontKind::Rounded` uses the same face at a heavier weight off the Mac. Weights map through each face's `wght` axis if it has one, else the nearest static face.
- **The subset script** is `scripts/subset-fonts.sh` (pyftsubset), recorded so the asset can be rebuilt. The output is committed.

- [ ] **Step 1: Write the failing tests** in `fonts_portable.rs`:
  - `bundled_shapes_latin_and_cyrillic`;
  - `jis_labels_have_glyphs` (closes the phase 2/3b carry);
  - `fallback_fills_missing_glyphs`;
  - `bubble_width_is_positive_with_any_source`.

  They run on all three OSes.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.** Make sure the Mac's text tests and `ca-parity` are unchanged, because `MacFonts`' output must stay byte-identical.
- [ ] **Step 4: Run** `make test` and the Docker suite. Expected: PASS.
- [ ] **Step 5: Commit:** "draw: fonts on Windows and Linux, a bundled Noto Sans subset".

### Task 5: The raster for a live window: dirty rects and skipped frames

**Files:**
- Modify: `rust/catav-draw/src/raster/{mod.rs, cache.rs}`, adding `render_region`.
- Create: `rust/catav-draw/src/raster/damage.rs` and `rust/catav-draw/tests/damage.rs`.
- Modify: `rust/catav-shell/src/driver.rs`, whose step returns `FrameOut` with the damage.
- Modify: `rust/catav-draw/benches/render.rs`, adding a `desktop` line (Large at scales 1.0 and 1.25, `RenderOptions { on_screen: true, text: true, core_animation: false }`, the desktop frame policy).

**Interfaces:**
- `damage(prev: &DisplayList, next: &DisplayList, base: Transform) -> Damage`, where `Damage` is `Empty`, `Full` or `Rects(Vec<PixelRect>)` (merged, padded 2 px). It walks both trees by position, skips `Shared::ptr_eq` children whose group properties are equal, and adds the old and new bounds of anything that changed. The method is in the desktop map §4.
- `render_region(list, target, base, fonts, cache, &Damage)` clears and redraws only the damage, with the root clipped. `Full` is today's `render` (after a clear).
- **The driver** (`catav-shell`) returns `FrameOut::{Unchanged, Damage(..)}`. An unchanged frame is neither rastered nor presented.

- [ ] **Step 1: Write the failing tests:**
  - `render_region_equals_full_render` (Review Focus 4): for every bench scene and 300 frames, drawing frame N over frame N−1 through `render_region(damage)` gives exactly the pixels of a fresh full render of frame N;
  - `unchanged_frames_are_empty_damage` (a still, resting cat);
  - `scale_change_forces_full_redraw` (Review Focus 4).
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `CATAV_BENCH=1 make draw-bench` and record the `desktop` line (µs per frame and the share of frames skipped per scene) in `docs/superpowers/notes/2026-12-04-desktop-cpu.md`. Then run `make test`, `make ca-parity SIZES="140 240"` and the Docker suite. Expected: PASS, with parity unchanged.
- [ ] **Step 5: Commit:** "draw: dirty-rect redraw and skipped frames for live windows".

### Task 6: `catav-desktop`: the cat in a corner, and the probe

**Files:**
- Create:
  - `rust/catav-desktop/{Cargo.toml, src/main.rs, src/app.rs, src/present/{mod.rs, windows.rs, x11.rs}, src/hit.rs, src/probe.rs}`;
  - `rust/catav-desktop/tests/`.
- Modify:
  - `rust/Cargo.toml` (the member);
  - `.github/workflows/ci.yml`: build `catav-desktop` on Linux and Windows; upload the release binaries as artifacts (`catav-desktop-windows-x86_64.zip`, `catav-desktop-linux-x86_64.tar.gz`); a Linux job under Xvfb that runs `catav-desktop --probe idle --seconds 5 --screenshot out.png` and checks the window used a 32-bit ARGB visual and the screenshot is not empty.

**Interfaces:**
- **`trait Presenter`:** `present(&Pixmap, &Damage)`, `set_scale(f64)`, `move_to(PhysicalPosition)`, `set_hit_region(&[Rect])`.
- **Windows:** our own `CreateWindowExW` window (`WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`), drawn with `UpdateLayeredWindowIndirect` from a premultiplied BGRA DIB, with `prcDirty` from the damage. Clicks pass through except over the head and back, by toggling `WS_EX_TRANSPARENT` from a cursor poll near the window. These are ecosystem study §1's traps: winit must not own this window.
- **Linux:** a winit window with an ARGB visual (`with_x11()`, which forces XWayland on Wayland), presented through softbuffer if its alpha survives (spike first), else an x11rb SHM `PutImage`. The x11rb SHAPE input region is the head and back rects (`CatLayout::head_hit_rect`, `back_hit_rect`), with `_NET_WM_STATE_ABOVE`, `SKIP_TASKBAR` and `STICKY`.
- **The window:**
  - the Large size by default;
  - bottom-right corner of the primary display, with a 16 pt margin;
  - Alt-drag moves it;
  - the scale follows the display (`scale_factor`, re-layout on change);
  - the loop uses `FramePacer` with `Policy::Desktop`, `CatDriver`, `render_region` and `present`.
- **`--probe <idle|asleep|idle-christmas|typing> [--seconds N] [--screenshot path]`:** `make energy`'s presets and its warm-up and measure windows (10 s and 30 s). It prints `ENERGY <preset> catav X% ` from the process's CPU time. Typing uses `DemoTyper` at 8 keys/s.

- [ ] **Step 1: Write the failing tests:** `hit_region_is_head_and_back` and `corner_position_with_margin` (pure functions), and the CI Xvfb smoke job.
- [ ] **Step 2: Spike the Linux presenter** under Xvfb in Docker: softbuffer's alpha with an ARGB visual. Record the result and pick the path.
- [ ] **Step 3: Implement both presenters, the loop and the probe.** Cross-check that the Windows build compiles locally (`rustup target add x86_64-pc-windows-gnu` plus mingw in Docker, per ecosystem §8).
- [ ] **Step 4: Run** `make test` and the Docker suite, including the Xvfb smoke run. Check the Linux x86-64 and Windows release binary sizes against 8 MB and record them in `desktop-cpu.md`.
- [ ] **Step 5: Commit:** "desktop: the cat in a corner on Windows and Linux; CPU probe". The controller asks the user to push.

### Task 7: The early probes on the user's Windows PC

This is a controller task. No implementer is dispatched; the user runs the commands.

- [ ] **Step 1: Check CI.** The run built the Windows artifact, and the Linux Xvfb smoke job passed.
- [ ] **Step 2: Send the user exact instructions:**
  - download `catav-desktop-windows-x86_64.zip` from the run;
  - run `catav-desktop.exe --probe idle`, `--probe asleep` and `--probe typing` (each about 40 s) and paste the `ENERGY` lines;
  - then run it plainly and check five things:
    1. the cat appears in the bottom-right corner;
    2. it stays above other windows;
    3. clicks pass through except on the cat's head and back;
    4. Alt-drag moves it;
    5. its edges are crisp at the display's scaling.
  - Note the CPU model and the display scaling.
- [ ] **Step 3: Record the results** in `desktop-cpu.md` with the CI runners' bench numbers, and rule:
  - **Gate met** (idle ≤ 3 %, asleep ≤ 1.5 %, typing ≤ 10 %): continue.
  - **Missed:** stop and ask the user about the bitmap reuse (ecosystem §7 "d-CPU"), with the numbers. It is inexact on screen, with slightly softer edges while the cat breathes.
  - **A window behavior failed:** fix it in Task 6's code before Task 8.

### Task 8: Keyboard input on Windows and Linux

**Files:**
- Create:
  - `rust/catav-desktop/src/keys/{mod.rs, windows.rs, linux.rs, table.rs}`;
  - `packaging/linux/70-catav-input.rules`;
  - `rust/catav-desktop/tests/keys.rs`.

**Interfaces:**
- **Windows:** Raw Input, keyboard only (`RegisterRawInputDevices` with usage page 1, usage 6 and `RIDEV_INPUTSINK`), with `WM_INPUT` delivered to the cat window. The scancode and the extended flag go through `table.rs`; Caps state comes from `GetKeyState(VK_CAPITAL) & 1`.
- **AltGr on Windows:** drop the synthetic LCtrl that precedes RAlt (Review Focus 1, OS half).
- **Linux:**
  - an evdev reader thread over `/dev/input/event*` keyboards (`ID_INPUT_KEYBOARD`), with events sent to the winit loop as user events;
  - the udev rule `SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_KEYBOARD}=="1", TAG+="uaccess"`, in a file that sorts before `73-seat-late`;
  - when no keyboard is readable, the tray says so (phase 4b's first-run window explains why).
- **`table.rs`:** one table maps OS physical keys (Windows set-1 scancodes plus the extended flag; evdev `KEY_*`) to the core's Mac key codes, chosen per physical layout. On ISO, the top-left key maps to `ISO_SECTION` and the 102nd key to `GRAVE`.
- **`PhysicalLayout`:** `PcIso` when an ISO keyboard is detected (Windows: the layout's `KBD` type or a seen 0x56 key; Linux: evdev reports `KEY_102ND`), else `PcAnsi`.

- [ ] **Step 1: Write the failing tests** (pure and table-driven):
  - `iso_keys_map_by_physical_position` (Review Focus 2);
  - `every_mapped_key_has_a_cap`;
  - `altgr_text_counts_as_typing` (OS half: the synthetic Ctrl is dropped from a recorded Windows event sequence);
  - `evdev_and_scancode_tables_agree_on_the_main_block`.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the Docker suite and `make test`. Windows compiles in CI.
- [ ] **Step 5: Commit:** "desktop: keyboard input — Raw Input on Windows, evdev on Linux".

### Task 9: Password fields

**Files:**
- Create: `rust/catav-desktop/src/secure/{mod.rs, windows.rs, linux.rs}` and `rust/catav-desktop/tests/secure.rs`.
- Modify: `rust/catav-desktop/src/app.rs`. The `KeyGate` from `catav-shell` sits in front of `CatDriver::handle_key` and `StatsTracker::record_key`. A focus change sends `SecureInputChanged`, so the cat covers its eyes.

**Interfaces:**
- **Windows:** UI Automation `AddFocusChangedEventHandler`, then the focused element's `UIA_IsPasswordPropertyId` (30019), on a COM thread with the result sent to the loop.
- **Linux:** AT-SPI focus events over `atspi`/`zbus` 5, where the focused object's role is `PASSWORD_TEXT`. Don't switch on session-wide accessibility.
- **Best effort:** document the coverage, which apps and prompts report it (ecosystem §11 risk 3), in `docs/superpowers/notes/2026-12-04-password-fields.md`.

- [ ] **Step 1: Write the failing test** `password_focus_drops_keys_and_covers_eyes` (Review Focus 3), against `KeyGate` plus the driver with a fake focus source: held keys are released, later keys reach neither the brain, nor stats, nor pop-ups, and the eyes are covered.
- [ ] **Step 2: Run it.** Expected: FAIL.
- [ ] **Step 3: Implement** both sources. The Windows code compiles in CI, and the Linux code builds and runs against a session bus in Docker if one can be started (else it is unit-tested with a fake).
- [ ] **Step 4: Run** `make test` and the Docker suite.
- [ ] **Step 5: Commit:** "desktop: password fields cover the cat's eyes and drop keys".

### Task 10: Tray, corner memory, single instance, idle and time

**Files:**
- Create:
  - `rust/catav-desktop/src/{tray.rs, place.rs, instance.rs, store.rs}`;
  - `rust/catav-desktop/src/senses/{mod.rs, idle.rs, time.rs}`;
  - tests for each.

**Interfaces:**
- **Tray** (`tray-icon` with `ksni` on Linux, the default backend on Windows): Show/Hide, Pause mirroring, a status line from `status_text`, and Quit.
- **Placement:** `Placement` from the core, with the y axis flipped at the edge. A display's id is stable: Windows hashes the monitor's device name; X11 hashes the RandR output name. The anchor is remembered per display in `AppPrefs`, in the platform's config dir (`%APPDATA%\Catav`, `$XDG_CONFIG_HOME/catav`).
- **Storage:** settings through `FileStorage`, and stats through `StatsTracker` with a file lock and atomic save (`stats.json`).
- **Single instance:** Windows uses a named mutex plus `WM_COPYDATA` to the running copy; Linux an abstract Unix socket. A second launch tells the first to show itself, and phase 4b makes it open Settings.
- **Senses:**
  - idle: Windows `GetLastInputInfo`; Linux GNOME's `org.gnome.Mutter.IdleMonitor`, else `org.freedesktop.ScreenSaver.GetSessionIdleTime`, else evdev-only keyboard idle. It feeds `ActivityReport` every 0.5 s.
  - local time: `catav-shell::local_time` from the OS clock and zone, sent every 0.5 s.
  - a wall-clock gap of more than 60 s between ticks counts as `MacSlept { duration }` (Welcome back).

- [ ] **Step 1: Write the failing tests:**
  - `second_instance_signals_the_first` (Review Focus 5);
  - `anchor_round_trips_per_display`;
  - `y_flip_keeps_the_corner`;
  - `idle_falls_back_to_keyboard_only`;
  - `wake_gap_sends_slept`.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `make test`, the Docker suite and the Xvfb smoke job. Check the binary size.
- [ ] **Step 5: Commit:** "desktop: tray, corner memory, single instance, idle and local time".

### Task 11: Preview artifacts, the try checklist and the handoff

**Files:**
- Modify:
  - `.github/workflows/ci.yml`: the artifacts are named and kept for 30 days;
  - `README.md`: a short "Windows and Linux preview" section covering how to run the CI artifact, the Linux keyboard-access rule and why it is needed, and that pop-ups are off by default.
- Create: `docs/superpowers/notes/2026-12-04-phase4a-handoff.md`:
  - the end state;
  - CPU against the gate on the user's PC and the CI runners;
  - size;
  - the Linux desktops coverage (Xvfb-verified versus untested on GNOME, Plasma, Cinnamon and Xfce);
  - the try checklist for Windows;
  - the carries into phase 4b (egui Settings and stats popover, battery and headphones, keycap labels from ToUnicodeEx/xkbcommon, hide shortcut, launch at login, first-run window, "not available on this system" in Settings).

- [ ] **Step 1: Run** `make test`, the Docker suite, `make ca-parity SIZES="140 240"` and `cargo deny check`. Expected: PASS.
- [ ] **Step 2: Write the handoff and the README section.**
- [ ] **Step 3: Commit:** "desktop: preview artifacts, try checklist, phase 4a handoff". The controller asks the user to push and to try the Windows build.
