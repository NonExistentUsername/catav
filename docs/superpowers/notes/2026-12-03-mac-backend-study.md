# How the Mac puts the cat on screen after the Rust switch (study, 2026-12-03)

This study is for phase 3's first decision: which Mac backend meets the energy gate (spec §4, `docs/superpowers/specs/2026-12-02-rust-core-multiplatform-design.md:75-86`) when the tiny-skia renderer alone misses it (`docs/superpowers/notes/2026-12-02-render-cost.md:282-336`).

**Verdict: (b), the Core Animation native backend, with the executor in Swift.**
- **How it works:** Rust diffs consecutive display lists into a small op stream, and Swift applies the stream to a `CALayer` tree.
- **Energy:** a prototype replayed real op streams in a floating panel. It used 0.1–0.7 pp less app CPU than today's Swift `CatView`, before Rust's own work (about 0.04–0.3 pp in the gated scenes) is added. Estimated app totals, against the gate:
  - idle 1.6–1.9 % (gate ≤ 2.5);
  - asleep about 0.7 % (gate ≤ 1.3);
  - Christmas 1.9–2.3 % (gate ≤ 2.7).
- **Fidelity:** `render(in:)` of the prototype's tree matches Swift catsnap on 557 of 557 frames at 240 pt. The worst 2×2 block is 5.5/255 and 99.9 % of pixels are identical. tiny-skia's worst on the same frames is 28.25.
- **Why not the others:** (a) is estimated at 5–6 % idle, and the optimistic floor still misses the gate. (c) only matches (b)'s CPU by resampling bitmaps, which loses fidelity.

Tags: **m** = measured here (or in the cited file); **e** = estimated, with the arithmetic shown. Machine: Apple M4 Pro, macOS 27, Rust 1.92, Swift 6.4.2.

## 1. Method (scratch only; sources kept in `build/study/`, which is gitignored)

**Rust programs** (`build/study/src/`, built with `CARGO_TARGET_DIR=/tmp/catav-study-target`, opt-level 3, no LTO):
- `main.rs`: drives the bench's scenes (`rust/catav-draw/benches/render.rs:116-154`) at 240 pt with `RenderOptions { on_screen: true, text: true }` and MacFonts, 600 frames each. It reports:
  - the anatomy of each frame's list;
  - a node-by-node diff of consecutive lists;
  - device-space leaf bounding boxes, clipped by ancestor masks, for the dirty-rect and hybrid numbers.
- `bin/record.rs`: a working differ. It turns each frame into an op stream (§5), times step, build and diff+encode, and writes `.bin` streams.
- `bin/scenario_ops.rs`: replays the catsnap scenarios with catav-snap's own stepping (`rust/catav-snap/src/snap.rs:217-262`) in parity mode, and writes each capture as one full op stream.

**Swift probe** (`build/study/probe/probe.swift`, linked against the Release `CatKit.framework`):
- **The panel:** a borderless `.statusBar` panel at 240 × 206.4 pt, bottom-left, like `Catav/Debug/EnergyProbe.swift:26-33`.
- **The executor:** applies an op stream in one `CATransaction` with actions disabled. Each node becomes one layer: `CALayer`, `CAShapeLayer`, `CAGradientLayer` or `CATextLayer`.
- **The clock:** a `CADisplayLink` at the scene's rate.
- **CPU:** measured with `getrusage` over 15 s after a 3 s warm-up (8 s when asleep). There were three passes, and pairs within a pass are the fair comparison. Run-to-run spread is about ±0.5 pp.
- **Snapshots:** `snapshot` mode builds the tree and draws it with `render(in:)` exactly as `CatView.snapshot` does (`CatKit/View/CatView.swift:217-226`).

## 2. The display list

**Node kinds** (`rust/catav-draw/src/display_list.rs`):

| Kind | Properties | Lines |
|---|---|---|
| `Group` | `id`, `transform` (affine), `opacity`, `mask: Option<Mask::Shapes(Vec<Node>)>`, `shadow: Option<Shadow>`, `children`, `is_static` | 58-66, 136-139 |
| `Shape` | `id`, `path` (tiny-skia `Path`, f32, canvas units), `fill: Option<Paint>`, `stroke: Option<Stroke { width, color, dash }>` | 68-73, 128-132 |
| `Paint` | `Solid(RGBA)` or `Linear { start, end, stops, unit_frame }`, a `CAGradientLayer`. Every gradient shape's path is exactly its `unit_frame` rect (m: 0 non-rect in all scenes) | 79-91 |
| `Shadow` | `color`, `opacity`, `radius`, `offset`, `path: Option<Path>`. The path is set only `on_screen`, standing for `shadowPath` | 151-157 |
| `Text` | `TextRun { id, text, font (System/Rounded), size, weight, color, frame, align, upright }`, a `CATextLayer` | 181-191 |

**What hidden parts look like.** Hidden layers are left out of the list rather than flagged. For example, a closed eye drops its whole group (`render/cat_renderer.rs:1075`), so blinks show up as structure changes.

**Wrapper groups.** `with_*` wraps a leaf in a group that shares the leaf's id (`display_list.rs:301-306`).

**Per frame (m, average over 600 frames, app config, 240 pt):**

| Scene (fps) | Nodes | Groups / shapes / texts | Wrappers | Masks (nodes in them) | Static groups (nodes under) | Shadows: path / content | Gradients | Path points | Layers: 1:1 (nodes + mask containers) / wrappers merged (e) |
|---|---|---|---|---|---|---|---|---|---|
| idle (30) | 372 | 188 / 120 / 64 | 88 | 9 (20) | 68 (201) | 2 / 2 | 5 | 1960 | 381 / ~293 |
| typing (60) | 378 | 190 / 122 / 66 | 89 | 9 (20) | 68 (202) | 4.6 / 2 | 5 | 2021 | 387 / ~298 |
| asleep (10) | 349 | 178 / 105 / 66 | 80 | 7 (18) | 68 (201) | 2 / 0 | 5 | 1791 | 356 / ~276 |
| christmas (30) | 409 | 200 / 145 / 64 | 94 | 15 (26) | 68 (201) | 2 / 2 | 11 | 3058 | 424 / ~330 |
| newYear-waves (30) | 976 | 440 / 472 / 64 | 272 | 13 (24) | 310 (505) | 2.1 / 2.4 | 6 | 8622 | 989 / ~717 |

**What changes between consecutive frames (m, nodes per frame, average with the maximum in parentheses):**

| Scene | Any | Transform | Opacity | Path (points) | Fill/gradient | Stroke | Shadow | Text | Structure | Added / removed | Static subtrees dirty |
|---|---|---|---|---|---|---|---|---|---|---|---|
| idle | 14.3 (36) | 4.7 (10) | 0.1 | 7.5 (236 pts) | 2.0 | 0 | 0 | 0 | 0.03 | 0.3 / 0.3 (max 28: a blink) | 0 |
| typing | 30.8 (47) | 9.6 (18) | 1.3 | 16.0 (392 pts) | 3.75 | 0.01 | 0 | 0.26 | 0.25 | 0.84 / 0.82 | 2.0 (key caps) |
| asleep | 14.0 (16) | 5.9 | 1.8 | 6.0 (218 pts) | 2.0 | 0 | 0 | 0 | 0.14 | 0.14 / 0.14 | 0 |
| christmas | 18.3 (40) | 6.6 | 0.2 | 9.5 (680 pts) | 2.0 | 0 | 0 | 0 | 0.03 | 0.3 / 0.3 | 0 |
| newYear-waves | 162 (322) | 5.5 | 128.7 (bulbs) | 25 (1367 pts) | 2.5 (84) | 0.1 | 0.02 | 0.43 (63) | 0.1 | 0.5 / 0.5 | 128 |

**Which nodes change, by id (m, per frame).**
- **Idle:**
  - `armFill` gradient endpoints ×2, `limbMask.path` ×2, `toes.path` ×2;
  - `rimTail` and `tailFill` paths;
  - the `bodyGroup`, `rimBody`, `headGroup` and `rimHeadGroup` transforms (about 1 each);
  - occasionally the pupils (0.27), lids (0.21) and paw edge and mask (0.25).
- **Typing adds:**
  - pupils and glints (about 2);
  - paw edges and masks (1.9);
  - `key.fill` (1.75, the release fades);
  - `pop.opacity` (1.3) and `pop.transform` (0.94);
  - `keyLabel.text` and `keyLabel.transform` (0.26).
- **Christmas adds:** `farFlakes` and `nearFlakes` paths, and the settled-snow ear transforms.

**Dirty rects (m).** These are the union of what changed, clipped by masks, as a share of the 480 × 412 target: idle 35.5 % (max 37 %), typing 40 % (max 100 %), asleep 43 %, christmas 73 %, newYear 89 %.

**Hybrid leaves (m), idle.**
- 9.5 leaves change their own content per frame (11.2 % of target pixels).
- 34.3 leaves change only their device transform (the breathing body and head).
- 140 leaves are unchanged.

**The differ prototype's output (m, `record.rs`).** Ops per frame, op-stream bytes per frame, and diff + encode time (which includes keeping a clone of the list):

| Scene | Ops/frame | Bytes/frame | Diff + encode |
|---|---|---|---|
| idle | 15.7 | 2.5 KB | 18–41 µs |
| typing | 34.5 | 4.3 KB | 26 µs |
| asleep | 16.3 | 2.4 KB | 18 µs |
| christmas | 19.7 | 6.4 KB | 26–28 µs |
| newYear-waves | 165 | 13.8 KB | 70–80 µs |

The first frame is 33 KB (idle) and 104 KB (newYear).

**Rust step and build (m):**
- `CatSession::step_to`: 1.8–4.9 µs;
- `Renderer::apply` plus `display_list()`: 20–47 µs, and 138–159 µs in New Year.

## 3. Today's Swift on-screen renderer

| Part | Layer kinds | Lines |
|---|---|---|
| Canvas | `CALayer` at `(0, H)`, transform `scale(k, −k)`. Every part layer is canvas-sized with anchor `.zero` (`LayerKit.configure`) | `CatRenderer.swift:419-437`, `LayerKit.swift:24-28` |
| Body, head, ears, eyes, mouth, whiskers, tail | `CAShapeLayer` in `CALayer` groups | `CatRenderer.swift:126-412` |
| Rim light | `CAGradientLayer` masked by a group of stroked `CAShapeLayer`s | `:157-187` |
| Volumes, arm fills, prop shading | `CAGradientLayer` with a `CAShapeLayer` mask (arms: a mask group of limb and paw) | `:787-804`, `:375-390` |
| Masks | rim, volumes, patches, eye content, arms and arm edges, scarf (`AccessoryLayers.swift:83-86`), ducking cuts on upper/lower | `:957-987` |
| Shadows | `shadowPath` on keycaps, underglow, ground shadows, the pop bubble and the copy chip. A content shadow for the eye glow. `shadowGroup.shouldRasterize` | `KeyboardLayers.swift:168,194`, `CatRenderer.swift:151,503,806-816` |
| Text | `CATextLayer`: 64 key labels, pop-ups, Zzz (`LayerKit.upright` flip) | `KeyboardLayers.swift:172-178`, `LayerKit.swift:67-72` |
| Arm order | `zPosition = paw.y` | `CatRenderer.swift:683` |

**Each frame.**
- **Where it runs:** `CatView.step` calls `CatRenderer.apply` inside `CATransaction.begin()` with `setDisableActions(true)` (`CatView.swift:242-269`, `CatRenderer.swift:540-729`). Every layer also carries `LayerKit.noActions` (`LayerKit.swift:30-35`).
- **What it sets:** about 16 transforms, 24 paths and 30 other properties (opacity, `isHidden`, colors, `zPosition`, gradient points) every frame, changed or not (counted from the code). Prop drawings apply their own.
- **Frame rate:** set per mode on the display link: 10, 30 or 60 fps (`CatView.swift:137-141,271-279`; `CatKit/Behavior/Modes/Strategies.swift:120-122`).

**Core Animation animations, which run in the render server at the display's rate:**
- the pop-up: a `CAAnimationGroup` of keyframe `transform` and `opacity` over 0.77 s, and a 0.12 s yield fade (`CatRenderer.swift:469-538`);
- the Zzz: a `transform` basic animation and keyframe `opacity`, easeOut, 2.6 s (`:824-855`);
- the key release: a `fillColor` basic animation, 0.22 s (`KeyboardLayers.swift:112-133`).

**Tree size (m, `countLayers` of the live `rootLayer`, masks included):** 248 idle, 250 asleep or typing, 279 Christmas, 706 New Year finale.

**Per-frame cost.**
- **On a detached tree** (m, `make bench` today, `CatKitTests/RendererBenchmark.swift`, apply plus commit, no window): idle 15.1 µs, Christmas 19.1 µs, New Year finale 48.8 / 56.9 / 60.0 µs (chase / slow fade / waves). The brain takes 5.5 µs.
- **In a live panel** (m, the probe's `catview` mode, app CPU):
  - idle 1.52–1.75 %;
  - asleep 0.52–0.72 %;
  - Christmas 1.62 %;
  - New Year finale 2.87 %;
  - typing (the demo text, about 6 keys/s) 3.49–4.74 %.
- **An empty display link** costs 0.45–0.54 % at 30 fps, 0.21 % at 10 and 0.85 % at 60.
- **So what costs is the commit to the render server, not `apply`:** about 330–430 µs of CPU per idle frame beyond the empty link, against 15 µs of `apply`.

## 4. Candidates

**CPU** (app CPU % of one core, Large size).
- **Building blocks:**
  - the link, the replay and the IOSurface present are measured here (m);
  - the raster is from `render-cost.md:286-293` (m);
  - the sums are estimates (e).
- **App overhead** above the `CatView` equivalent is about 0.3 pp idle, 0.2 asleep and 0.6 with Christmas (e). That is `make energy`'s figures (`build/energy*.out`: 1.71–2.06 / 0.78–0.88 / 2.18–2.25) minus this probe's `CatView`.

| | Idle @30 (gate 2.5) | Asleep @10 (gate 1.3) | Christmas @30 (gate 2.7) | Typing @60 (< 5, by hand) |
|---|---|---|---|---|
| Today's Swift `CatView` (m) | 1.52–1.75 | 0.52–0.72 | 1.62 | 3.49–4.74 |
| **(a)** link 0.45–0.54 + IOSurface present +0.6–0.9 (m) + raster 1446 µs × 30 = 4.3 + Rust ≈ 0.1 | **≈ 5.5–5.9 + 0.3 = 5.8–6.2 ✗** | 0.21 + 0.26 + 1.46 + 0.03 + 0.2 ≈ **2.2 ✗** | 0.5 + 0.7 + 7.6 + 0.1 + 0.6 ≈ **9.5 ✗** | 0.85 + 1.0 + 11.2 + 0.3 + 0.3 ≈ **13.6 ✗** |
| (a) with dirty rects: raster about 1.2 ms (`render-cost.md:328-331`) | ≈ 5.1–5.5 ✗. Floor if the raster shrank to the 35.5 % dirty area: ≈ 0.5 ms → **≈ 3.0 ✗** | ≈ 1.9 ✗ | dirty area 73 %: ≈ 7+ ✗ | ✗ |
| **(b)** replay (m) + Rust step, build and diff (m per frame, e sum) + overhead | 1.15–1.25 + (45–90 µs × 30 = 0.14–0.27) + 0.3 ≈ **1.6–1.9 ✓** | 0.41–0.45 + 0.04 + 0.2 ≈ **0.7 ✓** | 1.13–1.50 + 0.18 + 0.6 ≈ **1.9–2.3 ✓** | 3.16–4.07 (8 keys/s) + 0.31 + 0.3 ≈ **3.8–4.7 ✓ (tight)** |
| **(c)** CA side (m: hybrid-io, 10 × 50 px leaves + 5 transforms, 1.48 vs 1.25 for the (b) replay in the same pass) + raster of 9.5 changed leaves (11.2 % px) ≈ 150–300 µs (e, from the `render-cost.md:311-319` breakdown) + Rust + overhead | 1.48 + 0.45–0.9 + 0.2 + 0.3 ≈ **2.4–2.9 ~** | ≈ 0.9 ~ | snow leaves cover 108 % px: ✗ (e) | 20 changed leaves @60: hybrid-io probe alone 4.43 → ✗ (e) |

- **Presentation of (a) by `CGImage` contents:** 7.92 % at 30 fps for presenting alone (m), so (a) must use double-buffered IOSurfaces. The (c) leaves alike: with `CGImage` contents, 4.97 % (m).
- **New Year finale @30, which has no gate:**
  - Swift `CatView`: 2.87 (m);
  - (b): replay 2.18–3.36 (m) + Rust 218 µs × 30 = 0.65 ≈ 2.8–4.0 (e);
  - (a): 4632 µs raster, ≈ 14.5 (e).

**Fidelity to today's on-screen look, and automatic checks:**

| | On screen | `render(in:)` against catsnap (the parity metric) | Automatic checks |
|---|---|---|---|
| (a) | tiny-skia emulates CG and CA: the thin-stroke model, Generic-RGB gradients, blur sigmas, `shadowPath`, z-order, the animations. Text comes from Rust's glyphs, not `CATextLayer`. An IOSurface needs an sRGB tag, or colors shift on P3 displays (untested) | It is the tiny-skia raster itself. 557 non-preview frames @240: all pass, worst 28.25, average 15.1 (m, `build/parity/compare-240.txt`). @140: 8 known deviations at 33 | `make snap-parity`, `tests/on_screen_cache.rs`. On-screen-only paths by eye |
| **(b)** | The same layer kinds and properties as today, so Core Animation rasterizes them as it does now: `CATextLayer` text, CA's own Generic-RGB gradients, real `shadowPath`, CA group opacity. Wrappers add group layers, which draw the same picture over a single primitive | **Holds directly.** The parity list (`on_screen: false`: shadows with no path, arms in list order, no pop-ups or Zzz) gives a tree with catsnap's semantics. 557/557 pass @240, worst block 5.5 (average 4.1), mean ≤ 0.001, identical pixels 99.9 % (minimum 98.3 %) (m). Against tiny-skia's parity raster: 8/8 pass, worst 11.5–17.3 (m) | 1. CA parity: catav-snap writes op streams; a Swift `render(in:)` tool draws them; catav-snap compares (prototyped). 2. Golden hashes of op streams per scenario. 3. Executor unit tests (op → layer property). 4. `make energy` |
| (c) | Content is rasterized at contents scale and resampled by the GPU under breathing and head motion (34 leaves a frame, m), so edges soften. Masks and shadows come from bitmaps | Does not hold exactly: `render(in:)` interpolates the contents bitmaps. Not measured; expected worse than (a) (e) | None exact |

**`render(in:)` on on-screen trees, for (b).**
- **What it misses:** `render(in:)` ignores `shadowPath` (ground shadows, key glows, the bubble's shadow). Those need an on-screen check.
- **What doesn't apply:** `zPosition`. (b) never uses it, because the on-screen list already sorts the arms (`cat_renderer.rs:1241-1247`).
- **What it does show:** pop-ups and Zzz are per-frame nodes, so `render(in:)` shows them, and they can be compared with tiny-skia's `on_screen: true` raster outside the shadows.

**Where (b)'s executor lives.** objc2 is not in the offline registry, so its size wasn't measured.

| | Swift executor (op stream over the C ABI) | Rust executor (`objc2`, `objc2-quartz-core`, `objc2-core-graphics`, `objc2-foundation`) |
|---|---|---|
| Dependencies | None new | Not in `~/.cargo/registry` (it holds only tiny-skia's tree). Licenses as recalled, to confirm with `cargo deny`: objc2 MIT; framework crates Zlib OR Apache-2.0 OR MIT |
| Size | About 250 lines of Swift (the prototype executor is about 110) | Estimated +0.1–0.3 MB with feature-gated bindings (e) |
| Unsafe | None in Rust beyond one `(ptr, len)` export | `unsafe` message sends and CF/CG calls throughout |
| Threading | Natively main thread: the display link, then step, ops and apply in one transaction | Needs a `MainThreadMarker` and Rust-side `CATransaction` |
| Testability | XCTest or an app debug flag, plus the parity pipeline above | `cargo test` could `render(in:)` in-process, which survives the Swift cleanup |
| Spec fit | "A small hand-written C ABI … Swift wraps it in one file" (`spec:88-97`) | Apple code moves into Rust (allowed outside `catav-core`, `spec:70`) |
| CPU | Measured on an idle frame: apply 121 µs + commit 108–117 µs (wall), all of it Core Animation | The same Core Animation calls |

**Identity (how a layer backend keys).**
- **The key:** the walk is parallel over (the previous list, a mirror of handles, the new list). A child's key is `(NodeId, occurrence among earlier siblings with that id)` within its parent. A mask's list is keyed apart from the children.
- **Why it holds where ids repeat:**
  - wrappers that share their child's id sit one level deeper;
  - repeats under one parent differ by occurrence.

  This covers `into_group`, `Union::node`, `rimFill`, `bulbBody#ix` and `garlandShadow` (handoff `:38`). It is the raster cache's `(path hash, occurrence)` (`raster/cache.rs:157-162`), scoped per parent, so no global hashing is needed.
- **Handles:** u32 handles issued by Rust; Swift maps handle → `CALayer`.
- **Shortcuts and kind changes:** an equal subtree is skipped whole (`oc == nc`), which is the `is_static` contract (`display_list.rs:43-57`). A change of kind is a remove plus a create: `Solid` ↔ `Linear` is a `CAShapeLayer` ↔ `CAGradientLayer`.

## 5. Recommendation: (b), the minimal design

**Files:**
- **`rust/catav-draw/src/layer_ops.rs`** (new, pure Rust, no Apple types): `LayerDiff { mirror, previous: DisplayList, next_handle }` and `fn ops(&mut self, list: &DisplayList, out: &mut Vec<u8>)`. This is `record.rs`'s `create`, `sync`, `sync_list` and `props`, about 400 lines.
- **`rust/catav-ffi`:** `catav_layer_ops(cat, opts) -> CatavBytes { ptr, len }`, valid until the next call, plus `catav_layer_resync(cat)`, which re-creates everything (a new executor, the window moving between displays). Build it at opt-level 3 (handoff carry).
- **`Catav/Render/LayerExecutor.swift`:** decodes the stream and applies it to the layers under a canvas layer, as in `probe.swift`'s `Exec`. It also:
  - caches `CGColor`s;
  - sets `contentsScale = backing × k` on every layer and mask, and again on layout and backing changes, as `LayerKit.setContentsScale` does;
  - skips the transaction when the frame has no ops.
- **`RustCatView`:** the display link, then `catav_step`, `catav_layer_ops` and `apply` in one `CATransaction` with `setDisableActions(true)`.

**The op set** (13 ops, all exercised by the prototype). Each starts with a byte for the op and a u32 handle, little-endian:

| Op | Payload |
|---|---|
| `Create` | kind: group, shape, gradient or text |
| `Remove` | |
| `Children` | handles, sent only when the keys changed |
| `Mask` | the container's handle, or 0 |
| `Transform` | 6 × f32, the affine `a b c d tx ty` |
| `Opacity` | f32 |
| `Path` | segments |
| `Fill` | a color, or none |
| `Stroke` | width, color, dash; or none |
| `Gradient` | start, end, stops, frame |
| `Shadow` | color, opacity, radius, offset, `shadowPath?`; or none |
| `Text` | string, font, size, weight, color, frame, align, upright |
| `EndFrame` | |

Two more are optional:
- `Animate` (below);
- a version byte at the stream's start.

**`animations.rs` on the Mac:**
- **Pop-ups (`PopupTrack`, `:227`) and release fades (`ReleaseFades`, `:542`) stay per-frame tracks.** Their nodes go through the diff like any other, at about 4 ops a frame while typing (m, already in typing's 34.5).
- **The Zzz (`ZzzTrack`, `:439`) is the one exception.**
  - It is drawn at the sleeping rate of 8–12 fps, while today Core Animation animates it at the display's rate. So per-frame Zzz would visibly step, by up to about 3.6 px (e).
  - Either add `Animate(handle, keyframes, easeOut, duration)` from `zzz_pose`'s constants when a Z spawns, or accept the stepping after an eye check.

**What the Mac keeps of tiny-skia:**
- `Path` and the path builders, which make the geometry.
- `MacFonts::line_width`, only to size the bubbles (`animations.rs:132-154`); it costs about 12.8 MB of heap (render-cost).
- **Not used:** `raster::render`, `Cache` and glyph outlines are never called from `catav-ffi`, so LTO should drop them (e). That also frees about 10 MB per view.
- **Still used elsewhere:** the tiny-skia raster stays for catav-snap (parity, regression hashes) and for Windows and Linux.

**Privacy.**
- `Text` ops carry pop-up text: give the op types `Debug` redaction, and the Swift side never logs.
- On pause, call `clear_popups()` and then run one diff and apply, so the bubble layers and their strings go. While paused, no frame would remove them.

**Risks and how to de-risk them early.** The first task of phase 3 is a spike: `layer_ops.rs`, the minimal FFI and the Swift executor behind a debug flag, with the Swift `CatView` still the default.

| Risk | Evidence | De-risk |
|---|---|---|
| The real app's CPU differs from the probe: no sensors, Rust not linked, ±0.5 pp noise | §4 is a probe | **Spike gate:** `make energy` with Rust linked: idle ≤ 2.5, asleep ≤ 1.3, idle-christmas ≤ 2.7, typing < 5 by hand |
| New Year's Rust build of 138–159 µs and 165 ops a frame | About equal to today (2.8–4.0 against 2.87) | Render-cost's carried build items (prop clones, `MutablePath` rebuilds); diff without cloning the list |
| On-screen semantics that parity can't see: `shadowPath`, wrapper group opacity, mask `contentsScale`, text placement | §4 | Before the Swift cleanup, render Swift `CatView`'s tree and the backend's at the same poses through `CARenderer`, and compare (proposed, untested); then a by-eye review |
| Zzz stepping at 10 fps | §5 | Decide in the spike: `Animate` op or accept |
| Layer churn: a blink re-creates 28 nodes, pop-ups come and go | 0.3–0.8 nodes a frame on average (m) | Pool removed subtrees by key only if a profile shows it |
| The Swift references go with the cleanup | | Archive `build/parity/swift`, or check the CA tree against tiny-skia's parity raster (it passes, worst 17.3, m) |
| Op stream bugs (handles, ordering) | | Golden op-stream hashes, and the CA parity pass over every scenario and preview at 140 and 240 (expect worst ≤ about 6) |

**Not covered here:**
- the 140 pt frames, the 14 gallery themes and the previews in the CA parity run;
- WindowServer CPU;
- the probe on other Macs.
