# The Mac cat's energy and memory on the Rust core (spike, 2026-12-03)

**Task 11's measurement of the app on the Rust core, side by side with `main`'s Swift app, is the last section.** What follows first is Task 4's spike.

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
