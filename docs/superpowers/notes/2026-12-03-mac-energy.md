# The Mac cat's energy and memory on the Rust core (spike, 2026-12-03)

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
