# The Mac on Rust (Phase 3a) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The Mac app runs on the Rust core. It has a C bridge (`catav-ffi`) and a Swift framework, `MacShell`, holding the bridge, a Core Animation backend fed by Rust's display list, and the Mac-only shell code. `Catav` imports `MacShell` instead of `CatKit`. This phase is done when the app passes its checks, the energy gate holds and the user has tried it. Deleting `CatKit`, `CatKitTests` and `catsnap` is phase 3b, a separate plan written after the user has tried the app.

**Architecture:**
- **Rust (`catav-draw`):** gains `layer_ops`, a differ that turns consecutive display lists into a compact op stream.
- **Rust (`catav-ffi`):** a new static library with a hand-written C header. A live cat or a preview player sits behind one opaque handle: it steps, applies the renderer and diffs, in that order.
- **Swift (`MacShell`):** applies the op stream to a `CALayer` tree in one transaction per frame (backend (b) of the study). It mirrors, under the same names, the slice of CatKit's API that `Catav` uses, so the app's switch is mostly an import change.
- **Where the Mac's code comes from:** its shell code (sensors' logic, event tap, Carbon labels, purr, permission) is copied out of CatKit, which stays untouched as the reference oracle until phase 3b.

**Tech Stack:**
- Rust 1.92.0 (pinned). `catav-ffi` depends on `catav-core`, `catav-draw`, `serde` and `serde_json`.
- Swift 6 (strict concurrency), AppKit and QuartzCore, on macOS 26.
- XcodeGen (`project.yml`).

**Spec:** `docs/superpowers/specs/2026-12-02-rust-core-multiplatform-design.md` (§4 "Rendering" and its fallback, "The Mac bridge"; §5 phase 3; §6).

**Inputs every implementer reads for their task:**
- `docs/superpowers/notes/2026-12-03-mac-shell-map.md`: the Swift inventory, the Catav→CatKit API surface (§2), CatView's pipeline (§3), the Rust API and open carries (§4), and build/CI/energy (§5).
- `docs/superpowers/notes/2026-12-03-mac-backend-study.md`: the backend decision, the op set, keys and risks.
- `docs/superpowers/notes/2026-12-03-phase2-handoff.md`: the Core Graphics findings and the phase 3 carries.
- **The study's working prototype:** under the plan workspace's `ref/study/`:
  - `src/bin/record.rs`, the differ;
  - `probe/probe.swift`, the Swift executor and the `render(in:)` snapshot.

  It passed CA parity on 557/557 frames, so port from it rather than redesign.

## Global Constraints

- **Phase 3 gate (spec §5):** "Done when the Mac app passes its checks, the energy gate holds, and the user has tried it." The user's try is after Task 12. Cleanup is phase 3b's plan.
- **Energy gate (spec §4/§6):** `make energy`, app CPU, Large size, % of one core:
  - idle ≤ 2.5;
  - asleep ≤ 1.3;
  - idle-christmas ≤ 2.7;
  - typing under 5.

  These are 2.0 / 0.8 / 2.2 + 0.5 pp.
- **Backend (spec §4 fallback, decided by the study):** Core Animation fed by `Renderer::display_list()` through `layer_ops`.
  - The Mac never calls `raster::render` at runtime.
  - tiny-skia's rasterizer stays for `catav-snap`, Windows and Linux.
  - The Mac's `RenderOptions` are `{ on_screen: true, text: true, core_animation: true }` (`core_animation` from Task 6).
- **The reference stays put:**
  - `git diff --stat main -- CatKit CatKitTests catsnap` prints nothing.
  - CatKitTests' 499 tests and Swift catsnap keep working: they are the oracle for this phase.
  - The 20 golden traces stay byte-identical, `rust/catav-snap/tests/snap_hashes.txt` is unchanged, and `make snap-parity` still passes.
- **The ABI** (spec §4 "The Mac bridge"; the contract is in "Bridge contracts" below):
  - **Header:** hand-written `rust/catav-ffi/include/catav.h`, kept in sync by a test.
  - **No panics:** no exported function panics on any input. The release profile has `panic = "abort"`, so a panic kills the app. Null handles are no-ops; malformed JSON, unknown ids and non-finite numbers return `false` or `NULL` and change nothing; out-of-range numbers (times beyond ±1e9 s, pointer beyond ±1e6) are refused like non-finite ones (a pointer is sent as none, the step still happens).
  - **Ownership:**
    - returned strings are owned and freed with `catav_string_free`;
    - returned bytes stay valid until the next call on the same handle;
    - handles are used from the main thread only.
  - **Data:** cold-path data (settings, catalog, theme, stimuli, stats, placement) crosses as UTF-8 JSON; hot-path data (keys, pointer, step, ops) as C values.
  - **No callbacks** cross the ABI. The purr is a flag on the frame info.
- **Dependencies (spec §6):**
  - `catav-ffi` adds only `serde` and `serde_json`, which are already in the workspace.
  - `catav-draw` gains `serde` for `CatTheme`'s JSON, and `memmap2` (MIT OR Apache-2.0, with `libc`) to map the system font files instead of copying them onto the heap (Task 4: 12.5 MB less memory).
  - No `objc2`. No `cbindgen`: it is MPL-2.0, outside §6's MIT/Apache/BSD/zlib list.
- **Size and speed (spec §4):**
  - `[profile.release.package.catav-ffi] opt-level = 3`, beside `catav-draw` and `tiny-skia`.
  - The Release `Catav.app` grows by ≤ 3 MB over `main`'s.
  - arm64 only, as today's DMG.
- **Privacy:** no typed text is stored, logged or sent, and the app does no networking.
  - Pop-up text exists only in `CatSession`, the display list, the op stream and its `CATextLayer`.
  - `Op` and `TextRun` `Debug` print `<redacted>`.
  - `catav_handle_key` copies `characters` only inside the call.
  - Pausing flushes pop-up layers in the same main-thread turn (Task 4).
  - The Swift side never logs op contents or characters.
- **Clock (map §8.1–2):**
  - The Swift shell's time is `CACurrentMediaTime()` minus the view's creation time, so every live session starts at 0, as `CatSession::new` does.
  - Live cats get a random seed from Swift.
  - Inputs between steps are stamped at the shell's `now` (`CatSession::set_now`, Task 2).
  - The pointer is sent with the step's time.
- **Stepping contract (handoff):** each displayed frame does one session step, then `Renderer::apply`, then the diff. `catav_step` does the first two and `catav_layer_ops` the third, with nothing in between.
- **Phase-1 porting rules** still bind Rust ports: Swift names, Swift operand order, `math::min/max`, and each ported test keeps Swift's values. Swift code copied into `MacShell` keeps its names and doc comments.
- **The Swift bridge** is `MacShell/Bridge/`: one file per C handle or area (`CatavCore.swift` for `RustCat`, and so on), each a thin wrapper with no logic; the spec's "one file" became one folder once the ABI passed 40 functions.
- **Commits:**
  - every message ends with `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`;
  - run `cd rust && cargo fmt` first;
  - `make rust-test` and `make test` stay green after every task.

## Bridge contracts

This is the cross-task interface. Tasks cite it rather than restate it. Names are exact; a task that needs a change edits this section in its own commit and says why.

**C types** (`catav.h`):
- `typedef struct CatavCat CatavCat;`: a live cat or a preview player.
- `typedef struct CatavStats CatavStats;`
- `typedef struct { const uint8_t *ptr; size_t len; } CatavBytes;`
- `typedef struct { uint8_t kind; bool flags_down; uint16_t code; bool is_repeat; uint8_t modifiers; } CatavKeyEvent;`
  - `kind`: 0 down, 1 up, 2 flagsChanged.
  - `modifiers`: `ModifierSet`'s bits (shift 1, control 2, option 4, command 8, function 16, caps lock 32).
- `typedef struct { float fps_min, fps_max, fps_preferred; bool purring; double now; } CatavFrameInfo;`, where `now` is the session's time after the step.

**Live cat (Tasks 2 and 4):**
- **Lifetime and clock:**
  - `catav_cat_new(const char *setup_json, uint64_t seed) -> CatavCat*`; setup is `{"layout":"ansi"|"iso"|"jis","theme":Theme,"config":Config,"widthPt":number}`;
  - `catav_cat_free(CatavCat*)`;
  - `catav_step(cat, double now, uint8_t pointer, double x, double y) -> CatavFrameInfo`. `pointer` is 0 (not tracked), 1 (away) or 2 (at x, y in canvas units); a non-finite `now` returns the last info unchanged.
- **The layer tree:**
  - `catav_layer_ops(cat) -> CatavBytes` (len 0 when nothing changed);
  - `catav_layer_resync(cat)` (the next ops re-create every layer).
- **Input:**
  - `catav_handle_key(cat, CatavKeyEvent, const char *characters, double now)`;
  - `catav_receive(cat, const char *stimulus_json, double now) -> bool`.
- **Configuration** (each returns `bool` when it takes JSON):
  - `catav_set_config(cat, config_json)`;
  - `catav_set_theme(cat, theme_json)`;
  - `catav_set_labels(cat, labels_json)`, keyed `{"<keycode>": "label"}`;
  - `catav_set_physical_layout(cat, uint8_t)`: 0 ansi, 1 iso, 2 jis; it sets both geometry owners;
  - `catav_set_width(cat, double pt)`.
- **Switches:**
  - `catav_set_paused(cat, bool)`, which also clears the renderer's pop-ups;
  - `catav_set_show_popups`, `catav_set_reduce_motion`, `catav_set_bedtime` and `catav_set_grabbable` (each `cat, bool`).
- **Read-outs and helpers:**
  - `catav_cat_mode(cat) -> char*`, the mode's name;
  - `catav_advance(cat, double seconds, double fps)` (portraits: steps and applies each step; refuses more than 10 000 steps);
  - `catav_demo_key_code(uint32_t scalar) -> int32_t` (−1 for none);
  - `catav_string_free(char*)`.
- **Previews (Task 10):**
  - `catav_preview_new(const char *module_id, const char *preview_id, const char *setup_json) -> CatavCat*`, with seed `PreviewPlayer::SEED`;
  - `catav_preview_start(cat)` (the preview's skip);
  - `catav_preview_set_options(cat, settings_json) -> bool`;
  - `catav_preview_is_done(cat) -> bool`.

  A preview handle takes every live call without panicking. `catav_step` drives a preview player by `dt = clamp(now − last, 0, 0.1)`; the scene's clock is the sum of those clamped steps (CatKit's live preview used wall time, so a hitch or a hidden spell jumped its script forward; the result is the same at normal frame rates); keys, stimuli, the pointer, bedtime and the grab are ignored (the preview is a sandbox), and `catav_set_config` returns false (`catav_preview_set_options` changes its options). The per-call table is in `catav.h`.

**Instance-free JSON queries (Tasks 7–8):** each returns `char*` (`NULL` on bad input) unless noted.
- **Catalog and theme:**
  - `catav_catalog_json()` returns `{"modules":[Module…] in settings_order(),"statusText":{"<mode>":"…"},"sleepDelay":120}` (`sleepDelay` is `SleepModule::FALL_ASLEEP_AFTER`'s default), where `Module` is `{"id","title","summary","switchable","enabledByDefault","settings":[Spec…],"previews":[{"id","title","when"}]}`;
  - `catav_theme_options_json()` returns `{"fur":[{"raw","name"}…],"eyes":[…],"accessory":[…],"keyboard":[…]}` in `ALL` order;
  - `catav_theme_palette_json(theme_json)` returns the colors Settings reads: `{"fur","patchA","patchB","iris","kbBody"}`, each `{"r","g","b","a"}`.
- **Settings:**
  - `catav_settings_load(snapshot_json)`: the snapshot is every `catav.*` UserDefaults key with a Bool or number value. It returns `{"settings":Settings,"writes":{key:value},"removes":[key]}` (legacy migration included);
  - `catav_settings_save(settings_json)` returns `{"writes":{key:value}}`, every key `ModuleSettingsStore::save` writes;
  - the snapshot skips string-valued `catav.*` keys (CatKit's `bool(forKey:)` would parse them), and a stored number beyond ±1e9 reads as unset; nothing in 1.0.0 writes either;
  - `catav_is_bedtime(settings_json, int32_t minute) -> bool`.
- **Sensors:**
  - `catav_senses_wanted(settings_json)` returns `{"backlight","video","battery","music"}` (bools; "on screen" is applied by Swift);
  - `catav_backlight_should_report(uint8_t old_state, double old, bool new_present, double new) -> bool`, where old_state is 0 (none sent yet), 1 (sent nil) or 2 (sent `old`);
  - `catav_audio_classify(processes_json, const char *own)` takes `[{"bundleID","output","input"}…]` and returns `{"musicApp","browser","microphone"}`.
- **Keyboard:** `catav_keyboard_json(uint8_t layout)` (0 ansi, 1 iso, 2 jis) returns `{"keys":[{"code","role","symbol"}…],"usLabels":{"<code>":"label"}}` in the geometry's order — the tables live only in the core (Task 9).
- **Placement:** `catav_placement(request_json)` returns a reply. Each request is `{"op":"anchor"|"frame"|"clamp"|"targetFrame"|"defaultFrame"|"isFullScreen", …arguments in camelCase}`, and the reply is `{"result": …}`. Geometry uses CoreGraphics' Codable forms; `CornerAnchor` is `{"displayID","corner","offset":[dx,dy]}` (the stored `catav.anchor`); `visibleFrames` is `{"<display id>":rect}`; e.g. `frame` takes `anchor`, `size`, `visibleFrames`, `mainID`, and `targetFrame` takes optional `anchor`, `mainID`, `preferredID` and may reply `null`.
- **Stats:**
  - `catav_stats_new(const char *json_or_null) -> CatavStats*` (`NULL` on bad JSON) and `catav_stats_free`;
  - `catav_stats_record_key(stats, CatavKeyEvent, const char *characters, int32_t y, m, d, double at)`, which records to `StatsBook` and `TypingMetrics`;
  - `catav_stats_record_wpm(stats, double wpm, int32_t y, m, d)`;
  - `catav_stats_wpm(stats, double now) -> double` (NaN for none);
  - `catav_stats_report(stats, int32_t y, m, d)` returns `{"today":Day,"week":[Day×7],"streak":n,"recap":Recap|null}`;
  - `catav_stats_to_json(stats)`, which writes `{"days":[…],"version":2}`: version 2 means Gregorian days. 1.0.0's CatKit files are version 1, and MacShell's `StatsStore.load` re-keys a version-1 file once when the calendar isn't Gregorian;
  - `catav_stats_reset(stats)`.
  - A stats handle is used from one thread at a time (StatsStore's lock).

**JSON shapes:**
- **`Theme`:** Swift `CatTheme`'s Codable form, byte-compatible with what 1.0.0 stored in `catav.theme`: `{"fur","eyes","accessory","keyboard","increaseContrast"}` with raw-value strings.
- **`Config`:** `{"settings":Settings,"mirroringPaused":bool,"sleepDelay":number}`.
- **`Settings`:** `{"<module id>":bool, "<module>.<name>":bool|number, …}`, the explicitly set values (`ModuleSettings::entries`). Numbers beyond ±1e9 are refused (a huge value overflowed integer math in a debug build); every function taking `Settings` parses it through `catav-ffi`'s `json::module_settings`.
- **`Spec`:**
  - `{"storageKey","title","footnote"?,"kind","default","shownWhen"?,"shownWhenEquals"?:[key,value]}`;
  - `shownWhen` and `shownWhenEquals`' first element are the option's name (e.g. `["mode",2]`), as in Rust and CatKit;
  - `kind` is `{"toggle":{}}` | `{"choice":[[title,value]…]}` | `{"slider":[min,max]}` | `{"timeOfDay":{}}` | `{"location":{"latitude":key,"longitude":key}}`.
- **Stimulus:** `{"type":"<name>", …fields in camelCase}`. The names, with the core structs' fields:
  - `activityReport`, `localTime`, `secureInputChanged`, `modifiersReported`;
  - `macSlept`, `napRequested`, `dragBegan`, `dragEnded`;
  - `headphonesChanged`, `keyboardBacklightChanged` (`level`: number or null), `videoPlayingChanged`;
  - `batteryChanged` (`level`: number or null, `charging`);
  - `audioActivityChanged` (`musicApp`, `browser`, `microphone`);
  - `activityRequested` (`name`, the catalog's activity name).

**Op stream** (`catav_draw::layer_ops`; little-endian):
- **Frame:** one format-version byte (`1`), then ops, each `[code u8][handle u32][payload]`. The last op is `EndFrame`. An unchanged frame is an empty stream.
- **Handles:** 0 is the Swift-owned canvas layer. Handles are issued from 1 and never reused by one `LayerDiff`.
- **The op codes:**

  | Code | Op | Payload |
  |---|---|---|
  | 0 | `EndFrame` | |
  | 1 | `Create` | kind u8: 0 group, 1 shape, 2 gradient, 3 text |
  | 2 | `Remove` | |
  | 3 | `Children` | n u32 + handles |
  | 4 | `Mask` | container handle, or 0 |
  | 5 | `Transform` | 6 f32: a b c d tx ty |
  | 6 | `Opacity` | f32 |
  | 7 | `Path` | n u32 + segments, each tag u8 (0 move, 1 line, 2 quad, 3 cubic, 4 close) + its points as f32 pairs |
  | 8 | `Fill` | has u8 + RGBA 4×f32 |
  | 9 | `Stroke` | has u8 + width f32 + RGBA + dash n u32 + f32s |
  | 10 | `Gradient` | start 2×f32, end 2×f32, n u32 × (RGBA, location f32), frame 4×f32 |
  | 11 | `Shadow` | has u8 + RGBA + opacity f32 + radius f32 + offset 2×f32 + has-path u8 + path segments |
  | 12 | `Text` | string (u32 len + UTF-8), font u8 (0 system, 1 rounded), size f32, weight f32, RGBA, frame 4×f32, align u8, upright u8 |
  | 13 | `Animate` | began f64 (session time), duration f64 (> 0), ease u8 (0 linear, 1 easeOut), n u32 × (key f32, 6 f32 transform), m u32 × (key f32, opacity f32); keys ascend in 0…1; sent only with its group's `Create` (a changed or dropped animation re-creates the layer) |

- **Colors:** straight-alpha sRGB components, exactly the display list's `RGBA`.
- **Keys:** a child's key is `(NodeId, occurrence among earlier siblings with that id)` within its parent; a mask's list is keyed apart from the children.
- **Diffing rules:**
  - an equal subtree is skipped whole (the `is_static` contract);
  - a change of layer kind is `Remove` + `Create`;
  - `Children` is sent only when the parent's list of child handles changed: a key added, removed or moved, or a child re-created by a kind change.
  - After `LayerDiff::reset`, the next stream assumes an empty executor and sends no `Remove`s, so the executor drops every layer but the canvas first (`LayerExecutor.reset()`).

## Review Focus

These are risks no task's main tests cover. Each has a test in its owning task:

1. **Upgrading from 1.0.0 with stored settings:** the theme and anchor JSON, every module key and the 10 legacy keys.
   - Expected: everything reads back exactly as CatKit reads it.
   - Task 7: `storedSettingsReadAsCatKitReadsThem` seeds a UserDefaults suite with values written by CatKit's own encoders and store, then compares. Task 8 does the same for the anchor and a CatKit-written stats file.
2. **Hiding the cat while a pop-up shows.**
   - Expected: no layer or op stream keeps the typed text once the cat is paused.
   - Rust: Task 2, `pausing_removes_popup_layers`. Swift: Task 4, `pausingFlushesPopupText`.
3. **Bad input across the ABI:** malformed JSON, unknown module or preview ids, NaN or ±∞ times, null handles, non-UTF-8 characters.
   - Expected: no crash, and a `false`/`NULL` return.
   - `bad_input_is_refused` in Tasks 2, 7, 8 and 10.
4. **Display changes:** a move between 2× and 1× screens, or Small ↔ Large.
   - Expected: every layer and mask gets `contentsScale = backing × k`, and key labels fade as at today's widths.
   - Task 3: `contentsScaleFollowsTheDisplay`. Task 2: `width_sets_label_opacity`.
5. **Long gaps:** the Mac asleep for hours, or the display link stopped while hidden.
   - Expected: the first step back is one clamped step with a bounded op stream; `skip(∞)` returns nothing.
   - Task 2: `a_day_long_gap_is_one_step`, `skip_rejects_infinity`.

---

### Task 1: `layer_ops`: display lists to an op stream

**Files:**
- Create: `rust/catav-draw/src/layer_ops.rs` and `rust/catav-draw/tests/layer_ops.rs`.
- Modify:
  - `rust/catav-draw/src/lib.rs`;
  - `rust/catav-draw/src/display_list.rs` (`Paint::linear` uses `.get`, a handoff carry);
  - `rust/catav-draw/benches/render.rs` (prints diff µs and ops/frame, no assertion).

**Interfaces:**
- Consumes: `DisplayList { root: Node }`, `Node`, `NodeId`, `Paint`, `Stroke`, `Mask`, `Shadow` and `TextRun` (`display_list.rs`).
- Produces, in `catav_draw::layer_ops`:
  - `FORMAT_VERSION: u8 = 1`;
  - `LayerDiff::new()`;
  - `LayerDiff::ops(&mut self, list: &DisplayList, out: &mut Vec<u8>)`, which clears `out` and writes the stream (empty when unchanged);
  - `LayerDiff::reset(&mut self)`;
  - `LayerKind`;
  - `Op` (an enum mirroring the op table, with `Debug` redacting `Text`'s string);
  - `decode(bytes: &[u8]) -> Result<Vec<Op>, DecodeError>`.
  - `OpTree`, the reference executor: it applies decoded ops to handle → node records. `OpTree::apply(&mut self, ops: &[Op]) -> Result<(), DecodeError>` and `OpTree::matches(&self, list: &DisplayList) -> Result<(), String>`, which names the first difference. It is public because `catav-snap`'s tests use it too (Task 5), and it documents what an executor must do.

  The byte layout is "Op stream" above.

- [ ] **Step 1: Write the failing tests** in `tests/layer_ops.rs`, using `OpTree`:
  - `first_frame_creates_every_layer`;
  - `an_unchanged_list_yields_no_ops`: the stream is empty;
  - `a_transform_change_is_one_op`;
  - `repeated_ids_are_keyed_by_occurrence`: removing the first of two same-id siblings leaves one key `(id, 0)`. Its handle (the first's) takes the survivor's properties, and the second handle is removed;
  - `a_kind_change_recreates_the_layer`: `Solid` ↔ `Linear`;
  - `masks_are_keyed_apart_from_children`;
  - `equal_subtrees_send_nothing`;
  - `text_ops_are_redacted_in_debug`;
  - `reset_recreates_everything`;
  - `replaying_ops_reproduces_every_frame`: the bench's idle, typing, asleep, christmas and newYear-waves scenes, 300 frames each at 240 pt, `on_screen: true`. Replaying each frame's ops into one `OpTree` equals that frame's list, and a fresh `LayerDiff` on the last frame builds an equal tree;
  - `linear_with_missing_locations_does_not_panic`.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-draw --test layer_ops`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** `layer_ops.rs`, porting `ref/study/src/bin/record.rs` (`create`, `sync`, `sync_list`, `props`). Fix `Paint::linear`.
- [ ] **Step 4: Run** `make rust-test`, `CATAV_BENCH=1 make draw-bench` and `make snap-parity`.
  - Expected: PASS.
  - The bench prints the diff at ≤ 50 µs and ≤ 20 ops per idle frame (the study measured 18–41 µs and 15.7).
  - Parity and `snap_hashes` are unchanged.
- [ ] **Step 5: Commit:** "draw: layer_ops — display lists diffed into a layer op stream".

### Task 2: `catav-ffi`: the live cat

**Files:**
- Create:
  - `rust/catav-ffi/{Cargo.toml, src/lib.rs, src/cat.rs, src/json.rs, src/stimulus.rs}` (a `staticlib` + `rlib`);
  - `rust/catav-ffi/include/catav.h` ("Live cat");
  - `rust/catav-ffi/tests/{ffi_cat.rs, header.rs}`.
- Modify:
  - `rust/Cargo.toml`: the member, and `opt-level = 3` for `catav-ffi`;
  - `rust/catav-core/src/session.rs`: `pub fn set_now(&mut self, t: f64)`; `skip` rejects non-finite seconds;
  - `rust/catav-draw/src/renderer.rs`: `set_labels(&mut self, BTreeMap<KeyCode, String>)`; construction with fonts, through a process-wide `OnceLock<Arc<MacFonts>>` in `catav-ffi`;
  - `rust/catav-draw/src/animations.rs`: uses `CatSession::POPUP_LIFETIME` instead of its own 0.77;
  - `rust/catav-draw/src/theme.rs`: serde for the `Theme` JSON;
  - `rust/catav-core/tests/session.rs`.

**Interfaces:**
- Consumes: `CatSession`, `Renderer`, `LayerDiff` and the stimulus structs (`core:behavior/senses/stimulus.rs` and each module's).
- Produces "Live cat", plus `catav_layer_ops`. `CatavCat` holds `{ driver: Driver::Live(CatSession), renderer, diff, ops: Vec<u8>, last_info }`.
- `catav_step` does, in order: `set_now(now)`, the pointer (if tracked), `step_to(now)`, then `renderer.apply(&frame, &session, opts)`.

- [ ] **Step 1: Write the failing tests:**
  - In `catav-core/tests/session.rs`:
    - `inputs_are_stamped_at_set_now`: after `step_to(1.0)` and `set_now(1.4)`, `now()` is 1.4, and a key handled then is timed at 1.4. Pick an observable the brain already exposes, and name it in the test's doc comment;
    - `skip_rejects_infinity`: `skip(f64::INFINITY)` and `skip(-f64::INFINITY)` return `None` at once.
  - In `ffi_cat.rs`, through the exported functions:
    - `a_live_cat_steps_and_emits_ops`;
    - `an_idle_step_emits_few_ops`: no op is sent twice to one layer in a frame, the mean idle frame is under 4 KB, and every idle frame is under a quarter of the full tree's stream (breathing resends paths of 170–350 bytes, and a blink swaps about 30 layers);
    - `bad_input_is_refused`: malformed setup JSON → `NULL`; malformed or unknown stimulus → `false`; null handles everywhere are no-ops; NaN `now` returns the last info; non-UTF-8 characters are ignored (Review Focus 3);
    - `every_stimulus_kind_is_accepted`: one JSON per name in the contract;
    - `pausing_removes_popup_layers`: type a key, step until a pop-up `Text` op appears, then `catav_set_paused(true)`. The next ops remove those handles, and no later `Text` op carries the character (Review Focus 2);
    - `a_day_long_gap_is_one_step`: steps at 0 and 86 400 return in < 50 ms with ops < 64 KB (Review Focus 5);
    - `physical_layout_change_updates_both_owners`: after ISO, the session's and the renderer's geometry are both `KeyboardGeometry::make(Iso)`;
    - `width_sets_label_opacity`: widths 140, 180 and 240 give label opacities 0, 0.55 and 1 (Review Focus 4);
    - `theme_json_matches_swifts_codable`: the string CatKit's `JSONEncoder` writes for `.ink`, copied verbatim into the test, decodes, and re-encodes to the same keys and values;
    - `purring_is_on_the_frame_info`.
  - In `header.rs`, `the_header_declares_every_export`: every `extern "C" fn` and `#[repr(C)]` type in `src/` appears in `include/catav.h`, and vice versa.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-ffi && cargo test -p catav-core --test session`. Expected: FAIL.
- [ ] **Step 3: Implement.** Validate every argument at the edge: no `unwrap` on external data.
- [ ] **Step 4: Run** `make rust-test`, `make snap-parity` and `make test`. Expected: PASS, with golden traces and `snap_hashes` unchanged.
- [ ] **Step 5: Commit:** "ffi: the live cat over a C ABI — step, input, settings switches, layer ops".

### Task 3: `MacShell`: the framework, the build and the layer executor

**Files:**
- Create:
  - `scripts/build-rust.sh`: Homebrew rustup PATH as in the Makefile, `MACOSX_DEPLOYMENT_TARGET=26.0`, and `cargo build -p catav-ffi` (`--release` for Release);
  - `MacShell/Bridge/module.modulemap` (`module CCatav { header "../../rust/catav-ffi/include/catav.h" export * }`);
  - `MacShell/Render/LayerExecutor.swift`;
  - `MacShellTests/LayerExecutorTests.swift`.
- Modify:
  - `project.yml`: a `MacShell` static framework with a preBuild script running `scripts/build-rust.sh`, `ENABLE_USER_SCRIPT_SANDBOXING: NO` on that target, `SWIFT_INCLUDE_PATHS` for the module map, `LIBRARY_SEARCH_PATHS` = `rust/target/debug` or `rust/target/release` by configuration, and `OTHER_LDFLAGS: -lcatav_ffi` wherever `MacShell` is linked;
  - a `MacShellTests` unit-test bundle in the `Catav` scheme's test action;
  - `Makefile`: `test` runs both `CatKitTests.xctest` and `MacShellTests.xctest`.

**Interfaces:**
- Consumes: `layer_ops`' op stream (Task 1) and "Live cat" (Task 2), for real streams in tests.
- Produces:
  - `@MainActor public final class LayerExecutor`:
    - `init(canvas: CALayer)`;
    - `apply(_ stream: UnsafeRawBufferPointer) -> Bool`, which returns false and changes nothing for an unknown version or a malformed stream;
    - `setContentsScale(_ s: CGFloat)`;
    - `reset()`;
    - `layerCount: Int`.
  - `LayerExecutor.snapshot(canvasSize: CGSize, scale: CGFloat, stream: Data) -> CGImage?`: a fresh tree drawn with `render(in:)` exactly as `CatKit/View/CatView.swift:217-226` does (sRGB premultiplied, bottom-aligned).

- [ ] **Step 1: Write the failing tests** in `LayerExecutorTests`. Streams come from a live cat through the C ABI (`catav_cat_new`, `catav_step`, `catav_layer_ops`) or from hand-built bytes:
  - `createsEachKind`;
  - `removeDropsTheLayerAndItsSubtree`;
  - `childrenReorders`;
  - `transformSetsAffineTransform`;
  - `pathSetsShapePath`;
  - `fillNoneClearsFill`;
  - `gradientSetsPointsLocationsColorsFrame`;
  - `shadowSetsShadowPath`;
  - `textSetsStringFontAlignment`;
  - `maskAttachesContainer`;
  - `contentsScaleFollowsTheDisplay`: every layer and mask gets `backing × k` on create and on `setContentsScale` (Review Focus 4);
  - `badStreamChangesNothing`;
  - `snapshotDrawsAFrame`.
- [ ] **Step 2: Run** `make test FILTER=LayerExecutorTests`. Expected: FAIL.
- [ ] **Step 3: Implement** the executor, porting `ref/study/probe/probe.swift`'s `Exec`:
  - cache `CGColor`s;
  - canvas-sized part layers with anchor `.zero`, as `CatKit/Render/LayerKit.swift:24-35`, with `LayerKit.noActions`;
  - fonts and the upright flip for text, as `LayerKit.upright`.
- [ ] **Step 4: Run** `make test` and `make rust-test`. Expected: PASS. `xcodebuild` builds the Rust library through the script.
- [ ] **Step 5: Commit:** "mac: MacShell framework, Rust build phase, Core Animation layer executor".

### Task 4: `CatView` on Rust, and the energy spike

**Files:**
- Create:
  - `MacShell/Bridge/CatavCore.swift`: the one-file wrapper. `final class RustCat` owns a `CatavCat*` and frees it in `deinit`; it does the JSON coding, owned strings and bytes;
  - `MacShell/View/CatView.swift`;
  - `MacShell/Model/{KeyEvent.swift, Stimuli.swift, CatTheme.swift, BrainConfig.swift}`: the mirrors of CatKit's `KeyEvent`, `ModifierSet`, `KeyCode`, `KeyboardGeometry`, the stimulus structs Catav sends and `BrainConfig`, by the same names. `CatTheme` here is the Codable form plus `.ink`; Task 7 adds its options and palettes;
  - `MacShell/Settings/ModuleSettings.swift`, minimal: an Equatable value `values: [String: SettingValue]` that encodes as the contract's `Settings` JSON. Task 7 adds its API and the store;
  - `MacShellTests/CatViewTests.swift`;
  - `Catav/Debug/RustEnergyProbe.swift`.
- Modify:
  - `Catav/App/AppDelegate.swift`: `-CatavEnergyProbe <preset> -CatavBackend rust` runs `RustEnergyProbe`;
  - `Makefile`: `make energy BACKEND=rust` passes the flag;
  - `project.yml`: `Catav` also depends on `MacShell` (it still imports CatKit until Task 11).

**Interfaces:**
- Consumes: "Live cat" (Task 2) and `LayerExecutor` (Task 3).
- Produces `@MainActor public final class CatView: NSView`, mirroring CatKit's `CatView` as Catav uses it (map §2 "Hosting the cat view"):
  - `init(geometry:theme:config:)`;
  - the properties `theme`, `labels: [KeyCode: String]`, `geometry`, `config`, `showPopups`, `reduceMotion`, `bedtime`, `isPaused`, `mode: Mode` (a `{ name }` mirror; Task 7 adds `statusText`), `tracksPointer`, `onPurrChanged`;
  - `handle(_:)`, `receive(_:)` and `setGrabbable(_:)`.
- Per tick: the display link, then `catav_step`, then `catav_layer_ops`, then `LayerExecutor.apply`, inside one `CATransaction` with actions disabled. The transaction is skipped when the ops are empty.
- **Frame rate:** from the frame info, with CatView's "first key after a nap" bump (`CatKit/View/CatView.swift:167-170, 271-279`).
- **Pause:** `isPaused = true` calls `catav_set_paused(true)`, then runs `catav_layer_ops` and `apply` at once (the flush), then pauses the link.
- **The window:** leaving it stops the link and reports the purr off.

- [ ] **Step 1: Write the failing tests** in `CatViewTests`:
  - `stepsDrawTheCat`: a window-less view stepped by hand has layers after one tick;
  - `pausingFlushesPopupText`: after a key, a pop-up, then `isPaused = true`, no `CATextLayer` holds the character (Review Focus 2);
  - `leavingTheWindowStopsThePurr`, ported from `CatViewWindowTests`;
  - `stimuliEncodeAsTheContract`: each mirror struct encodes to the contract's JSON.
- [ ] **Step 2: Run** `make test FILTER=CatViewTests`. Expected: FAIL.
- [ ] **Step 3: Implement** the view and `RustEnergyProbe`. It is `Catav/Debug/EnergyProbe.swift`'s presets on the Rust `CatView`, with each preset's options set as settings JSON keys.
- [ ] **Step 4: Spike gate.** Run `make energy BACKEND=rust PRESETS="idle asleep idle-christmas"`, then `make energy PRESETS="idle asleep idle-christmas"` (Swift) right after.
  - Expected: Rust idle ≤ 2.5, asleep ≤ 1.3, idle-christmas ≤ 2.7.
  - Write both backends' figures in `docs/superpowers/notes/2026-12-03-mac-energy.md`.
  - **Memory:** each backend's footprint after the warm-up, from `footprint <pid>` or `vmmap --summary`, physical footprint, at idle. Write both, with `MacFonts`' share noted. This is informational: no memory gate, but a Rust figure more than 10 MB over Swift's is reported as a concern.
  - If a figure misses, profile (Instruments' Time Profiler on the probe) and report DONE_WITH_CONCERNS with the numbers and the top frames. The controller decides whether to optimize here or stop and ask the user.
- [ ] **Step 5: Run** `make test` and `make rust-test`. Expected: PASS.
- [ ] **Step 6: Commit:** "mac: CatView on the Rust core through Core Animation; energy spike measured".

### Task 5: Core Animation parity

**Files:**
- Modify: `rust/catav-snap/src/{main.rs, snap.rs}`: `--ops <dir>` writes each captured frame as a full op stream (`<name>.ops`, a fresh `LayerDiff`, parity options), next to or instead of the PNG.
- Create:
  - `Catav/Debug/LayerSnapProbe.swift`: `-CatavLayerSnap <ops-dir> <png-dir>`, which draws each stream with `LayerExecutor.snapshot`;
  - `scripts/ca-parity.sh`;
  - a `make ca-parity [SIZES=] [THEMES=]` target. It runs Swift catsnap, catav-snap `--ops` and the probe, then compares the probe's PNGs with Swift's using catav-snap's metric, as `scripts/snap-parity.sh` does.
- Modify: `Catav/App/AppDelegate.swift` (the dispatch).

**Interfaces:**
- Consumes: `LayerDiff` (Task 1), `LayerExecutor.snapshot` (Task 3) and catav-snap's compare.
- Produces: `make ca-parity`, which phase 3b keeps and points at tiny-skia's raster once Swift catsnap is gone.

- [ ] **Step 1: Write the failing test** `ops_mode_writes_a_stream_per_frame` in `rust/catav-snap/tests/harness.rs`: `--ops` on `idle` writes decodable streams whose `OpTree` equals the frame's list.
- [ ] **Step 2: Run it.** Expected: FAIL.
- [ ] **Step 3: Implement** the flag, the probe and the script.
- [ ] **Step 4: Gate.** Run `make ca-parity SIZES="140 240"` and `make ca-parity THEMES=gallery SIZES="140 180 240 320"`.
  - Expected: every scenario, action and preview frame passes the parity metric, with no known deviations (the study's worst was 5.5).
  - Record the worst block per size in `mac-energy.md`'s sibling, `docs/superpowers/notes/2026-12-03-ca-parity.md`.
  - Fix any failure in the executor or the differ, never in the metric.
- [ ] **Step 5: Run** `make rust-test` and `make test`. Expected: PASS.
- [ ] **Step 6: Commit:** "mac: Core Animation parity — every scene matches Swift catsnap".

### Task 6: The Zzz animated by Core Animation

**Files:**
- Modify:
  - `rust/catav-draw/src/{renderer.rs, display_list.rs, animations.rs, layer_ops.rs}`;
  - `MacShell/Render/LayerExecutor.swift`;
  - `MacShell/View/CatView.swift` (`core_animation: true`);
  - `rust/catav-ffi/src/cat.rs`;
  - `rust/catav-draw/tests/{animations.rs, layer_ops.rs}`;
  - `MacShellTests/LayerExecutorTests.swift`.

**Interfaces:**
- **`RenderOptions`:** gains `core_animation: bool` (default false; the Mac sets it).
- **`Node::Group`:** gains `animation: Option<Animation>`, where `Animation { began: f64, duration: f64, transform_keys: Vec<(f64, Transform)>, opacity_keys: Vec<(f64, f32)>, ease_out: bool }`.
- **`ZzzTrack`:** with `core_animation`, it emits each Z once at its spawn pose with an `Animation` from `zzz_pose`'s constants:
  - 2.6 s, easeOut;
  - scale .7 → 1.15 and translate (9, −20);
  - opacity `[0, 1, 0]` at `[0, .25, 1]`.

  The node is then equal every frame until the Z is dropped.
- **`Animate` (op 13):** `began` f64 (session time) + duration f64 + ease u8 + n u32 × (key f32, 6 f32) + m u32 × (key f32, opacity f32). It is sent only with the Z's `Create`.
- **Swift:** a `CAAnimationGroup` whose `beginTime` is `CACurrentMediaTime() − (info.now − began)` (the frame info's `now`, Task 2).

- [ ] **Step 1: Write the failing tests:**
  - `core_animation_zzz_is_one_static_node`: with `core_animation`, a Z's node is equal across frames and carries Swift's constants;
  - `animate_is_sent_once_per_z`;
  - `without_core_animation_nothing_changes`: `snap_hashes` and the existing `animations.rs` tests are unchanged;
  - Swift, `animateAddsTheZzzAnimation`: the duration, keyTimes, easeOut timing and beginTime mapping.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-draw` and `make test FILTER=LayerExecutorTests`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `make rust-test`, `make test` and `make snap-parity`. Expected: PASS.
- [ ] **Step 5: Commit:** "mac: the Zzz animated by Core Animation, as today".

### Task 7: Catalog, settings and theme across the bridge

**Files:**
- Create:
  - `rust/catav-ffi/src/{catalog.rs, settings.rs, senses.rs}` and `rust/catav-ffi/tests/ffi_settings.rs`;
  - `MacShell/Settings/{BehaviorCatalog.swift, ModuleSettingsStore.swift}`;
  - `MacShell/Model/CatTheme.swift`'s options and palettes;
  - `MacShellTests/SettingsBridgeTests.swift`.
- Modify: `MacShell/Settings/ModuleSettings.swift`; `catav.h`; `project.yml` (`MacShellTests` also links `CatKit`, for differential tests; phase 3b converts them to fixtures).

**Interfaces:**
- Consumes: "Instance-free JSON queries", namely catalog and theme, settings, `catav_is_bedtime`, `catav_senses_wanted`, `catav_backlight_should_report` and `catav_audio_classify`.
- Produces Swift mirrors with CatKit's names, as Catav uses them (map §2: settings specs + storage, themes, status text, menus):
  - `BehaviorCatalog.standard` (`settingsOrder`, `modules`, each with `id`, `title`, `summary`, `switchable`, `enabledByDefault`, `settings`, `previews`);
  - `SettingSpec`, `SettingKind`, `SettingValue`;
  - `ModuleSettings` (Task 4's value) gains:
    - `isOn(_:)` and `set(_:on:)`;
    - `subscript(spec:)`;
    - `shows(_:in:)` (Swift, mirroring `module_settings.rs:252`);
    - `clearLocation(_:)`.
  - `ModuleSettingsStore.load(from:)` and `save(_:to:)` over `UserDefaults`;
  - `CatTheme`, with `FurColor`, `EyeColor`, `Accessory` and `KeyboardFinish` (`allCases`, `displayName`), `.ink`, `.increaseContrast` and `palette`;
  - `Mode.statusText`;
  - the typed keys Catav reads (`PettingModule.purr` and `.purrVolume`, `ChristmasModule.when`, `NewYearModule.when` and `.lightMode`, `KeyboardBacklightModule.mode` and `.brightness`, `SleepModule.isBedtime`).

- [ ] **Step 1: Write the failing tests:**
  - `ffi_settings.rs`:
    - `catalog_lists_settings_order`;
    - `load_migrates_legacy_keys`;
    - `save_writes_every_module_key`;
    - `senses_follow_settings`;
    - `bad_input_is_refused`.
  - `SettingsBridgeTests`, each differential against CatKit:
    - `catalogMatchesCatKit`: every module's ids, titles, spec keys, kinds, defaults and previews;
    - `storedSettingsReadAsCatKitReadsThem` (Review Focus 1): a suite seeded with CatKit's `ModuleSettingsStore.save` of a varied `ModuleSettings` plus each of the 10 legacy keys, read by both;
    - `saveWritesWhatCatKitWrites`;
    - `showsIsOnAndClearLocationAgree`: over every spec and both states of each toggle and choice;
    - `themeJSONRoundTripsCatKits` and `palettesMatchCatKit`, for the 14 gallery themes;
    - `bedtimeAndSensesAgree`: over a grid of minutes and settings.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-ffi` and `make test FILTER=SettingsBridgeTests`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `make rust-test` and `make test`. Expected: PASS.
- [ ] **Step 5: Commit:** "mac: catalog, settings and theme through the bridge".

### Task 8: Stats, typing metrics and placement across the bridge

**Files:**
- Create:
  - `rust/catav-ffi/src/{stats.rs, placement.rs}` and `rust/catav-ffi/tests/ffi_stats.rs`;
  - `MacShell/Stats/StatsStore.swift`: CatKit's API (`init(fileURL:)`, `defaultURL`, `load`, `save`, `reset`, `recordKey(_:at:)`, `recordWPM(_:at:)`, `today`, `week(endingOn:)`, `streak(asOf:)`, `recap(for:)`, `DayStats`, `WeeklyRecap`). It keeps the file, the lock and the calendar → `LocalDay` in Swift, and the logic in Rust through `CatavStats`; `TypingMetrics` sits in the same handle (`wpm(at:)`);
  - `MacShell/Placement/Placement.swift`: `Placement`, `CornerAnchor` (Codable, the stored `catav.anchor` form) and `FullScreen`;
  - `MacShellTests/StatsPlacementTests.swift`.
- Modify: `catav.h`.

**Interfaces:**
- Consumes: "Instance-free JSON queries", namely stats and placement, plus `catav_stats_record_key` for keys.
- Produces the Swift mirrors above. Catav's `AppModel` records a key with `stats.recordKey(e, at:)`; it computes `producesCharacter` in Rust, from the event.

- [ ] **Step 1: Write the failing tests:**
  - `ffi_stats.rs`: `records_and_reports`, `wpm_follows_typing`, `bad_input_is_refused`;
  - `StatsPlacementTests`, differential against CatKit:
    - `aCatKitStatsFileLoads`, with every query equal over a generated 60-day history;
    - `recordingMatchesCatKit`;
    - `wpmMatchesCatKit`;
    - `placementMatchesCatKit`: over a grid of frames, anchors, screens and display ids;
    - `anchorJSONRoundTrips` (Review Focus 1);
    - `fullScreenMatchesCatKit`.
- [ ] **Step 2: Run** them. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `make rust-test` and `make test`. Expected: PASS.
- [ ] **Step 5: Commit:** "mac: stats, typing metrics and placement through the bridge".

### Task 9: The Mac shell code into `MacShell`

**Files:**
- Create, copied from CatKit (which stays untouched) and adapted only to MacShell's types:
  - `MacShell/Senses/{SenseLoop.swift, VideoDetection.swift, HeadphonesDetection.swift, LocalTime+Make.swift (with ZoneCoordinates)}`;
  - `MacShell/Input/{EventTapLogic.swift, LayoutLabels.swift, PermissionTracker.swift}`;
  - `MacShell/Audio/PurrGenerator.swift`.
- Create the tests, copied from `CatKitTests` with Swift's values: `MacShellTests/{CapsLockFlagTests, HeadphonesDetectionTests, LayoutLabelTests, PermissionTrackerTests, PurrGeneratorTests, SenseLoopTests, ZoneCoordinatesTests, LocalTimeTests, VideoDetectionTests}.swift`.

**Interfaces:**
- Consumes:
  - `ModuleSettings` and the stimuli (Tasks 4 and 7);
  - `catav_senses_wanted`, `catav_backlight_should_report` and `catav_audio_classify` (Task 7). `KeyboardBacklightModule.wantsReadings` and `shouldReport`, `VideoSense.wanted` and `AudioActivity.classify` become thin Swift calls into these, under the same names.
- Produces the same public API as CatKit's copies (map §1a, the SHELL rows).

- [ ] **Step 1: Copy the 21 tests** PORTING.md lists for the Mac shell:
  - CapsLock 1, Headphones 1, LayoutLabels 7;
  - PermissionTracker 2, purr 1, SenseLoop 5;
  - zone.tab 1, Gregorian LocalTime 1, VideoDetection 2.
- [ ] **Step 2: Run** `make test FILTER=MacShellTests`. Expected: FAIL to compile.
- [ ] **Step 3: Copy and adapt the sources.**
- [ ] **Step 4: Run** `make test`. Expected: PASS, with the 21 tests in MacShellTests and the 499 in CatKitTests unchanged.
- [ ] **Step 5: Commit:** "mac: the Mac shell code and its tests in MacShell".

### Task 10: Previews, portraits and demo typing

**Files:**
- Create:
  - `rust/catav-ffi/src/preview.rs` and `rust/catav-ffi/tests/ffi_preview.rs`;
  - `MacShell/Settings/PreviewPlayer.swift`, mirroring CatKit's (`init(_:of:options:theme:geometry:reduceMotion:)`, `view`, `start()`, `setOptions(_:)`, `isDone`);
  - `MacShellTests/PreviewTests.swift`.
- Modify:
  - `MacShell/View/CatView.swift`: `demoText`, ported from `CatKit/View/CatView.swift:312-331` with `catav_demo_key_code`; `static func portrait(theme:pixels:) -> CGImage?`;
  - `catav.h`.

**Interfaces:**
- Consumes: "Previews" (contract), `LayerExecutor.snapshot` (Task 3) and `catav_advance` (Task 2).
- **Portrait:** a seeded cat `catav_advance`d 0.6 s at 30 fps in a 200 × 172 view, snapshotted and cropped to (56, 12, 88, 88), exactly as `CatKit/View/CatView.swift:229`.

- [ ] **Step 1: Write the failing tests:**
  - `ffi_preview.rs`:
    - `every_catalog_preview_plays`: each module's previews create, start and step 2 s;
    - `a_fixed_seed_plays_the_same`: two players' op streams are identical;
    - `bad_input_is_refused`: unknown module and preview ids give `NULL`.
  - `PreviewTests`:
    - `playerIsReleasedWithItsView`, ported;
    - `liveSkipContinuesFromTheSkippedTime`, its live-clock half, ported;
    - `portraitMatchesCatKit`: the Ink portrait against CatKit's — at 88 px every 2×2 block within 8/255 and the mean within 0.25/255, and at 104 px (Settings' size) every pixel within 8/255;
    - `demoTypingPressesDemoKeys`.
- [ ] **Step 2: Run** them. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `make rust-test` and `make test`. Expected: PASS.
- [ ] **Step 5: Commit:** "mac: previews, portraits and demo typing on the Rust core".

### Task 11: The app switches to `MacShell`

**Files:**
- Modify:
  - every `Catav/` file that imports CatKit (19, map §1b) imports `MacShell` instead;
  - `Catav/Debug/EnergyProbe.swift` becomes the Rust probe: `RustEnergyProbe.swift` is merged into it, the `-CatavBackend` flag is removed, and a `typing` preset is added (demo text at 8 keys/s);
  - `project.yml`: `Catav` depends on `MacShell` and KeyboardShortcuts only, not CatKit;
  - `Makefile`: `energy` presets add `typing`.

**Interfaces:**
- Consumes: everything above.
- Produces: the app on Rust.

- [ ] **Step 1: Switch the imports and fix each call site** the mirrors don't cover:
  - stimuli that were protocol existentials;
  - `KeyInput` for metrics, which now goes into `stats.recordKey`;
  - `SenseLoop` closures;
  - the mode for the menu (`catav_cat_mode`).

  `grep -rn "import CatKit" Catav` prints nothing.
- [ ] **Step 2: Run** `make build`, `make test` and `make rust-test`. Expected: PASS.
- [ ] **Step 3: Run** `make ca-parity SIZES="140 240"`. Expected: PASS.
- [ ] **Step 4: Run the energy gate** with `make energy`. Expected:
  - idle ≤ 2.5, asleep ≤ 1.3, idle-christmas ≤ 2.7;
  - typing < 5.

  Add the figures to `mac-energy.md`, with the memory comparison measured as in Task 4 step 4.
- [ ] **Step 5: Check the screens.** `Catav -CatavSnapshotUI <dir>` on `main` and on this branch; the Settings, popover and onboarding images differ only in the cat's live pixels. Put both sets side by side in `build/phase3/ui/` for the review.
- [ ] **Step 6: Check the size.** The Release `Catav.app` grows ≤ 3 MB over `main`'s (`du -sk`). Record it in `mac-energy.md`.
- [ ] **Step 7: Commit:** "mac: the app runs on the Rust core".

### Task 11b: The core's per-frame cost (energy gate)

Added after Task 11's side-by-side run. Rust against Swift, interleaved in one session: idle +0.3–0.6 pp, idle-christmas +0.6–0.7, typing +1.1, New Year waves +3.3 (5.7 % against 2.4 %). Core Animation's commit costs what Swift's does. The extra is the core's per-frame work: session step and `Renderer::apply` rebuild the whole display list (about 370 nodes), and the differ compares it deeply against the last one. Swift's renderer sets about 70 properties. On the efficiency cores the app runs on, that costs 3–5× the bench's figures. Task 11's report (`.superpowers/sdd/2026-12-03-mac-on-rust/task-11-report.md`, "Where Rust spends more") has the `sample` breakdown.

**Gate (spec §4, "within +0.5 percentage point of today's figures", read against Swift measured in the same session, because the machine's load moves both):**
- Rust minus Swift ≤ +0.5 pp for idle, asleep, idle-christmas and typing, interleaved with `main`'s Release build as in Task 11, two rounds.
- New Year waves is reported, with a target of ≤ +1.0 pp.

**Files:** as the profile leads. Expect `rust/catav-draw/src/{renderer.rs, render/*, props/*, display_list.rs, layer_ops/diff.rs}`, `rust/catav-ffi/src/cat.rs`, `rust/catav-draw/benches/render.rs`, and `docs/superpowers/notes/2026-12-03-mac-energy.md`.

**Interfaces:**
- Unchanged: the C ABI, the op-stream format, and what each frame's display list contains.
- Allowed: how nodes are shared or built (for example `Arc`-shared unchanged subtrees with a pointer-equality fast path in the differ).

- [ ] **Step 1: Measure first.**
  - Add a bench line for the Mac's path to `benches/render.rs`: step, `apply` and diff per frame with `{ on_screen: true, text: true, core_animation: true }`, for idle, typing, christmas and newYear waves. Record its baseline.
  - Profile the energy probe (`sample` or Instruments) and list the top costs.
- [ ] **Step 2: Fix the largest costs, one at a time.** Measure after each with the bench line and record it. Candidate levers:
  - unchanged subtrees built again and deep-compared every frame; share them between frames so the differ skips them in O(1);
  - `PropDrawings::apply` and prop-output clones (the garland's 240 bulb `MutablePath` → `Path` rebuilds, HeadphonesDrawing's `Vec`), already listed in `render-cost.md` "Measured and not done";
  - allocations in the display-list build;
  - the Swift executor's decode and sets, if the profile shows them.
- [ ] **Step 3: Nothing visible changes.**
  - `make rust-test` passes, including `replaying_ops_reproduces_every_frame`;
  - `make snap-parity` and `make ca-parity SIZES="140 240"` pass, with `snap_hashes.txt` unchanged;
  - `make test` passes.
- [ ] **Step 4: Gate.** Run Rust against Swift interleaved (idle, asleep, idle-christmas, typing, newyear-waves; two rounds; machine load noted). Write the table to `mac-energy.md`. If a gated figure still misses, report DONE_WITH_CONCERNS with the new profile.
- [ ] **Step 5: Commit:** "draw: the core's per-frame work cut for the Mac's energy gate".

### Task 12: Release pipeline, docs and the hands-on list

**Files:**
- Modify:
  - `.github/workflows/release.yml`: `brew install rustup`, then `rustup-init -y --default-toolchain none --no-modify-path` before `make test` (`rust/rust-toolchain.toml` pins 1.92.0);
  - `Makefile`: `test` also runs `rust-test`;
  - `README.md`: building from source needs Rust (rustup), and how;
  - `rust/PORTING.md`: the Mac-shell rows now point to `MacShellTests`; RendererBenchmark's two budgets are ported or ruled.
- Create: `docs/superpowers/notes/2026-12-03-phase3a-handoff.md`:
  - the energy and CA parity figures;
  - the on-screen checks for the user;
  - the carries for phase 3b.

**Interfaces:**
- Consumes and produces nothing new.
- The on-screen checks for the user (from the handoff "On-screen behaviour to check by eye" and the study's risks):
  - ground shadows and key glows (`shadowPath`);
  - pop-ups, including their shadow and the 0.12 s yield;
  - the Zzz;
  - key-release fades;
  - AZERTY labels;
  - petting and its purr, and the Option-drag;
  - previews and portraits in Settings;
  - New Year finale smoothness;
  - a move between displays;
  - hide and show while typing.
- The carries for phase 3b:
  - delete `CatKit`, `CatKitTests` and `catsnap`;
  - move `CatKitTests/BehaviorGolden/Fixtures` into `rust/`;
  - replace `harness.rs`'s reads of Swift sources;
  - turn the differential tests into recorded fixtures;
  - point `make ca-parity` at tiny-skia's raster;
  - retire `snap-parity`, `golden-record`, `bench` and `snap`, or move them to Rust.

- [ ] **Step 1: Run** `make test`, which now includes the Rust tests, and `make build CONFIG=Release`. Expected: PASS.
- [ ] **Step 2: Check `release.yml` by reading it.** It must still check out the tag, select Xcode, install XcodeGen and Rust, test, build the DMG and publish. `actionlint .github/workflows/release.yml`, if installed, prints nothing.
- [ ] **Step 3: Write the handoff note and update PORTING.md.**
- [ ] **Step 4: Commit:** "mac: release pipeline builds Rust; phase 3a handoff and on-screen checks".
