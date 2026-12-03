# What a frame of the Rust renderer costs

Written 2026-12-03 for phase 2's Task 10, on an Apple M4 Pro. Phase 3 weighs these numbers
against the energy gate (spec §4: idle 2.0 %, asleep 0.8 %, idle with Christmas 2.2 % of one core,
each + 0.5 pp, app CPU at the Large size) and its fallback, a Core Animation backend on the Mac.

**Headline:** the renderer went from 34 ms to 1.45 ms per idle frame at 240 pt, but it misses
both targets.

| | Target | Now (app config) | Missed by |
|---|---|---|---|
| idle, 240 pt | ≤ 350 µs | 1446 µs | 4.1× |
| typing, 240 pt | ≤ 600 µs | 1860 µs | 3.1× |

At the app's own frame rates, rendering alone takes:

| Mode | Frame rate | Rust render | Gate (whole app) |
|---|---|---|---|
| idle | 30 fps | 4.3 % | 2.5 % |
| asleep | 10 fps | 1.5 % | 1.3 % |
| idle with Christmas | 30 fps | 7.6 % | 2.7 % |
| typing (8 keys/s) | 60 fps | 11.2 % | under 5 % (the spec's hand check) |

The section [What's left](#whats-left) has the remaining gap and the next levers.

## How it's measured

Run `make draw-bench`, which runs `rust/catav-draw/benches/render.rs`. That's a release test
binary gated by `CATAV_BENCH=1`, as phase 1's scale benchmark is.

**What a frame costs:** building the display list (`Renderer::apply` and `display_list`) plus
rasterizing it into a reused, cleared 2× buffer (`raster::render`). The cat's own stepping
(`CatSession`) isn't timed.

**Setup:**

- Each scene runs 600 frames at 240 pt, scale 2 (480 × 412 px).
- idle and typing also run at 140 pt (280 × 240 px).
- Each scene runs in two configurations:
  - **app:** `RenderOptions { on_screen: true, text: true }` with `MacFonts`, the live app. It's the headline.
  - **parity:** `on_screen: false`, `render(in:)` as catsnap draws it.
- The result is the best of 3 runs.

**Scenes:**

- **idle:** the default cat from the clock's start, 30 fps.
- **typing:** a key every 0.125 s (8 keys/s, each held 0.07 s), 60 fps, pop-ups on.
- **asleep:** 150 s skipped (the cat naps at 120 s), then 30 fps.
- **christmas:** Christmas always on: the hat, falling and settled snow, 30 fps.
- **newYear:** New Year always on, Dec 31 from 23:59:58: the countdown, the finale and confetti.
  It's run with the garland chasing, fading slowly and in waves, Swift's three busiest modes.

**What each line prints:**

- the mean µs per frame, split into build and raster;
- the CPU share of one core at 30 and 60 fps;
- a hash of every frame's pixels: equal hashes mean identical frames;
- what the cat was doing at the first and the last frame.

**Knobs:**

- `CATAV_BENCH_FRAMES` (default 600);
- `CATAV_BENCH_RUNS` (default 3);
- `CATAV_BENCH_ONLY`, a comma-separated list of scene-name prefixes.

## Where the time went (BASE, `1a4817d`)

Idle at 240 pt in the app configuration, broken down by timers inside the rasterizer. The
build was 30 µs of 34 ms.

| Cost | ms/frame | Why |
|---|---|---|
| Masked layers composited | 12.0 | 9 canvas-sized layers a frame. Each went through tiny-skia's high-precision pattern pipeline (`draw_pixmap`) over all 198 K pixels, ~6.7 ns/px. |
| Gradient fills | 7.1 | The rim light and the arm fills are canvas-sized gradients under masks. The volumes add 2 more gradients. All are shaded over the whole rectangle. |
| `apply_mask` | 5.2 | The same 9 layers, whole. |
| Thin strokes ≤ 1 px | 4.2 | 64 a frame, mostly the keycaps' 0.35-unit edges. Each piece allocated a mask; each pixel looked up end pixels by linear scan. |
| Strokes of 1–2 px | 1.5 | The key shades and the keyboard's outline, measured on a 16 × 16 grid over the whole keyboard. |
| Ground shadows (app only) | 1.5 | Two blurs of up to 31 taps. The column pass walked down columns. |
| Solid fills, wide strokes | 1.6 | 95 fills and 13 strokes. |
| Layer clears, `Mask::from_pixmap` | 1.4 | |
| Text | 0.56 | 63 key labels, each laid out and outlined every frame. |

Under all of that, the workspace's release profile was `opt-level = "s"`. Building tiny-skia and
catav-draw for size more than doubled every one of these costs.

## What was done

Each step was measured with 150-frame runs. The table gives µs per frame, app configuration
unless marked.

| Step | idle 240 | idle 240 parity | typing 240 | idle 140 | typing 140 | asleep 240 | christmas 240 | newYear-waves 240 |
|---|---|---|---|---|---|---|---|---|
| BASE | 35098 | 33646 | 35152 | 14653 | 14634 | 30864 | 60812 | 144042 |
| 1. opt-level 3 | 15851 | 14707 | 15793 | 7044 | 7200 | 13819 | 26232 | 65713 |
| 2. offscreen regions | 6313 | 5252 | 6412 | 3711 | 3893 | 6153 | 8011 | 14848 |
| 3. thin-stroke buffers | 5743 | 4691 | 5820 | 3326 | 3513 | 5549 | 6643 | 13223 |
| 4. blur along rows | 5398 | 4859 | 5295 | 3207 | 3399 | 5103 | 6223 | 12680 |
| 5a. cache: parts already marked static | 4450 | 4335 | 4631 | 2926 | 3108 | 4407 | 5480 | 11992 |
| 5b. … each key a static subtree | 1746 | 1536 | 1914 | 994 | 1227 | 1620 | 2676 | 9182 |
| 5c. … the rim gradient, one keyboard-body bitmap | 1620 | 1399 | 1754 | 938 | 1155 | 1461 | 2500 | 8965 |
| 5d. … the garland's still parts, fades factored out | 1639 | 1445 | 1816 | 968 | 1191 | 1515 | 2615 | 4219 |

The rows from 5c to 5d differ by only a few percent; that's run-to-run noise. 5d changes only the
New Year scenes; the other hashes are unchanged.

### Checking that nothing changed

Steps 1–4 change no pixel. Before any change, `catav-snap` rendered every scene into
`build/parity-base/`: 1061 scenes at 140 pt and 1061 at 240 pt, plus idle under the 14 gallery
themes at both sizes. That's 2458 PNGs and their text sidecars.

After each of steps 1–4, both checks passed:

- every file re-rendered is byte-identical to BASE;
- all 18 draw-bench hashes match the previous step's. The bench draws the app configuration
  (`on_screen: true`), which catav-snap never draws.

### 1. The rasterizer's crates at opt-level 3

`[profile.release.package.*]` in `rust/Cargo.toml` builds catav-draw, tiny-skia and
tiny-skia-path at `opt-level = 3`. The rest of the workspace stays at `"s"`.

Rust doesn't contract or reorder floating-point arithmetic at any opt-level, so the pixels are
the same.

Phase 3 should give `catav-ffi` (the library the app links) the same setting. Under fat LTO the
final crate's level drives the last optimization passes. The benchmark's final crate is
catav-draw's test target, already at 3.

### 2. Offscreen layers work on just the region that shows

A masked or translucent group still draws into a layer with the target's size and origin, so
every primitive is rasterized exactly as before: same transforms, same clipping. Now only one
region of it is worked on: what its content and mask reach, within what the parent reads. That
region alone is cleared, masked and composited.

**`raster/composite.rs`.** It reproduces tiny-skia's arithmetic bit for bit:

- `apply_mask`'s low-precision `DestinationIn`: `(c·m + 255) >> 8`.
- `draw_pixmap`'s high-precision source-over:
  - each channel is read as `c·(1/255)`, then scaled by the opacity;
  - the blend is `d·(1−sa) + s`;
  - the result is stored as `v·255`, rounded half to even (`vcvtnq`).

It skips clear pixels. Its tests hold it to tiny-skia itself over every premultiplied source
value against every backdrop value, at three opacities, and over random layers with masks and
offsets.

**Canvas-sized rectangles.** A rectangle reaching past the region (a canvas-sized gradient under
a mask) is filled only where it is read. The clipped edges fall on whole pixels, and edges inside
the region are the rectangle's own, so every pixel there is covered exactly as before.

Shadows composite through the same code.

### 3. Thin strokes reuse their buffers and visit only what they cover

The stroke code moved, unchanged, to `raster/stroke.rs`.

`fill_fine` now keeps three buffers in the Cache:

- its coverage buffer, zero between calls except for the pixels a call touched;
- the bytes of each piece's fine mask;
- an end-pixel map, replacing a linear scan.

It paints the touched pixels alone, with the arithmetic of `draw_pixmap`. Scattered paths, such
as the far snowflakes, no longer cost their bounding box.

### 4. The shadow blur runs along rows

Each sum takes its taps in the same order, from the first tap that lands in the region to the
last. The column pass adds whole rows of the row pass, so it vectorizes.

### 5. The static-subtree cache

The cache is in `raster/cache.rs`, and the rasterizer uses it through `Raster::cached` and
`Raster::alone`. A static subtree (`Node::Group { is_static: true, .. }`) is drawn once:

- on its own,
- into a clear layer with the size and origin of the layer it belongs to,
- under its device transform.

Then the pixels it covers are kept. While the subtree stays the same, later frames composite that
bitmap instead of drawing it.

**Key.** A bitmap is looked up by `(identity, occurrence)`:

- **Identity:** a hash of the static group's `NodeId` and the ids of every group above it. Ids
  are not unique on their own: `into_group` wrappers share their child's id, `Union::node`
  shares the union's id, `volume_layer`'s mask shares its gradient's id, and popcorn's held
  kernel #7 shares the stage's kernel #7. The rest of the path tells most of these apart.
- **Occurrence:** which time this identity came up in the frame. It tells apart the repeats
  that share a parent.

A bitmap is reused only if it was drawn under the same device transform, into a layer of the
same size, and from an equal subtree (`Node: PartialEq`).

**Why it can't be stale.** The subtree is compared whole, so everything ruling 3 lists is part of
the key:

- the theme and night's palette (every color);
- `RenderOptions` (shadow paths with `on_screen`, label runs with `text`);
- the geometry (every path);
- things the ruling didn't list, such as the backlight's legend color, lit and pressed keys, and
  release fades.

A frame drawn with other `Fonts` drops every bitmap.

**When bitmaps are dropped.** A bitmap no frame used is dropped when that frame ends. So a theme
change, a geometry change, a resize or a prop that left frees its bitmaps at once. No explicit
theme or geometry hook is needed.

**Fades.** A static group without a shadow is kept at full opacity and composited at its own
opacity. That is exactly what an offscreen group does, and it is a rounding away from what a
single primitive does. Fading bulbs and garland presence therefore don't redraw. A shadowed group
keeps its opacity in the key, because `render(in:)` applies it to the shadow and the content
separately.

**What is static:**

| Part | How it's grouped | Already marked before this task? |
|---|---|---|
| Ground shadows | `shadowGroup` | Yes |
| The keyboard body | `keyboardBody` (lip, body, highlight and strip, now one bitmap) | Yes |
| Key shades | `keyShades` | Yes |
| Each key's cap and label | `keyCap#i` (a key redraws when pressed, lit, fading or recolored) | No |
| The rim light's canvas gradient | `rimFill`: it lies still while its mask follows the cat | No |
| The garland's shadow and strand | Wire, twist and sockets; the strand is one bitmap | No |
| Each garland bulb | Its glow, glass, dimmer and core | No |

The rule for marking: only parts whose device transform holds still. A hat or scarf that rides on
the breathing head would redraw every frame and only add the cost of the bitmap.

**Test.** `static_subtrees_are_drawn_once` draws ten frames of the idle cat. The keyboard body
and the ground shadows are rasterized once (`Cache::static_draws`), and the last frame equals a
frame drawn afresh. `a_changed_static_subtree_is_drawn_again` covers a theme change.

**Cost.** Bitmaps take about 2–3 MB at 240 pt; the largest is the rim gradient at 0.8 MB.

The renderer's complete memory at 240 pt, scale 2 (derived from the code and the sizes above, not measured except where said):

- the static bitmaps: about 2–3 MB (measured);
- up to 8 spare layers kept for reuse (`Cache`'s `SPARE`), each target-sized, 480 × 412 × 4 B = 0.79 MB: up to about 6.3 MB (estimated);
- `FineScratch`, the thin-stroke buffers kept between frames: about 1 MB (estimated);
- MacFonts' font data on the heap: about 12.8 MB (estimated; it is shared by every view in the process).

That is roughly 10 MB per view plus the fonts' 12.8 MB once.

**Parity.** The cache changes rounding only. Against BASE, no 2×2 block moved by more than 2/255
in any frame, and no frame's mean moved by more than 0.034/255.

`make snap-parity` gives exactly the same counts as BASE:

- 140 pt: 1053 of 1061 pass. The 8 failures are the same paper-clip-at-rest frames, still at
  33.00 / 32.75.
- 240 pt: 1061 of 1061 pass.

Worst-block shifts against the Swift references:

- 140 pt: 5 frames rose by 0.25, at most to 25.25: `newYearGarland-08`, `newYearGarlandWarm-08`,
  `preview-newYear.garland-06`, `preview-newYear.midnight-03` and `preview-newYear.fireworks-10`.
- 240 pt: 4 frames fell by 0.50, from 28.25 to 27.75: `newYearGarland-01`, `-02`, `-03` and
  `-06`.

No frame's mean against the Swift references moved by more than 0.013/255.

### Measured and not done

- **Glyph outlines:** at BASE, text was 0.56 ms per idle frame. Once the keys are static, labels
  are drawn only when a key changes: 1 µs per idle frame and about 6 µs while typing.
  - A per-glyph outline cache would save nothing measurable.
  - It would also keep a record of which characters the pop-ups showed after their text is gone.
- **Display-list build:** 21 µs per idle frame and 146 µs in New Year, against 4.5 ms of
  rasterizing. The carried items are part of that 146 µs:
  - per-frame clones of prop outputs (`PropDrawings::nodes`);
  - `MutablePath` → `Path` rebuilds (the garland's 240 bulb shapes);
  - HeadphonesDrawing's layer `Vec`.

  They're left for when the raster cost no longer dwarfs them. **Done in phase 3a's Task 11b**,
  where the Mac's core work is the whole frame: the list's parts are shared between frames, the
  garland's paths are built once and the drawings keep their layers (`2026-12-03-mac-energy.md`,
  its last section).
- **An integer composite for static bitmaps:** within a level of tiny-skia. The difference was
  inside run-to-run noise, so it was dropped.

## Final numbers

600 frames, best of 3. CPU is the share of one core spent rendering.

| Scene | Size | app µs/frame | CPU at 30 fps | CPU at 60 fps | parity µs/frame | Target |
|---|---|---|---|---|---|---|
| idle | 240 | **1446** | 4.3 % | 8.7 % | 1400 | ≤ 350, missed |
| typing (8 keys/s) | 240 | **1860** | 5.6 % | 11.2 % | 1628 | ≤ 600, missed |
| idle | 140 | 934 | 2.8 % | 5.6 % | 919 | |
| typing | 140 | 1237 | 3.7 % | 7.4 % | 1109 | |
| asleep | 240 | 1464 | 4.4 % | 8.8 % | 1402 | |
| christmas | 240 | 2543 | 7.6 % | 15.3 % | 2505 | |
| newYear, chase | 240 | 4632 | 13.9 % | 27.8 % | 4656 | |
| newYear, slow fade | 240 | 4637 | 13.9 % | 27.8 % | 4609 | |
| newYear, waves (busiest) | 240 | 4666 | 14.0 % | 28.0 % | 4582 | |

Against BASE, the speed-ups are:

- idle: 23.5× (34.0 ms → 1.45 ms);
- typing: 18.7×;
- Christmas: 23.6×;
- New Year waves: 31×.

The display-list build is 20–25 µs per frame, and 146 µs in New Year.

## What's left

**The remaining idle frame.** Here is idle at 240 pt in the app configuration (1.45–1.5 ms).
Almost all of it is the cat. The cat breathes, so its device transforms change every frame:

| Cost | µs/frame |
|---|---|
| Wide strokes: the rim light's mask (tail, body, ears and head at 6.2 px, ~300 µs), whiskers, chin, lids, mouth, arm edges | 414 |
| Solid fills: body, head, ears, eyes, mouth, legs (28) | 288 |
| Gradient fills: body and head volumes (~130 each), the arm fills | 276 |
| Static bitmaps composited: keyboard, keys, ground shadows, rim gradient (211 K px) | 253 |
| Masked layers composited: rim, volumes, eyes, arms (134 K px) | 138 |
| Stroke outlines, toes and other fine strokes | 70 |
| Clearing the target, building the list | ~45 |

**Why it misses.** What remains is tiny-skia rasterizing the cat's own primitives exactly as the
parity metric pins them, every frame. Nothing exact is left that is large. Typing adds the
pressed and fading keys redrawn (about 2 a frame) and the pop-up bubbles.

**Next levers, for phase 3 to decide:**

1. **Dirty rects.** Keep the last frame and redraw only where something changed. In idle that
   saves the static composites and the clear, about 0.25 ms (to ~1.2 ms). The cat itself moves
   every frame, so it still redraws. This alone doesn't reach the gate.
2. **Core Animation backend on the Mac, per spec §4's fallback.** The same display list drives
   `CALayer`s, and the GPU composites the per-frame transform changes, as today's Swift renderer
   does at 2.0 % idle. This is the lever that closes the Mac's gap. Windows and Linux would keep
   tiny-skia.
3. **Inexact speed-ups.** These change pixels beyond rounding, so each needs a fresh parity run
   and possibly a ruling:
   - a coarser stroke outline for wide strokes (the rim mask);
   - fewer Generic-RGB gradient pieces (`GRADIENT_PIECES`);
   - bilinear reuse of the body's and head's bitmaps under sub-pixel motion.
4. **Frame-rate policy (a product call).** Idle at 20 fps instead of 30 costs a third less.
