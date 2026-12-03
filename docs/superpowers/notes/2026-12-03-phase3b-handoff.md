# Phase 3b handoff: the Swift engine is gone (2026-12-03)

Phase 3b (`docs/superpowers/plans/2026-12-03-swift-cleanup.md`, branch `feature/swift-cleanup`)
deleted the Swift reference that phases 1 to 3a were held to, and gave each of its roles to Rust or
to MacShell. The app the person sees is unchanged: `make ca-parity` passes, `snap_hashes.txt` and the
20 golden traces' inflated text are unchanged.

## Where it ended

**Deleted:** `CatKit/`, `CatKitTests/`, `catsnap/`, `MacShellTests/Recording/` (the fixture recorder,
CatKit's last import), `scripts/snap-parity.sh`, catav-snap's `review` subcommand, and the
`snap-parity`, `snap-review` and `bench` make targets.

**Who does each role now:**

| Role | Before | Now |
|---|---|---|
| Behavior golden master | `CatKitTests/BehaviorGolden/Fixtures`, recorded by Swift | `rust/catav-core/tests/fixtures/golden`, the same 20 traces, recorded by Rust (`make golden-record`; `the_recorder_reproduces_every_fixture`) |
| catav-snap's scene and theme lists | read from `catsnap/Scenarios.swift` and `CatKit/Render/CatTheme.swift` | checked-in lists under `rust/catav-snap/tests/data/`, recorded before the deletion |
| MacShell's differential tests | CatKit linked into MacShellTests | `MacShellTests/Fixtures/`: CatKit 1.0.0's answers recorded once (24 files) and 1.0.0's own artifacts (a preferences plist, three stats files, the Ink portraits) fed to MacShell byte for byte. Each test asserts its case count, equal to the live comparison's (placement 14 742, bedtime 7 560, speed probes 30 000, …) |
| Core Animation's oracle | Swift catsnap's PNGs | catav-snap's tiny-skia PNGs, with `rust/catav-snap/tests/known_deviations.txt` applied (`make ca-parity`) |
| The app icon | catsnap's `icon` scenario | `scripts/make-icon.swift` (`make icon`, Core Graphics only); the icon is byte-identical |
| The energy baseline | `main`'s Swift app | the Swift app of the `v1.0.0` tag (`make energy-ab`; `BASE=<ref>` picks another) |
| Nothing names the deleted code | | `scripts/check-no-swift-engine.sh`, the last step of `make test` |

**The thin margin.** Against tiny-skia, Core Animation passes 1061 / 1061 frames at 140 pt (8
paper-clip frames as known deviations, ≤ 33.00) and 1061 / 1061 at 240 pt, but its worst block
outside the known list is 27.00 at 140 pt and 28.25 at 240 pt, against the limit of 32. Against
Swift it was 3.75 to 7.5. tiny-skia emulates `render(in:)` rather than being it, so a raster change
in tiny-skia, or a small Core Animation-only regression, shows here first and with little room.

**The last carries (Task 5):**

- The stats file's version is the core's (`StatsBook::FILE_VERSION`, 2: Gregorian days). The FFI
  writes `StatsBook::to_json`, and MacShell reads the version from the core's own file
  (`RustStats.fileVersion`) to decide whether a file is 1.0.0's and needs re-keying.
- `CatView.demoKeyInterval` is `@_spi(Probe)`; only the energy probe imports it.
- `rust/catav-draw/tests/kept_matches_fresh.rs`: a long-lived renderer and a fresh one at the same
  state give equal display lists, across theme, label, width, ANSI/ISO/JIS, night, backlight,
  headphones, Christmas and New Year changes and the three option sets. It holds in release builds,
  where the memos' debug self-check is off.
- README's "Adding a behavior" names the Rust API.

**Where the Swift files went.** Doc comments still name their Swift origin (`CatKit/…`,
`CatKitTests/…`, `catsnap/…`). Those paths are the `v1.0.0` tag's: `git show v1.0.0:<path>` opens
one.

## Carries into phase 4: Windows and Linux

- **Fonts.** JIS "英数" and "かな" labels draw `.notdef`: there is no CJK fallback font. Phase 4
  needs the bundled fallback font and the Windows and Linux font loaders (`MacFonts` maps the
  Mac's system fonts read-only with `memmap2`; the loaders can reuse that).
- **JIS coverage.** `iso_and_jis_draw_every_cap` checks parity mode without text, and
  `kept_matches_fresh` compares JIS display lists on screen with labels, but nothing rasterizes JIS
  on screen with real fonts. Add that coverage.
- **CPU.** There is no Core Animation there: tiny-skia rasterizes every frame, and the 11b memos
  barely help it. `make draw-bench` at the end of 3b (M4 Pro, 240 pt, app config) gives build +
  raster per frame:

  | Scene | Build | Raster | One core |
  |---|---|---|---|
  | idle | 5.7 µs | 1405 µs | 4.2 % at 30 fps |
  | typing | 10.2 µs | 1826 µs | 11.0 % at 60 fps |
  | asleep | 6.1 µs | 1440 µs | 4.3 % at 30 fps (1.4 % at the 10 fps it sleeps at) |
  | Christmas | 9.2 µs | 2470 µs | 7.4 % at 30 fps |
  | New Year (waves) | 63.7 µs | 4495 µs | 13.7 % at 30 fps |

  The memos took the build from tens of µs to a few: the raster is now over 99 % of a frame,
  and it is where phase 2 left it (idle 1446 µs then). The raster's static-subtree cache gains
  only cheap equality checks from the shared parts (`Shared::eq` stops at the pointer). The Mac's
  idle gate is 2.5 % for the whole app. The levers are still `2026-12-02-render-cost.md`'s "What's
  left": dirty rects (about 0.25 ms of an idle frame, since the breathing cat moves every frame;
  an unchanged part is the very `Shared` of the last frame, so finding them is cheap), the inexact
  speed-ups (a coarser rim-light stroke, fewer gradient pieces, reusing the body's and head's
  bitmaps under sub-pixel motion; each needs a parity run), a lower idle frame rate, or the
  platform's compositor doing what Core Animation does on the Mac.
- **Privacy default.** Pop-ups are off by default there, and `CatSession` keeps no typed text while
  they are off (phase 2's ruling); password-field detection is best effort.
- **Deferred minors worth carrying:**
  - A key held through a width change keeps the new width's label opacity until it is pressed
    again (1.0.0's `setLabelOpacity`, kept; `kept_matches_fresh` found it). Fix it, or keep it, on
    purpose.
  - Pop-up text keeps 2 chars, not 2 graphemes (a grapheme crate would be a new dependency).
  - `Shared::eq`'s pointer short-circuit makes a part carrying a NaN equal to itself.
  - `KeyboardLayers`' `version` invariant (every mutator calls `changed()`) is undocumented;
    `kept_matches_fresh` now catches a mutator that forgets.
  - Debug builds rebuild every memo hit to check it, so they cost about twice as much.
  - `Node` is 296 B with its `Option<Animation>`; boxing the animation would make it about 248 B.
  - The raised paw's `union_outline` takes about half a frame's core time in New Year's Eve's
    sparkler scene: it matters more where the raster runs every frame.
  - `tests/text.rs` and `tests/shadows.rs` expect the Mac's fonts (phase 5 gates them).
  - `scripts/check-no-swift-engine.sh` strips comments naively (a `//` or `#` inside a string
    could hide a later reference on that line).

## Rulings
