# Rust Drawing (Phase 2) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `catav-draw`, a Rust crate that draws today's Ink cat, keyboard and every prop with `tiny-skia`, plus `catav-snap`, a Rust catsnap. Done when every catsnap scenario, action and preview scene, at sizes 140 and 240, matches the Swift catsnap image within the parity metric below. Text is excluded.

**Architecture:**
- **`catav-core`** gains `session` (CatView's non-drawing logic). Drawing never touches the brain.
- **`catav-draw`** has two layers:
  - **Renderers:** one Rust file per Swift drawing file, building a retained display list (a tree of groups with stable ids and flagged static subtrees, so a Core Animation backend stays possible in phase 3);
  - **The rasterizer:** paints the list into a premultiplied RGBA `tiny_skia::Pixmap`, with hand-written blur, group opacity, masks and glyph paths.
- **`catav-snap`** replays catsnap's scenarios through `CatSession` and the renderer, writes PNGs, and compares them with Swift's.

**Tech Stack:**
- Rust 1.92.0 (pinned).
- `catav-draw`: `tiny-skia` (BSD-3) and `ttf-parser` (MIT/Apache).
- `catav-snap`: `tiny-skia`'s `png-format` feature.

**Spec:** `docs/superpowers/specs/2026-12-02-rust-core-multiplatform-design.md` (§4 Rendering, Text and Architecture; §5 phase 2). **Map of today's drawing code:** `docs/superpowers/notes/2026-12-02-drawing-map.md`. Every implementer reads its sections for their files.

## Global Constraints

- **Phase 2 gate (spec §5):** "for every catsnap scenario and preview scene, the Rust image matches the Swift render within a small pixel tolerance (a perceptual diff), at 2 sizes." The sizes are **140 and 240** at scale 2: the app's Small and Large, with Small having the thinnest strokes. Text regions are excluded (spec §4).
- **The Swift app is untouched:** no changes under `Catav/`, `CatKit/`, `CatKitTests/`, `catsnap/` or `project.yml`. The references come from the unmodified Swift catsnap. After the last task, `make test` still passes its 499 tests.
- **Dependencies (spec §6):** "MIT/Apache/BSD/zlib-compatible and small".
  - `catav-draw` adds only `tiny-skia` and `ttf-parser`.
  - `catav-snap` adds nothing but `tiny-skia`'s PNG feature.
  - `catav-core` stays dependency-free except serde/serde_json.
- **Text (spec §4):** glyph outlines from the platform's own font files, filled as paths. On the Mac that means `/System/Library/Fonts/SFNS.ttf` and `SFNSRounded.ttf` with the `wght` axis. The Windows and Linux loaders and the bundled fallback font are phase 4.
- **The phase-1 porting rules still bind** (`docs/superpowers/plans/2026-12-02-rust-core.md`, "Porting rules" 1–10):
  - one Rust file per Swift file, in snake_case;
  - Swift names;
  - Swift's operand order and `math::min/max`;
  - Vec/BTree iteration;
  - `Random` for every `SplitMix64` draw;
  - each ported test keeps Swift's values;
  - every unported Swift test is listed in `rust/PORTING.md` with its phase.
- **Drawing state advances only when a frame is drawn,** exactly as in Swift: backlight smoothing, the settled-snow `firstClock`, fireworks slots, and the garland and food-bowl hysteresis (map §4).
  - `CatSession::skip` draws only its last step.
  - `advance` draws every step.
- **Parity rendering reproduces `CALayer.render(in:)`:**
  - `RenderOptions { ca_animations: false, .. }` hides pop-ups and the Zzz, and shows released keys at their final color (map §8.1).
  - Pixel size is `floor(2·W) × floor(2·H)` with `H = W·172/200`.
  - The cat is bottom-aligned, with canvas y at pixel row `2·k·y − frac(2H)` (map §2.8).
- **The parity metric** (spec "small pixel tolerance (a perceptual diff)"; fixed here, never loosened by a task):
  1. Compare premultiplied RGBA8.
  2. Ignore every pixel inside a text rect grown by 1 px.
  3. Average each image over 2×2 blocks (perceptual smoothing).
  4. The image passes when:
     - (a) every block's largest channel difference is ≤ 32/255;
     - (b) the mean absolute channel difference over all non-text pixels at full resolution is ≤ 1.5/255.

  If a feature can't meet this, report BLOCKED with the diff images. The controller rules; an implementer never edits the metric.
- **The garland's Combination clock uses `rem_euclid`** (map §4). It is identical to Swift for t ≥ 0 and ends Swift's infinite recursion for t < 0.
- **Privacy:** pop-up text is the only typed text in the system.
  - It lives in `CatSession` for at most its lifetime and is never logged.
  - `CatSession`'s `Debug` and `KeyEvent`'s `Debug` print `characters` as `<redacted>`.
- **Commits:** every commit message ends with the line `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`. Run `cd rust && cargo fmt` before each commit. `make rust-test` (clippy, then tests) must stay green.

## Review Focus

These are risks no task's parity run covers. Each has a test in its owning task:

1. **Themes other than the default:** 5 furs, 4 accessories, 3 eye colors and 2 keyboards (catsnap's `gallery` set).
   - Expected: the cat recolors exactly like Swift.
   - Task 11 runs parity for `idle` at 140 under each of the 14 gallery themes.
2. **Sizes other than 140/240:** Default 180, and the Settings stage at 320.
   - Expected: the same picture, no panic, no off-by-one crop.
   - Task 11 runs parity for `idle` and `typing` at 180 and 320.
3. **ISO and JIS keyboards,** which catsnap can't render.
   - Expected: every cap is drawn, with no missing or overlapping key and no panic.
   - Task 6: `iso_and_jis_draw_every_cap` counts the drawn caps against `KeyboardGeometry::make(..)` and renders without panic.
4. **Typed text leaking:**
   - Expected: a pop-up's text is gone once its lifetime ends, and it never appears in `Debug` output.
   - Task 2: `popup_text_expires_and_is_redacted`.
5. **Negative or huge clocks in drawings:** a live clock just after start, a Mac asleep for days.
   - Expected: no panic and no infinite loop.
   - Task 1 (garland at t = −60, −1, 0, 1e7) and Task 8 (every prop drawing at clock −1 and 1e7).

---

### Task 1: The `catav-draw` crate, theme and scene types

**Files:**
- Create:
  - `rust/catav-draw/Cargo.toml`;
  - `rust/catav-draw/src/{lib.rs, color.rs, theme.rs, scene.rs}`, ported from `CatKit/Render/CatTheme.swift` (with `RGBA`) and from the drawing types in `CatKit/Behavior/Props.swift` (`PropScene`, `PropAnchor`, `KeyboardLighting`, `SceneLight`);
  - `rust/catav-draw/tests/theme.rs`.
- Modify:
  - `rust/Cargo.toml` (member `catav-draw`);
  - `rust/catav-core/src/modules/new_year/garland_lights.rs` (`rem_euclid`);
  - `rust/catav-core/src/modules/new_year/fireworks_schedule.rs` (`first_after` becomes `pub`);
  - `rust/catav-core/tests/new_year.rs`.

**Interfaces:**
- Produces:
  - `catav_draw::color::RGBA { r: f64, g: f64, b: f64, a: f64 }`, with `RGBA::gray(white: f64, alpha: f64)`, which converts CG's generic gray (γ 2.2) to sRGB exactly as CG does (map §8.4);
  - `catav_draw::theme::CatTheme` (every Swift field and preset);
  - `catav_draw::scene::{PropScene, PropAnchor, KeyboardLighting, SceneLight}`. `PropScene::new(layout: &CatLayout, geometry: &KeyboardGeometry)` and `key_rect(code) -> Option<Rect>`.

- [ ] **Step 1: Write the failing tests.**
  - `tests/theme.rs`: port the theme parts of `RendererTests` (theme recolor values), plus `gallery_themes_exist` (the 14 themes catsnap's `gallery` builds, by name).
  - In `tests/new_year.rs`, add `garland_never_recurses_forever`: `brightness` in Combination mode at t = −60, −1, 0, 1e7 returns a value in 0…1, and its value at t ≥ 0 equals the old code's.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-draw --test theme && cargo test -p catav-core --test new_year`. Expected: FAIL. `catav-draw` doesn't exist yet, and `garland_never_recurses_forever` overflows the stack.
- [ ] **Step 3: Implement.** Port the files; switch the garland to `rem_euclid`; make `first_after` `pub`.
- [ ] **Step 4: Run** `make rust-test`. Expected: PASS, with the 20 golden traces unchanged.
- [ ] **Step 5: Commit:** "draw: the catav-draw crate, theme and scene types; garland clock never recurses".

### Task 2: `CatSession`: CatView's logic in the core

**Files:**
- Create: `rust/catav-core/src/session.rs` (CatView's non-drawing logic from `CatKit/View/CatView.swift`); `rust/catav-core/tests/session.rs`.
- Modify:
  - `rust/catav-core/src/behavior/preview_player.rs` (it runs on a `CatSession`, as Swift's runs on a `CatView`; `skip` returns the frame it draws);
  - `rust/catav-core/src/input/key_event.rs` (redacted `Debug`);
  - `rust/PORTING.md`.

**Interfaces:**
- Consumes: `Cat`, `CatFrame`, `CatLayout::is_over_cat`, `KeyEvent`, `PreviewPlayer`.
- Produces `catav_core::session::CatSession`:
  - **Construction:** `new(geometry, config, seed: Option<u64>, catalog: Arc<BehaviorCatalog>) -> CatSession`. A manual clock starts at 0.
  - **Clock:** `advance(&mut self, by: f64, fps: f64) -> Vec<CatFrame>` (every step drawn); `skip(&mut self, seconds: f64) -> Option<CatFrame>` (0.1 s steps, only the last frame returned); `step_to(&mut self, t: f64) -> CatFrame` (dt = `min(max(t − last, 0), 0.1)`, `1/60` on the first frame).
  - **Input:** `handle(&mut self, e: KeyEvent)`, with CatView's pause rule, mirroring-paused rule and canonical-key pop-up text; `pointer(&mut self, canvas: Option<Point>)`; `set_bedtime(&mut self, on: bool)` (sent only on a change); `set_paused(&mut self, on: bool)`.
  - **Read-outs:** `popups(&self) -> &[Popup]` with `Popup { code: KeyCode, text: String, at: f64 }`; `frame_rate(&self) -> FrameRatePreference`; `status_text(&self) -> &'static str`; `now(&self) -> f64`.
  - **The cat:** `cat(&self) -> &Cat`; `cat_mut(&mut self) -> &mut Cat`.
- `PreviewPlayer::skip(&mut self) -> Option<CatFrame>` and `PreviewPlayer::session(&self) -> &CatSession`.

- [ ] **Step 1: Write the failing tests** in `tests/session.rs`. Port the CatView logic tests that `PORTING.md` lists for phase 2/3:
  - `paused_view_does_not_queue_or_pop_keys`;
  - `the_view_sends_bedtime_changed_only_on_a_change`;
  - `live_skip_continues_from_the_skipped_time` (its manual-clock part);
  - `hooks_see_every_step`;
  - ReviewFix's "no pop-ups while paused or mirroring paused".

  Also add `popup_text_expires_and_is_redacted` (Review Focus 4): after CatView's pop-up lifetime, `popups()` is empty, and `format!("{:?}", session)` and `format!("{:?}", key_event)` contain no typed character.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-core --test session`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** `session.rs` and move `PreviewPlayer` onto it.
- [ ] **Step 4: Run** `make rust-test`. Expected: PASS. `tests/preview*.rs` and the 20 golden traces are unchanged, because `PreviewPlayer`'s behavior doesn't change.
- [ ] **Step 5: Commit:** "core: CatSession (CatView's logic), the preview player on it".

### Task 3: Display list and rasterizer, checked against Core Graphics

**Files:**
- Create:
  - `rust/catav-draw/src/display_list.rs`;
  - `rust/catav-draw/src/path.rs` (CG-identical construction: `ellipse_in`, `rounded_rect(rect, rx, ry)`, `arc(center, r, start, end, clockwise)`, `arc_tangent(p1, p2, r)`, and `union_outline(a, b)` for stroked unions);
  - `rust/catav-draw/src/raster/{mod.rs, cache.rs}`;
  - `rust/catav-draw/tests/primitives.rs`;
  - `rust/catav-draw/tests/data/cg_refs.swift`: a stand-alone script that renders each primitive case with `CALayer.render(in:)` into `tests/data/cg/<case>.png`, at 64×64 px, scale 2. The PNGs are committed.

**Interfaces:**
- Produces:
  - **Nodes:** `NodeId(&'static str)` (index-qualified where repeated); `Node::Group { id, transform: Transform, opacity: f32, mask: Option<Mask>, shadow: Option<Shadow>, children: Vec<Node>, is_static: bool }`; `Node::Shape { id, path: tiny_skia::Path, fill: Option<Paint>, stroke: Option<Stroke> }`; `Node::Text(TextRun)`.
  - **Paints and masks:** `Paint::Solid(RGBA)` or `Paint::Linear { start: Point, end: Point, stops: Vec<(f32, RGBA)>, unit_frame: Rect }` (CAGradientLayer unit space); `Stroke { width, color, dash: Option<Vec<f32>> }` (round caps and joins); `Mask::Shapes(Vec<Node>)` (alpha of the rendered nodes).
  - **Shadows and text, as data:** `Shadow { color: RGBA, opacity: f32, radius: f32, offset: Vector, path: Option<Path> }` (no `path` means the shadow comes from the content's alpha) and `TextRun { id, text: String, font: FontKind, size: f32, weight: f32, color: RGBA, frame: Rect, align: Align, upright: bool }`. Both are drawn in Task 4; until then the rasterizer skips them.
  - **`DisplayList { root: Node }`.**
  - **The rasterizer:** `raster::render(list: &DisplayList, target: &mut tiny_skia::Pixmap, base: Transform, fonts: &dyn Fonts, cache: &mut Cache)`. Group opacity and masks go offscreen whenever a subtree has more than one primitive or a fill plus a stroke. A `CATransform3DConcat(a, b)` applies `a` then `b`.
  - **`Fonts`:** a trait whose implementation comes in Task 4. The tests use a no-text stub.

- [ ] **Step 1: Write the oracle cases** in `cg_refs.swift`, then run `swift rust/catav-draw/tests/data/cg_refs.swift`. Expected: one PNG per case. The cases:
  - ellipse;
  - rounded rect with unequal radii;
  - the cubic and direction of each;
  - non-zero union of two same-direction ellipses;
  - arct mouth;
  - arc under a non-uniform scale;
  - a 0.3-unit and a 0.25-unit stroke at k = 0.7;
  - a dash `[0.6, 0.9]`;
  - a diagonal unit-space gradient on a 200×172 frame;
  - a 4-stop alpha gradient;
  - a stroked-path mask;
  - nested masks;
  - group opacity over overlapping shapes;
  - `zPosition` order of two groups;
  - a `CATransform3DConcat` chain;
  - the head-style `union` stroked.
- [ ] **Step 2: Write the failing tests** in `tests/primitives.rs`. Each case builds the same node in Rust, renders it at the same transform, and asserts the parity metric against its `cg/<case>.png`. The tests also settle map §8.6–8.7: does `render(in:)` honour group opacity and `zPosition`? Each answer is a test that pins it.
- [ ] **Step 3: Run** `cd rust && cargo test -p catav-draw --test primitives`. Expected: FAIL to compile.
- [ ] **Step 4: Implement** `display_list.rs`, `path.rs` and `raster/`. `union_outline` strokes A outside B and B outside A through masks; switch to flattened-polygon booleans only if that case fails the metric, and record that as a ruling.
- [ ] **Step 5: Run** `make rust-test`. Expected: PASS.
- [ ] **Step 6: Commit:** "draw: display list and rasterizer, matched to Core Graphics primitives".

### Task 4: Shadows and text

**Files:**
- Create:
  - `rust/catav-draw/src/raster/{blur.rs, text.rs}`;
  - `rust/catav-draw/src/fonts.rs` (the `Fonts` trait plus `MacFonts`, which loads SF and SF Rounded by weight);
  - `rust/catav-draw/tests/{shadows.rs, text.rs}`;
  - shadow cases and a CoreText metrics dump added to `tests/data/cg_refs.swift`.

**Interfaces:**
- Consumes: Task 3's `Node`, `Shadow` and `render`.
- Produces:
  - Drawing of Task 3's `Shadow` and `TextRun`.
  - `blur::sigma_for(radius: f32, device_scale: f32) -> f32`, the mapping fitted to `render(in:)`.
  - `Fonts::glyph_paths(&self, run: &TextRun) -> Vec<Path>`.
  - Text rects for the parity mask: `DisplayList::text_rects(&self, base: Transform) -> Vec<Rect>`.

- [ ] **Step 1: Add the shadow cases** to `cg_refs.swift`: radii 1.4, 1.5, 2.0, 2.2, 2.4, 3.2 and 6, at k = 0.7 and 1.2, with a `shadowPath` and from content alpha, the pop-up offset (0, 1), and 64 overlapping underglow rects. Then add a dump of CoreText advance widths and baselines for the key-label and pop-up fonts at their sizes (map §3, `CATextLayer` row). Run the script. Expected: the PNGs plus `tests/data/cg/text_metrics.txt`.
- [ ] **Step 2: Write the failing tests.**
  - `tests/shadows.rs`: each shadow case passes the parity metric against its reference.
  - `tests/text.rs`: glyph advances match `text_metrics.txt` within 0.05 canvas units; a centered upright label lands within 0.25 units of CoreText's position.
- [ ] **Step 3: Run** `cd rust && cargo test -p catav-draw --test shadows --test text`. Expected: FAIL.
- [ ] **Step 4: Implement** a three-box-blur approximation of a Gaussian, with `sigma_for` fitted on the references, plus `fonts.rs` and `text.rs` (glyph outlines through `ttf-parser`, with the variable `wght` axis).
- [ ] **Step 5: Run** `make rust-test`. Expected: PASS.
- [ ] **Step 6: Commit:** "draw: shadows fitted to Core Animation, text from the system font".

### Task 5: `catav-snap`: Rust catsnap and the parity harness

**Files:**
- Create:
  - `rust/catav-snap/{Cargo.toml, src/main.rs, src/scenarios.rs, src/compare.rs}`;
  - `rust/catav-snap/tests/harness.rs`;
  - `scripts/snap-parity.sh`.
- Modify: `rust/Cargo.toml` (member), `Makefile` (`snap-parity` target, `.PHONY`).

**Interfaces:**
- Consumes: `CatSession`, `PreviewPlayer`, `CatTheme`, and the `Renderer` from Task 6, which renders an empty list until then.
- Produces:
  - **CLI:** `catav-snap --scenario <name> --size <pt> [--theme fur:eyes:accessory:keyboard] --out <dir>` writes `<out>/<scenario>-NN.png` and `<out>/<scenario>-NN.text.json`, exactly like Swift catsnap's names (`:` becomes `-`).
  - `catav-snap --list` prints every scenario.
  - `catav-snap compare <swift_dir> <rust_dir>` prints a per-frame pass/fail with the worst block and the mean, writes side-by-side PNGs of failures, and exits non-zero on any failure.
  - **Make target:** `make snap-parity [ONLY=<glob>] [SIZES="140 240"] [THEMES=gallery]`. With `THEMES=gallery` it also runs `idle` under each of the 14 gallery themes. It builds Swift catsnap once, renders both sides into `build/parity/{swift,rust}/<size>/` (git-ignored) and compares.

- [ ] **Step 1: Write the failing tests** in `tests/harness.rs`:
  - `scenario_list_matches_swift`: `--list` equals the names parsed from `catsnap/Scenarios.swift`, the 18 `action:` forms, and the 42 previews from `BehaviorCatalog::standard()`;
  - `metric_accepts_noise_and_rejects_a_missing_shape`: 1-level noise everywhere passes; a missing 3×3 px dot fails (a);
  - `pixel_size_and_offset_match_catsnap`: at sizes 140, 180, 240 and 360, the size is `floor(2W)×floor(2H)` and the offset is `frac(2H)`, giving 0.8, 0.6, 0.8 and 0.2 px;
  - `text_rects_are_masked`: a difference inside a text rect passes.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-snap`. Expected: FAIL to compile.
- [ ] **Step 3: Implement.** Port `catsnap/Scenarios.swift` and `main.swift`'s stepping: events between advances, captures, fps, and previews as `skip` + 12 frames at `skip + length·i/11`.
- [ ] **Step 4: Run** `make rust-test`, then `make snap-parity ONLY=idle SIZES=140`. Expected: the tests pass. Parity runs end to end and reports `idle` failing, because nothing is drawn yet.
- [ ] **Step 5: Commit:** "snap: Rust catsnap and the parity harness".

### Task 6: The base scene: the cat, accessories and the keyboard

**Files:**
- Create, by porting rule 1:
  - `rust/catav-draw/src/render/{layer_kit.rs, cat_renderer.rs, accessory_layers.rs, headphones_art.rs, keyboard_layers.rs, prop_layers.rs}`;
  - `rust/catav-draw/src/renderer.rs`;
  - `rust/catav-draw/tests/{renderer.rs, keyboard.rs, duck.rs}`.

**Interfaces:**
- Consumes: Tasks 1–5.
- Produces:
  - **Constructor:** `Renderer::new(theme: CatTheme, geometry: KeyboardGeometry, catalog: &BehaviorCatalog) -> Renderer`.
  - **Updates:** `set_theme`, `set_geometry`, and `apply(&mut self, frame: &CatFrame, session: &CatSession, opts: RenderOptions)`. `apply` advances drawing state once per drawn frame, and the parity tool calls it exactly when Swift's `apply` ran.
  - **Output:** `display_list(&self) -> &DisplayList`.
  - **Options:** `RenderOptions { ca_animations: bool, text: bool }`.
  - **Prop art:** `PropArt`, a trait with `fn draw(&mut self, state: &PropState, pose: &PropPose, scene: &PropScene, theme: &CatTheme, clock: f64) -> PropOutput { nodes: Vec<(PropAnchor, Node)>, lighting: Option<KeyboardLighting>, light: Option<SceneLight> }`, registered by `PropID` in `prop_layers.rs`. Tasks 7 and 8 add one per prop.

- [ ] **Step 1: Write the failing tests:**
  - port `RendererTests`' snapshot statistics, `DuckTests:22–64` and `KeyboardLightingTests:31–65` (lit keys, legend steps of 1/16, underglow);
  - add `iso_and_jis_draw_every_cap` (Review Focus 3);
  - add `every_standard_prop_has_art`, ignored until Task 8 with `#[ignore = "props (Task 8)"]`: every `BehaviorCatalog::standard().props()` id has a registered `PropArt`.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-draw`. Expected: FAIL to compile.
- [ ] **Step 3: Port** the six files. `zPosition` and group opacity follow what Task 3's tests pinned; night dimming uses steps of 1/32.
- [ ] **Step 4: Run** `make rust-test`, then `make snap-parity`.
  - Expected: every scenario whose captured frames show no prop passes at 140 and 240. `catav-snap compare` names the prop-free frames from each frame's `BrainOutput.props`.
  - List the failures that need props for Tasks 7 and 8.
- [ ] **Step 5: Commit:** "draw: the cat, its accessories and the keyboard".

### Task 7: Holiday props

**Files:**
- Create: `rust/catav-draw/src/props/{christmas, new_year}/*.rs`, the drawing halves of `SantaHat`, `FallingSnow`, `SettledSnow`, `HolidayScarf`, `Garland`, `Countdown`, `Fireworks` and `Sparkler`.
- Tests: `rust/catav-draw/tests/{christmas_art, new_year_art}.rs`, ported from `ChristmasTests:66–165` and `NewYearTests:106, 133, 201`.

**Interfaces:**
- Consumes: Task 6's `PropArt` and `Renderer`. The props' logic is already in `catav_core::modules::{christmas, new_year}`.
- Produces: one `PropArt` per prop, registered in `prop_layers.rs`. The history state (map §4) lives in each art struct.

- [ ] **Steps 1–5:**
  1. Port the tests and watch them fail.
  2. Port the drawings.
  3. Run `make rust-test`, then `make snap-parity ONLY='christmas*,newYear*,holidaySeason,action-holdSparkler,preview-christmas*,preview-newYear*'`. Expected: all pass at 140 and 240.
  4. Commit: "draw: holiday props".

### Task 8: Every other prop

**Files:**
- Create: `rust/catav-draw/src/props/{popcorn, headphones, keyboard_backlight, battery, night_eyes, reactions, routines}/*.rs` and `src/props/caps_lock_light.rs`. These are the drawing halves of `PopcornBucket`, `TeaMug`, `HeadphonesProp`, `KeyboardBacklightProp`, `ChargingBolt`, `NightLight`, `CopyChip` and `PasteRipple`, `RoutineProps` (food bowl, litter puffs, paper clip, …) and `CapsLockLight`.
- Tests: `rust/catav-draw/tests/{props_art, backlight_art, tea_art}.rs`, ported from:
  - `PropsTests:164–262`;
  - `BacklightTests:39, 57, 82`;
  - `CapsLockTests:42`;
  - `NightTests:48`;
  - `HeadphonesTests:111, 118`;
  - `TeaTests:98`.

  Add `prop_art_survives_odd_clocks` (Review Focus 5): every registered `PropArt` draws at clock −1 and 1e7 without panic. Remove the ignore from `every_standard_prop_has_art`.

- [ ] **Steps 1–5:**
  1. Port the tests and watch them fail.
  2. Port the drawings.
  3. Run `make rust-test`, then `make snap-parity`. Expected: **every** scenario, action and preview passes at 140 and 240.
  4. Commit: "draw: every other prop".

### Task 9: Core Animation's animations as frame state

**Files:**
- Create: `rust/catav-draw/src/animations.rs` and `rust/catav-draw/tests/animations.rs`.
- Modify: `rust/catav-draw/src/render/{cat_renderer.rs, keyboard_layers.rs}`. They read `animations.rs` when `opts.ca_animations` is set.

**Interfaces:**
- Produces:
  - `PopupTrack`, driven by `session.popups()`: 0.77 s, the transform keyframes `[s .6 dy 6, 1.07/−.5, 1/0, 1/0, .98/−2]` at `[0, .2, .32, .74, 1]`, the opacity `[0, 1, 1, 1, 0]` at `[0, .12, .32, .74, 1]`, and a 0.12 s yield fade for the bubble it replaces;
  - `ZzzTrack`: a spawn every 1.35 s of the **frame clock** (Swift uses wall time; ruling: the frame clock keeps tests deterministic), sizes 6/8/10 in turn, 2.6 s ease-out from scale .7 to 1.15 plus translate (9, −20), opacity `[0, 1, 0]` at `[0, .25, 1]`;
  - `ReleaseFade`: key fill, 0.22 s ease-out.

  All values come from map §3, the "Explicit CAAnimations" row. Easing is CA's `easeOut` cubic (0, 0, 0.58, 1).

- [ ] **Step 1: Write the failing tests:**
  - `popup_keyframes_match_core_animation`: sample at each key time and between them;
  - `zzz_spawns_every_1_35_s_and_cycles_sizes`;
  - `release_fades_in_0_22_s`;
  - `parity_mode_hides_them`: with `ca_animations: false`, no pop-up or Z node exists and released keys show their final color.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-draw --test animations`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `make rust-test` and `make snap-parity`. Expected: all pass, because parity mode is unchanged.
- [ ] **Step 5: Commit:** "draw: pop-ups, Zzz and key fades as frame state".

### Task 10: Speed: static caching and the render benchmark

**Files:**
- Modify: `rust/catav-draw/src/raster/{mod.rs, cache.rs}`.
- Create:
  - `rust/catav-draw/benches/render.rs`, run by `make draw-bench` (a test binary gated by `CATAV_BENCH=1`, as phase 1's ScaleBenchmark is);
  - `docs/superpowers/notes/2026-12-02-render-cost.md`.

**Interfaces:**
- Produces: `Cache`, which keeps a bitmap per static subtree keyed by (`NodeId`, device transform, theme), dropped on theme or geometry change. The rest of the API is unchanged.

- [ ] **Step 1: Write the failing test** `static_subtrees_are_drawn_once`. Ten frames of `idle` rasterize the keyboard body and the ground shadows once; a counter in `Cache` shows it.
- [ ] **Step 2: Run it.** Expected: FAIL.
- [ ] **Step 3: Implement the cache.**
- [ ] **Step 4: Measure** with `CATAV_BENCH=1 make draw-bench`: release build, size 240, scale 2, mean µs per frame over 600 frames for idle, typing at 8 keys/s, asleep, Christmas and the busiest New Year mode.
  - Targets: idle ≤ 350 µs, typing ≤ 600 µs.
  - Record the numbers and the CPU % they imply at 30/60 fps in `render-cost.md`. Phase 3 weighs them against the energy gate (spec §4 fallback).
  - Missing a target is reported, not a failure.
- [ ] **Step 5: Run** `make rust-test` and `make snap-parity`. Expected: all pass.
- [ ] **Step 6: Commit:** "draw: static subtrees cached; render cost measured".

### Task 11: Phase gate

**Files:**
- Modify: `rust/PORTING.md`. Every phase-2 row is ported or moved to phase 3/4 with a reason.
- Create:
  - `rust/catav-snap/tests/snap_hashes.txt` and `tests/regression.rs`. The regression test renders every scenario at 140 (text off), hashes each frame's bytes and compares; it runs on macOS only, like the exact golden comparison. `CATAV_RECORD_SNAPS=1` re-records.

- [ ] **Step 1: Write the failing test** `regression.rs`. It fails until hashes are recorded.
- [ ] **Step 2: Run** `make snap-parity THEMES=gallery SIZES="140 180 240 320"`. This covers Review Focus 1 and 2: the 14 gallery themes, and sizes 180 and 320. Expected: every frame passes. Fix any failure in the renderer, never in the metric.
- [ ] **Step 3: Record the hashes** with `CATAV_RECORD_SNAPS=1 cargo test -p catav-snap --test regression`, then run without it. Expected: PASS.
- [ ] **Step 4: Check that nothing is left behind:**
  - `grep -rn "#\[ignore" rust/catav-draw rust/catav-snap` prints nothing;
  - `git diff --stat main -- Catav CatKit CatKitTests catsnap project.yml` prints nothing;
  - `make test` passes 499 tests;
  - `make rust-test` passes.
- [ ] **Step 5: Write `build/parity/review/`.** It holds side-by-side sheets (Swift | Rust | diff) for one frame of every scenario, plus `ca_animations: true` frames with pop-ups and Z's, for the user to look over.
- [ ] **Step 6: Commit:** "draw: phase 2 gate — every scene matches Swift at 140 and 240".
