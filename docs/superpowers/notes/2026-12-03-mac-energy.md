# The Mac cat's energy and memory on the Rust core (spike, 2026-12-03)

**Task 11b's measurement, after the core's per-frame work was cut, is the last section; Task 11's, which found the gap, is the one before it.** What follows first is Task 4's spike.

Phase 3a, Task 4's spike gate: the Rust core's `CatView` (`MacShell/View/CatView.swift`: `catav_step`, `catav_layer_ops` and the Core Animation `LayerExecutor`) measured by `make energy`, then today's Swift `CatView` (CatKit) right after, on the same machine in the same conditions.

**Verdict: the gate holds.** Every Rust figure is within it in both rounds. Rust costs about 0.1–0.4 pp more app CPU than Swift in these runs. The machine was loaded by other processes during the runs (see Conditions); Task 11 measures again on a quiet machine.

**Memory, after the fonts fix:** Rust 22.0 MB, Swift 22.2 MB. Before it, Rust was 34.7 MB (see Memory).

| Preset | Gate | Rust, round 1 | Rust, round 2 | Swift, round 1 | Swift, round 2 |
|---|---|---|---|---|---|
| idle | ≤ 2.5 | **1.92** | **1.93** | 1.57 | 1.68 |
| asleep | ≤ 1.3 | **0.73** | **0.80** | 0.61 | 0.71 |
| idle-christmas | ≤ 2.7 | **2.39** | **2.01** | 2.01 | 1.71 |

App CPU is given as % of one core, from `getrusage` over 30 s after a 10 s warm-up (`Catav/Debug/EnergyMeter.swift`).

- **Swift, earlier:** the backend study's figures on this machine were idle 1.71–2.06, asleep 0.78–0.88 and Christmas 2.18–2.25 (`2026-12-03-mac-backend-study.md:149`). Today's Swift figures are at or below that range.
- **Rust minus Swift:**
  - idle +0.35 and +0.25 pp;
  - asleep +0.12 and +0.09 pp;
  - idle-christmas +0.38 and +0.30 pp.

  The study estimated the Rust core's own work at about 0.04–0.3 pp in these scenes, before the executor's savings. The measured gap is a little above that, and within the study's ±0.5 pp run-to-run spread.

## The runs

The two commands were run back to back (12:03–12:11 CET), each a Release build then 3 presets × 2 rounds of 40 s:

```
make energy BACKEND=rust PRESETS="idle asleep idle-christmas"
make energy PRESETS="idle asleep idle-christmas"
```

Raw output (`build/energy-rust.log` and `build/energy-swift.log`, gitignored):

```
Backend: rust
ENERGY idle catav 1.92% windowserver 34.13%
ENERGY asleep catav 0.73% windowserver 16.00%
ENERGY idle-christmas catav 2.39% windowserver 51.52%
ENERGY idle catav 1.93% windowserver 48.00%
ENERGY asleep catav 0.80% windowserver 26.99%
ENERGY idle-christmas catav 2.01% windowserver 22.51%
Backend: swift
ENERGY idle catav 1.57% windowserver 39.46%
ENERGY asleep catav 0.61% windowserver 47.08%
ENERGY idle-christmas catav 2.01% windowserver 47.52%
ENERGY idle catav 1.68% windowserver 47.74%
ENERGY asleep catav 0.71% windowserver 47.49%
ENERGY idle-christmas catav 1.71% windowserver 38.57%
```

- **How each backend runs:**
  - `BACKEND=rust` passes `-CatavBackend rust`, so `Catav/Debug/RustEnergyProbe.swift` runs. It uses `EnergyProbe`'s presets on the Rust `CatView`, in the same `CatPanel` at Large (240 × 206 pt, bottom-left), Ink, ANSI, pointer tracking off, with Dec 28 noon sent as `LocalTime`.
  - Each preset's options are set by their settings keys: `christmas`, `christmas.when` = 2, `newYear`, `newYear.when` = 2, `newYear.lightMode` = 5, `keyboardBacklight.mode` = 1 (2 for backlight), `keyboardBacklight.brightness` = 1, and `sleep.fallAsleepAfter` = 3 for `asleep`.
  - The probe exits rather than measure if the core refuses the config.
  - Both probes share `EnergyMeter`, so the warm-up, the window and the printed line are identical.
- **The app:** the Release `Catav.app` links CatKit, MacShell and `libcatav_ffi.a` (release profile, `catav-ffi` and `catav-draw` at opt-level 3). It is 7.9 MB, and its binary is 7.2 MB.
- **Visual check:** before the runs, a screen capture of each probe (`idle-christmas`) showed the same cat: Santa hat, snow, keyboard and labels. The captures were deleted, because they showed the rest of the screen.

**Conditions.** The machine was **not quiet**. Another session's jobs kept six or more `python3.14` processes at 63–74 % each throughout: about 4–5 of 12 cores, per `top` before, between and after the runs (`build/energy-load-*.txt`, gitignored). A virtual machine (`com.apple.Virtualization`, up to 84 %) also ran before the runs. The person's installed Catav, Chrome and Telegram were open as well.
- Both backends ran under the same load, back to back, so the comparison between them is fair.
- The absolute figures may be a little high: the study measured on a quieter Mac.
- The display was awake (`caffeinate -d`; `displaysleep 0`), on AC power.
- The **WindowServer** column moved between 16 % and 52 % with the other apps' drawing, so it says nothing about either backend here.
- **Task 11 measures again on a quiet machine.** These figures are the spike's; that is the phase's measurement.

**Machine.**
- Apple M4 Pro (12 cores), 24 GB, built-in Liquid Retina XDR at 2× (3024 × 1964);
- macOS 27.0.1 (26A434), Xcode 27.2 (27B52), Swift 6.4.2, Rust 1.92.0.

## Memory

This is the physical footprint of the `idle` probe after the warm-up (15 s and 30 s in), each backend measured alone. It was measured twice: right after the energy runs, and again after `MacFonts` changed from reading the font files onto the heap to mapping them.

| Backend | When | `footprint` (15 s / 30 s) | `vmmap --summary` physical footprint (peak) |
|---|---|---|---|
| Swift (CatKit) | first | 22 MB / 22 MB | 22.2 MB (22.3 MB) |
| Rust core, fonts on the heap | first | 35 MB / 35 MB | 34.7 MB (35.0 MB) |
| Swift (CatKit) | after the fix | 22 MB / 22 MB | 22.2 MB (22.6 MB) |
| Rust core, **fonts mapped** | after the fix | 22 MB / 22 MB | **22.0 MB (22.7 MB)** |

### First measurement: fonts on the heap

**Rust was 12.5 MB over Swift, and `MacFonts` accounted for all of it.** The Rust side reads three font files into the heap to size the pop-up bubbles (`catav_draw::fonts::MacFonts::load`, once per process):
- `SFNS.ttf`, 7.87 MB: `vmmap` shows it as a 7712 K "Malloc Large" region;
- `LucidaGrande.ttc`, 3.18 MB: a 3152 K "Malloc Large" region;
- `SFNSRounded.ttf`, 1.77 MB, within "Malloc Small", which is 15 MB against Swift's 13 MB.

Together that is 12.8 MB (12.5 MiB) of dirty heap. Every other category is within a few hundred KB of Swift's, CoreAnimation's 1088 KB included. CoreText maps the same files clean and shared, so they don't count in Swift's footprint.

This is informational (there is no memory gate). It was more than the 10 MB the plan asks to report as a concern, so it was reported, and the controller ruled to map the files.

### After the fix: fonts mapped

**The change:** `MacFonts` (`rust/catav-draw/src/fonts.rs`) holds read-only `memmap2::Mmap`s of the three files instead of `std::fs::read`'s `Vec<u8>`s. `memmap2` is 0.9.12, MIT OR Apache-2.0, with `libc` 0.2.191 (MIT OR Apache-2.0) under it; it is catav-draw's only new dependency. `MacFonts::load()` is unchanged: `None` without SF or SF Rounded, and Lucida optional. `ttf-parser` borrows the maps' bytes.

**The result: Rust is 0.2 MB under Swift.**
- The fonts are now clean, file-backed pages that are read on demand, so they don't count in the footprint. `vmmap` lists every mapping of `SFNS.ttf`, `SFNSRounded.ttf` and `LucidaGrande.ttc` as a "mapped file" region with no dirty pages and at most 1.3 MB resident. CoreText maps SF and Lucida too, so those two appear twice.
- The two "Malloc Large" regions are gone.
- `footprint`'s clean "mapped file" category is 13 MB for Rust against Swift's 9.8 MB, outside the footprint.
- Glyph outlines are unchanged: `make snap-parity` passes with the same summary, and its per-frame `compare-140.txt` and `compare-240.txt` are byte-identical to the run before the change.

The commands (a scratch script in `/tmp`, not kept): launch `Catav -CatavEnergyProbe idle [-CatavBackend rust]`, wait 15 s, run `footprint -p <pid>`, `vmmap --summary <pid>` and `vmmap <pid>`, then run `footprint` again at 30 s.

## Task 11: the app on the Rust core, side by side with Swift (2026-12-03, 15:48–16:25 CET)

The `Catav` target now runs on `MacShell` only. `make energy` measures the Rust core: `Catav/Debug/EnergyProbe.swift` is the one probe (the `-CatavBackend` flag and `make energy BACKEND=` are gone), with a new `typing` preset. Swift is `main`'s Release app (CatKit, 1.0.0's code), built outside this checkout in `/tmp`, measured on the same machine in the same session, interleaved preset by preset with Rust.

**Verdict: the energy gate does not hold in these runs.** Asleep holds. Idle and idle-christmas are at the gate, each within it in one run of five and over it in the others (idle by 0.01–0.13 pp, Christmas by 0.08–0.47 pp, one Christmas outlier at 4.33). Typing misses in every run, 6.8–7.3 against "under 5"; Swift misses it too at this preset, 5.7–6.0. The machine was busy (see Conditions): Swift's idle is 0.2–0.6 pp over the spike's figures above, so the absolute figures are high for both. **Rust minus Swift, run against run:** idle +0.24 to +0.61 pp, asleep −0.01 to +0.16, idle-christmas +0.54 to +0.70, typing +0.80 to +1.51, and the ungated New Year waves +3.3. That is more than the spike's +0.1–0.4 pp.

**Memory:** Rust 22.1–22.5 MB, Swift 21.6–22.2 MB. **Size:** the Release app grows by 996 KB (0.97 MiB), within the 3 MB budget.

### Side by side

App CPU is % of one core, from `getrusage` over 30 s after a 10 s warm-up (`EnergyMeter`); WindowServer is the probe's own figure over the same 30 s. "Round 1" and "round 2" ran each preset Rust then Swift, in the order idle, asleep, idle-christmas, typing. The "re-run" is the presets that missed, run once more the same way. The ungated presets ran once each, the same way, after `make energy`.

| Figure | Rust | Swift | Rust − Swift | Gate (Rust) | WindowServer, Rust / Swift |
|---|---|---|---|---|---|
| idle, round 1 | 2.34 | 1.76 | +0.58 | ≤ 2.5 ✓ | 32.6 / 28.6 |
| idle, round 2 | 2.63 | 2.02 | +0.61 | ≤ 2.5 ✗ | 48.0 / 48.0 |
| idle, re-run | 2.51 | 2.27 | +0.24 | ≤ 2.5 ✗ | 50.0 / 48.3 |
| asleep, round 1 | 1.02 | 0.86 | +0.16 | ≤ 1.3 ✓ | 46.6 / 47.9 |
| asleep, round 2 | 0.91 | 0.92 | −0.01 | ≤ 1.3 ✓ | 45.7 / 47.1 |
| idle-christmas, round 1 | 4.33 | 2.09 | +2.24 | ≤ 2.7 ✗ | 35.6 / 40.3 |
| idle-christmas, round 2 | 2.65 | 2.11 | +0.54 | ≤ 2.7 ✓ | 33.5 / 48.5 |
| idle-christmas, re-run | 2.78 | 2.08 | +0.70 | ≤ 2.7 ✗ | 47.5 / 48.6 |
| typing, round 1 | 6.82 | 6.02 | +0.80 | < 5 ✗ | 47.6 / 47.8 |
| typing, round 2 | 7.11 | 5.95 | +1.16 | < 5 ✗ | 47.0 / 47.8 |
| typing, re-run | 7.25 | 5.74 | +1.51 | < 5 ✗ | 47.3 / 49.4 |
| asleep-christmas | 1.38 | 1.08 | +0.30 | none | 49.0 / 50.1 |
| idle-newyear-waves | 5.67 | 2.35 | +3.32 | none | 46.2 / 20.4 |
| idle-backlight | 2.63 | 2.19 | +0.44 | none | 38.0 / 31.4 |
| memory, idle, 15 s / 30 s (`vmmap` physical footprint; peak) | 22.2 / 22.1 MB (22.4) | 21.6 / 21.8 MB (21.9) | +0.6 / +0.3 MB | none (a concern over +10 MB) | |
| memory, typing, 15 s / 30 s | 22.5 / 22.1 MB (22.6) | 22.2 / 21.9 MB (22.5) | +0.3 / +0.2 MB | none | |
| Release `Catav.app`, `du -sk` | 6432 KB | 5436 KB | +996 KB | ≤ 3 MB ✓ | |
| its binary, `stat -f%z Contents/MacOS/Catav` | 5 693 424 B | 4 672 128 B | +1 021 296 B | | |

The WindowServer column moved between 20 % and 51 % with the other apps' drawing, so it says nothing about either app.

**`make energy`** (Rust only, every preset, two rounds, 16:10–16:20):

| Preset | Round 1 | Round 2 | Gate |
|---|---|---|---|
| idle | 2.56 | 2.63 | ≤ 2.5 ✗ |
| idle-christmas | 3.17 | 2.84 | ≤ 2.7 ✗ |
| asleep | 1.08 | 1.03 | ≤ 1.3 ✓ |
| asleep-christmas | 1.44 | 1.33 | none |
| idle-newyear-waves | 5.92 | 5.87 | none |
| idle-backlight | 2.54 | 2.53 | none |
| typing | 6.96 | 7.13 | < 5 ✗ |

### How it was measured

- **The apps.**
  - Rust: this branch's Release `Catav.app` (`make energy`'s build), with MacShell and `libcatav_ffi.a` (release profile).
  - Swift: `main` (91642f8) unpacked with `git archive main` into `/tmp/catav-main`, then `xcodegen` and `xcodebuild -scheme Catav -configuration Release`, signed the same way (`Catav Local Signing`). Its sizes above are of that build as it is.
  - For the energy runs, `main`'s copy got a measurement-only patch, never committed: the same `typing` preset on CatKit's `CatView`, with the same text and pace. It adds `demoKeyInterval` to CatKit's `CatView` (default 0.13–0.24 s, as MacShell's) and sets it and `demoText` in `EnergyProbe` for `typing`, as the Rust probe does. Its binary is 832 B bigger than the unpatched one.
- **The `typing` preset.**
  - Demo typing (`CatView.demoText`) presses a key, then lets it up 0.07 s later. The next press comes 0.13–0.24 s later, about 5.4 keys/s on average; a character without a demo key adds 0.2 s; and the text loops 2.2 s after its last key. The first key is 0.8 s after the text is set.
  - To type at 8 keys/s, `MacShell`'s `CatView` gained `demoKeyInterval` (default 0.13–0.24 s, unchanged for Settings and onboarding). The preset sets it to 1/8 s exactly.
  - Its text is "the quick brown fox jumps over the lazy dog " nine times: 396 characters, each with a demo key. One pass takes 0.8 + 49.5 s, longer than the run's 40 s, so the cat types at a steady 8 keys/s through the warm-up and the measurement and never reaches the loop's pause.
  - Pop-ups are on (the default), so each key also shows its bubble. The rest is as every preset: Large (240 × 206 pt), bottom-left, Ink, ANSI, pointer tracking off, Dec 28 noon.
- **Memory:** each app alone, after the energy runs. Launch the probe (`idle`, then `typing`), run `footprint -p <pid>` and `vmmap --summary <pid>` at 15 s and again at 30 s. `footprint` gave 22 MB for every reading but Rust typing at 15 s (23 MB).
- **Size:** `du -sk` of each Release `Catav.app`, and the size of its main binary.

### Conditions

The machine was **not quiet**. The person was using it: `top` before the runs showed WindowServer at 15–46 %, a virtual machine (`com.apple.Virtualization`) at 3.5–12 %, Telegram at 6.7–7.7 %, Chrome helpers up to 8 %, Docker's backend at 3.8 %, Logitech's plug-in service, and the person's installed Catav at 2–2.6 %. The load averages before each run were:

| Run | Time | Load averages (1, 5, 15 min) |
|---|---|---|
| A/B round 1 | 15:48 | 2.78, 3.90, 3.48 |
| A/B round 2 | 15:53 | 2.31, 3.13, 3.27 |
| re-run | 16:00 | 2.39, 2.51, 2.90 |
| `make energy` | 16:10 (16:20 at the end) | 2.08, 2.29, 2.58 (3.27, 2.50, 2.50) |
| ungated presets | 16:20 | 3.24, 2.52, 2.51 |

The display was awake (`caffeinate -d`; `displaysleep 0`), on AC power, battery at 80 %. The machine is the same as above (M4 Pro, 12 cores). Both apps ran under the same load, interleaved, so the comparison between them is fair; the absolute figures are high for both. Swift's idle here, 1.76–2.27, is above the spike's 1.57–1.68 and the study's 1.71–2.06.

### Where Rust spends more

`sample` of each probe's main thread, 10 s from 12 s in (1 ms samples; time in the display-link callback, `CatView.frameTick`; Swift's is CatKit's):

| Preset | Rust | Swift | Rust's frame, by part |
|---|---|---|---|
| typing | 460 ms | 359 ms | Core Animation commit 168; the executor's property sets 79 and decoding 21; the core's display list 74, diff 45, step 47 (the session 24, the renderer 23); demo typing's `ActivityReport` JSON 8 |
| idle-christmas | 205 ms | 170 ms | commit 54; property sets 24; display list 47; diff 20; step 50 |
| idle-newyear-waves | 488 ms | not sampled | the garland's `PropDrawings::apply` 106; display list 61; diff 41; `setOpacity` 44 (the bulbs); commit about 90 |

Rust's commit costs about what Swift's does (typing: 168 against about 160 over Swift's frames). What Rust adds is the core's own work each frame: drawing, building the display list (`CatRenderer::display_list`) and diffing it, about 1.2 pp of a core with Christmas, 1.9 pp while typing and more with the garland. The study estimated 0.04–0.3 pp for that work (`2026-12-03-mac-backend-study.md:156`). Reducing it (an unchanged subtree's display list reused, fewer nodes diffed) is the lever; it isn't attempted here.

### The commands

```
make energy                                  # Rust, every preset, two rounds (build/t11-energy.log)
/tmp/t11scripts/energy-ab.sh                 # Rust and Swift interleaved: idle, asleep, idle-christmas, typing; two rounds
/tmp/t11scripts/energy-rerun.sh              # the missed presets once more, interleaved
/tmp/t11scripts/memory-ab.sh                 # footprint at 15 s and 30 s, idle and typing, each app alone
```

The scripts were scratch files in `/tmp`, not kept. Each runs `caffeinate -d <app>/Contents/MacOS/Catav -CatavEnergyProbe <preset>` and keeps its `ENERGY` line, with `uptime` and `top -l 2 -s 2 -o cpu -n 8` before each round.

## Task 11b: the core's per-frame work cut, side by side again (2026-12-03, 17:00–18:15 CET)

Task 11's side-by-side put the Rust app over Swift by more than the gate allows: idle +0.24 to
+0.61 pp, idle-christmas +0.54 to +0.70, typing +0.80 to +1.51, New Year waves +3.3 (above).
`sample` showed why: Core Animation's commit cost what Swift's does, but every frame the core
rebuilt the whole display list (about 370 nodes, 976 in New Year), dropped the last one, and the
differ compared the new list with its copy deeply. Swift's renderer sets about 70 properties.

**Verdict: the gate holds.** In the two interleaved rounds Rust minus Swift is −0.06 and +0.06 pp
idle, +0.07 and −0.11 asleep, −0.11 and +0.26 idle-christmas, −0.06 and −0.91 typing, and New
Year waves −0.09 and −0.37 (target ≤ +1.0). Typing is the noisiest preset: three more typing-only
rounds gave −0.06, +0.54 and +0.16, so over its five runs the gap is −0.07 on average, from −0.91
to +0.54. The absolute figures are within the gate's for idle (1.87–1.94 ≤ 2.5), asleep
(0.76–0.83 ≤ 1.3) and idle-christmas (1.88–2.08 ≤ 2.7); typing (4.43–6.39) is over "under 5" in
four of five runs, as Swift's is in all five (5.14–5.85) on this machine at this preset.

### What changed

- **Parts shared between frames.** A group's children, a mask's nodes and a path are
  `display_list::Shared` (an `Arc`): equal by value as before, and equal to themselves by a
  pointer check. A part that didn't change comes back as the very one of the last frame, so the
  differ skips it at once, keeping the last list is a count, and nothing in it is built, cloned or
  freed.
- **The renderer keeps what it built** (`render/memo.rs`): a `Memo` hands back a part while the
  inputs it was built from are the same (debug builds build it again and check), and a
  `SharedList` hands back a list of children while the new one is equal to it.
  - the keyboard: the whole container, by a count of its state's changes and the options; each
    key cap by its colors and label opacity;
  - the cat: what only the look decides (palette and theme: fur, patches, volume, rim strokes,
    features, accessories), the ground shadows, the eyes by the pose's eye values and the night,
    and within them each eye's glow, iris and mask by its color and the night, and its lids by
    how open the eye is, the smile and the tilt (while the eyes follow the paws only the pupils
    and glints are drawn again);
  - the props: the garland's paths are built once and each bulb's shapes once per color set (only
    the opacities change), the settled snow's drift once per outline, the Santa hat's, the holiday
    scarf's and the headphones' layers once; a pop-up's body and text once; a Z's node once.
- **The differ** compares each node once (a group's own properties, then its lists, skipped by
  pointer when they are the last frame's) and keeps the last list as a clone of it.
- **Allocations:** paths and the builders' vectors sized up front, a path drawn for a frame moved
  into its node rather than copied, the props' order kept once a frame, and the brain's option
  lookups (`ModuleSettings::get`, every frame) spell "module.name" on the stack instead of in a
  new `String`.

- **Demo typing** (`MacShell`'s `CatView.runDemo`, which the `typing` preset, Settings and
  onboarding use) sends every key's `ActivityReport` as JSON, and encoding it cost more than the
  rest of demo typing: it is the same report every time, so it is encoded once
  (`RustCat.receive(json:now:)`). CatKit sent it as a Swift value.

What each frame contains is unchanged:
- **frame by frame:** a scratch harness (not kept) hashed every frame's display list (every field,
  text included) and op stream before and after, through the C ABI as the app drives it (idle,
  typing, the pointer, Christmas, the five New Year light modes, the backlight modes, all 18
  looks, a theme, labels, width, layout, pop-up, motion, grab, pause and bedtime change mid-run,
  eleven stimuli, shortcuts, every requested activity, every Settings preview) and through
  `Renderer` with the raster's options (app, parity, no text): 39,140 frames in 118 runs, all
  equal;
- `make rust-test` (with `replaying_ops_reproduces_every_frame`), `make test`, `make snap-parity`
  and `make ca-parity SIZES="140 240"` pass; both parity listings (`compare-140.txt`,
  `compare-240.txt`, raster and Core Animation) are byte-identical to the runs before this task;
  `snap_hashes.txt` and the golden traces are unchanged;
- debug builds check every kept part against a fresh build of it, so the 733 Rust tests also
  check that nothing kept is stale.

### The Mac path's bench

`make draw-bench`'s new `mac` line (`CATAV_BENCH_MAC=1` prints it alone): the session's step,
`Renderer::apply` with the list's build, and the layer diff, with the app's options, per frame
after the first, 240 pt, best of 5 runs; allocations counted by the bench's allocator. Before is
BASE (8c577b3) with the same bench file; the two ran interleaved twice (18:14, load 2.7); the
better run of each is shown. A performance core's figures: the app's main thread runs mostly on
efficiency cores, where they cost 3–5× more.

| Scene (fps) | Before: µs/frame (step + apply + diff) | allocations/frame | After: µs/frame | allocations/frame |
|---|---|---|---|---|
| idle (30) | 28.5 (2.1 + 20.6 + 5.9) | 34 + 750 + 22 | **8.2** (1.4 + 4.9 + 2.0) | 4 + 115 + 0 |
| typing (60) | 34.1 (2.1 + 23.4 + 8.6) | 33 + 790 + 45 | **14.6** (1.6 + 9.0 + 4.0) | 9 + 173 + 2 |
| asleep (30) | 24.8 (1.7 + 17.8 + 5.3) | 27 + 654 + 18 | **7.5** (1.2 + 4.6 + 1.7) | 3 + 110 + 0 |
| christmas (30) | 37.7 (2.5 + 27.2 + 8.0) | 44 + 978 + 26 | **12.7** (1.7 + 7.6 + 3.4) | 8 + 145 + 0 |
| newYear-waves (30) | 158.5 (3.3 + 135.9 + 19.3) | 63 + 3684 + 60 | **64.3** (2.4 + 53.1 + 8.8) | 11 + 507 + 1 |

The bench's New Year scene is New Year's Eve's last seconds (countdown, fireworks, a sparkler in
a raised paw), not the probe's Dec 28 garland: most of its remaining time is the raised paw's
outline (`union_outline`, about half), which the probe's scene doesn't draw.

**In the app** (`sample`, 10 s of the main thread, ms in `CatView.frameTick`; before at BASE,
after on this code but the last two changes, the eyes' finer memos and demo typing's report):

| Preset | frameTick, before → after | the core's (`catav_step` + `catav_layer_ops`) | executor (perform + decode) | commit |
|---|---|---|---|---|
| idle | 123 → 131 (a raised paw in the window) | 56 → 38 | 25 → 36 | 38 → 52 |
| idle-christmas | 203 → 112 | 101 → 42 | 31 → 28 | 64 → 36 |
| typing | 468 → 421, and 359 on the final code | 180 → 87, 83 final | 87 → 106, 60 final | 176 → 186, 195 final |
| idle-newyear-waves | 378 → 199 | 234 → 47 | 48 → 63 | 88 → 79 |

### Side by side

Rust (this code) against Swift (`main`'s Release app), interleaved, from `scripts/energy-ab.sh`.
App CPU is % of one core over 30 s after a 10 s warm-up; WindowServer is the probe's own figure.

| Preset | Round | Rust | Swift | Rust − Swift | WindowServer, Rust / Swift |
|---|---|---|---|---|---|
| idle | 1 | 1.94 | 2.00 | −0.06 | 48.60 / 49.14 |
| asleep | 1 | 0.76 | 0.69 | +0.07 | 49.90 / 48.98 |
| idle-christmas | 1 | 1.88 | 1.99 | −0.11 | 48.67 / 47.97 |
| typing | 1 | 5.08 | 5.14 | −0.06 | 49.11 / 48.59 |
| idle-newyear-waves | 1 | 2.80 | 2.89 | −0.09 | 39.78 / 46.35 |
| idle | 2 | 1.87 | 1.81 | +0.06 | 49.71 / 48.86 |
| asleep | 2 | 0.83 | 0.94 | −0.11 | 50.16 / 50.60 |
| idle-christmas | 2 | 2.08 | 1.82 | +0.26 | 48.06 / 47.94 |
| typing | 2 | 4.43 | 5.34 | −0.91 | 30.64 / 47.59 |
| idle-newyear-waves | 2 | 2.64 | 3.01 | −0.37 | 38.09 / 46.32 |
| typing, extra | 1 | 5.69 | 5.75 | −0.06 | 47.43 / 50.62 |
| typing, extra | 2 | 6.39 | 5.85 | +0.54 | 48.73 / 51.28 |
| typing, extra | 3 | 6.00 | 5.84 | +0.16 | 49.24 / 50.92 |

**Load** (`uptime` before each round): round 1 at 17:54, 11.73 / 21.63 / 16.43 (right after this
task's parity runs and `make test`); round 2 at 18:01, 5.23 / 10.63 / 12.75; the typing rounds at
18:09–18:11, 5.50 → 2.32 (1 min). `top` after each round: WindowServer 46–47 %, kernel_task 7 %,
Stats 4–5 %, two other command-line sessions (`2.1.332`, `2.1.333`) 2–4 % each, a virtual machine
4 %, Logitech's plug-in service 3 %. On AC power, the display awake.

**Earlier runs of the same script on this task's way** (not the gate; listed because they show
typing's spread):
- one round at 17:00 (load 4.95), with the keyboard and the cat kept but not yet the props, and
  the probes started from a niced shell: idle +0.37, idle-christmas +0.42, typing −0.78, New Year
  +0.91;
- two rounds at 17:28 and 17:35 (load 9.71, 5.75), on this code but the eyes' finer memos and demo
  typing's report: idle −0.47 / −0.02, asleep −0.03 / −0.10, idle-christmas −0.06 / +0.12,
  typing +0.80 / +0.37, New Year −0.05 / −0.18.

**Memory:** the Rust app's idle footprint is 22.2 MB at 15 s (peak 22.3), as in Task 11; New Year
waves 24.5 MB (no earlier figure).

### How it was measured

`scripts/energy-ab.sh` (also `make energy-ab`), committed with this task, does the whole run and
cleans up after itself:

```
scripts/energy-ab.sh                          # ROUNDS=2, the five presets below, BASE=v1.0.0
ROUNDS=3 PRESETS="typing" scripts/energy-ab.sh
```

After phase 3b, `main` has no Swift engine, so the Swift side defaults to the `v1.0.0` tag (`BASE=<ref>` picks another; its app code is what was measured here). The first smoke run (`make energy-ab PRESETS=idle ROUNDS=1`) built v1.0.0 and read idle at Rust 2.03 %, Swift 2.00 %.

1. **Rust:** this checkout's Release app, built as `make energy` builds it (into
   `build/DerivedData`).
2. **Swift:** `main` (91642f8) unpacked with `git archive main` into a `mktemp -d` directory (no
   checkout, no branch switch), given the measurement-only `typing` patch below, `xcodegen`, then
   `xcodebuild -scheme Catav -configuration Release -disableAutomaticPackageResolution`, signed the
   same way (`Catav Local Signing`), SwiftPM's checkouts copied from
   `build/DerivedData/SourcePackages` so nothing is fetched.
3. **Interleaving:** each round runs the presets in the order idle, asleep, idle-christmas,
   typing, idle-newyear-waves; each preset Rust first, then Swift, each app alone. A probe is
   `Catav -CatavEnergyProbe <preset>`: 10 s of warm-up, then 30 s measured by `getrusage`
   (`EnergyMeter`), about 41 s in all. The display is kept awake (`caffeinate -d`) for the whole
   run.
4. **Launch:** each probe is started by LaunchServices (`open -n -W --stdout …`), as a person's
   app is: at the default priority. (Started straight from a background shell, a probe inherits
   that shell's nice value, 5 in this session's tool shells; the earlier side-by-sides didn't say
   how they were started.)
5. **Load notes:** `uptime` before each round and `top`'s busiest processes after it.
6. **Cleanup:** the temporary directory (the Swift tree and its build) and SwiftPM's lock file
   beside it go when the script ends, however it ends.

The measurement-only Swift patch (never committed; the script applies it to the unpacked tree):

```diff
--- a/CatKit/View/CatView.swift
+++ b/CatKit/View/CatView.swift
@@ -62,6 +62,8 @@
     }
     /// When set, the cat types this text on a loop (settings preview, onboarding).
     public var demoText: String? { didSet { demoQueue.removeAll(); nextDemoLoop = now + 0.8 } }
+    /// Measurement-only (scripts/energy-ab.sh): demo typing's time between key presses, as MacShell's.
+    public var demoKeyInterval: ClosedRange<TimeInterval> = 0.13...0.24
     /// When false the cat ignores the real mouse pointer (previews).
     public var tracksPointer = true
     public var onPurrChanged: ((Bool) -> Void)?
@@ -318,7 +320,7 @@
                 let s = String(ch)
                 demoQueue.append((at, KeyEvent(kind: .down, code: code, characters: s, time: at)))
                 demoQueue.append((at + 0.07, KeyEvent(kind: .up, code: code, characters: s, time: at + 0.07)))
-                at += Double.random(in: 0.13...0.24)
+                at += Double.random(in: demoKeyInterval)
             }
             demoQueue.sort { $0.at < $1.at }
             nextDemoLoop = at + 2.2
--- a/Catav/Debug/EnergyProbe.swift
+++ b/Catav/Debug/EnergyProbe.swift
@@ -32,6 +32,11 @@
         panel.contentView = view
         panel.orderFrontRegardless()
         view.receive(LocalTime(month: 12, day: 28, secondsIntoDay: 43200, southern: false))
+        // Measurement-only (scripts/energy-ab.sh): the Rust probe's `typing` preset, the same text and pace.
+        if preset == "typing" {
+            view.demoKeyInterval = (1.0 / 8)...(1.0 / 8)
+            view.demoText = String(repeating: "the quick brown fox jumps over the lazy dog ", count: 9)
+        }
 
         DispatchQueue.main.asyncAfter(deadline: .now() + warmUp) {
             let start = (cpu: ownCPU(), server: windowServerCPU(), wall: Date())
```
