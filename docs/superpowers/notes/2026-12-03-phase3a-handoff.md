# Phase 3a handoff: the Mac app on the Rust core (2026-12-03)

Where phase 3a ended, what to look at by eye before the branch merges, and what phase 3b inherits.
Branch `feature/mac-on-rust`. The phase's gate (spec §5) is "the Mac app passes its checks, the energy
gate holds, and the user has tried it": the first two are measured below; the third is the list in
"On-screen checks".

## Where it ended

The Mac app is the `Catav` target on `MacShell` and `libcatav_ffi.a`: the Rust core steps the cat and
builds the display list, `layer_ops` turns it into a stream, and a Swift `LayerExecutor` applies it to
Core Animation layers. The Mac never calls `raster::render`. CatKit, CatKitTests and catsnap are
untouched (they are phase 3a's oracle and phase 3b deletes them).

**Energy** (`2026-12-03-mac-energy.md`, Task 11b, app CPU in % of one core at Large; Rust against
`main`'s Swift app, interleaved, two rounds; `make energy-ab`):

| Preset | Gate | Rust | Swift | Rust − Swift |
|---|---|---|---|---|
| idle | ≤ 2.5 | 1.94, 1.87 | 2.00, 1.81 | −0.06, +0.06 |
| asleep | ≤ 1.3 | 0.76, 0.83 | 0.69, 0.94 | +0.07, −0.11 |
| idle-christmas | ≤ 2.7 | 1.88, 2.08 | 1.99, 1.82 | −0.11, +0.26 |
| typing | under 5 | 5.08, 4.43 (three more runs: 5.69, 6.39, 6.00) | 5.14, 5.34 (5.75, 5.85, 5.84) | −0.91 to +0.54, mean −0.07 |
| idle-newyear-waves | none | 2.80, 2.64 | 2.89, 3.01 | −0.09, −0.37 |

The gate holds for idle, asleep and Christmas. Typing is over "under 5" in four of five Rust runs, and
Swift is over it in all five, on this busy machine at this preset: the Rust app is at parity with
1.0.0, not above it. Task 11's first reading (idle +0.24 to +0.61, typing up to +1.5) was fixed by
sharing unchanged display-list parts between frames (per-frame core cost at 240 pt: idle 28.5 → 8.2 µs,
typing 34.1 → 14.6, New Year waves 158.5 → 64.3; `make draw-bench`).

**Memory:** idle 22.1–22.5 MB against Swift's 21.6–22.2 (after mapping the fonts instead of reading
them: that had cost 12.5 MB). No memory gate.
**Size:** the Release `Catav.app` grew by 996 KB (6432 KB against 5436 KB), within the 3 MB budget.

**Core Animation parity** (`2026-12-03-ca-parity.md`, `make ca-parity`): the Core Animation drawing
against Swift catsnap passes every frame with no known deviations: 1061 scene, action and preview
frames at 140, 180, 240 and 320 pt, plus 168 gallery frames at each size. Worst 2×2 block 3.75 / 4.25
/ 5.50 / 7.50 (of 255, limit 32); worst frame mean 0.022 (limit 1.5).

**Checks that pass:** `make test` (CatKitTests 499, MacShellTests 74, then clippy and the Rust tests),
`make build CONFIG=Release`, `make snap-parity`, `make ca-parity`. The release workflow now installs
Rust (see below).

## How to try it

```sh
make install     # Release build into ~/Applications/Catav.app, replacing the installed one
```

Then quit the running Catav (menu bar › Quit, or `make stop` for the debug build) and open
`~/Applications/Catav.app`. Input Monitoring should stay granted if the app is signed with the same
identity as before (`make sign-setup` identity); if the cat doesn't type, quit and reopen it once.
Settings and stats are read as 1.0.0 wrote them (the app is checked against CatKit's files), so
nothing needs migrating.

**To go back to 1.0.0:** `make install` has replaced your installed app. Download
`Catav-1.0.0.dmg` from https://github.com/NonExistentUsername/catav/releases/tag/v1.0.0, check it with
`shasum -a 256 -c Catav-1.0.0.dmg.sha256`, open it and drag Catav over the one in Applications (or
`~/Applications`). macOS will ask for **Open Anyway** again (README, Install). Trying the Rust app is
not free of traces: it rewrites the stats file as version 2 (Gregorian day keys) and copies the legacy
setting keys to their new names (it never removes them). 1.0.0 still reads both on a Gregorian
calendar; going back to 1.0.0 on a non-Gregorian calendar (e.g. Thai Buddhist) loses the stats history.

`make run` instead launches a debug build without replacing anything. `-CatavDemo typing` makes the
cat type a pangram loop, useful for the checks marked (demo).

## On-screen checks

Use Large size where a check says so (Settings › Appearance). Each line: what to do, and what "right"
looks like. Compare against 1.0.0 side by side if something looks off (see "To go back").

1. **Ground shadows and key glows.** Look at the cat on the keyboard in Ink and in a colored look: a
   soft shadow under the paws and the keys they press, and a glow under keys when the keyboard
   backlight is on (Settings › Behavior). Right: the shadows follow the paws smoothly and have the same
   softness as 1.0.0, with no hard edge or square clip around a glow, at 1× and 2× displays.
2. **Pop-ups and the 0.12 s yield.** Type a few words with pop-ups on. Right: a letter bubble rises
   from each key with its own soft shadow, fades out and leaves nothing behind; typing fast does not
   make bubbles stutter. Tap a key and tap it again within about a tenth of a second: the first
   bubble yields to the second rather than the two overlapping into one thick blob.
3. **The Zzz.** Use Nap Now (menu bar) or leave the cat alone until it sleeps. Right: Zs rise, drift
   and fade in a steady loop at the cat's snout, not in jumps, and stop at once when you type or wake it.
4. **Key-release fades.** Press and release a key slowly, then hold a modifier. Right: the key's
   highlight eases out over a moment after the paw lifts, never stuck lit and never snapping off.
5. **AZERTY labels.** Add the French AZERTY layout (System Settings › Keyboard › Input Sources) and
   switch to it. Right: the keys show A Z E R T Y on the top row (Q on the home row's left), the
   punctuation matches your layout, and switching back restores QWERTY; a non-Latin layout (Greek,
   Cyrillic) shows its letters.
6. **Petting and its purr, and the Option-drag.** Move the pointer back and forth over the cat's head
   (with *Purr when petted* on). Right: it leans into the pointer and purrs, and the purr stops when
   you stop petting or when you hide the cat. Hold ⌥ Option and drag the cat to another corner: it
   follows the pointer without lag, snaps to its corner on release and is there after a relaunch.
7. **Previews and portraits in Settings.** Open Settings › Behavior and press ▶ on several rows, and
   look at the look gallery (Appearance). Right: each preview plays its own scene from its start to
   its end and stops by itself, and a preview ignores what you type or point at while it runs.
   Portraits are the cat in that look, crisp at their size and not cut at the edges. Closing Settings
   mid-preview leaves nothing running (Activity Monitor: no CPU from Catav while the cat is idle).
8. **New Year finale smoothness.** Turn on New Year in Settings (its garland's light mode set to waves; the
   countdown scene plays in the last seconds before midnight, or use its ▶ preview). Right: the
   countdown, fireworks and the raised-paw sparkler play without visible stutter, at the same speed as
   1.0.0; the bulbs fade in waves. This is the heaviest scene (about 64 µs a frame in the core, and
   about 2.7 % CPU in the probe), so watch for dropped frames.
9. **A move between displays.** With two displays, Option-drag the cat from one to the other, and
   change the display's scale if you can (1× against 2×). Right: no flash, the cat keeps its size
   relative to the display, its text stays sharp (the layers' scale follows the new display) and it
   remembers a separate corner on each display.
10. **Hide and show while typing.** Type with pop-ups on and press ⌃⌥⌘C (or use the menu bar) to
    hide the cat in the middle of a word; show it again. Right: no letter bubble is left from before
    it left; the cat is at rest, then types again. Also hide it while it is asleep and show it: it is
    still asleep, not reset.
11. **Whole-app sanity (not in the task's list, quick).** Menu bar numbers update as you type, the
    welcome window shows on a fresh profile only, and the energy stays low when the cat is idle
    (Activity Monitor: Catav about 1–2 % CPU on Apple silicon).

If anything looks different from 1.0.0, note which check, the look, the size and the display, and
whether `make ca-parity` still passes: parity covers the drawing, not these live behaviours.

## Carries for phase 3b

Phase 3b (cleanup) inherits:

- **Delete the reference.** `CatKit/`, `CatKitTests/` and `catsnap/`; drop their targets from
  `project.yml`; `make test` then no longer runs CatKitTests (`scripts/run-tests.sh` runs MacShellTests
  and `rust-test` only).
- **Move the golden fixtures.** `CatKitTests/BehaviorGolden/Fixtures` into `rust/`, and fix
  `rust/catav-core/tests/golden.rs` lines 42 and 128, which read them from there.
- **No reads of Swift sources.** `rust/catav-snap/tests/harness.rs` reads `catsnap/Scenarios.swift`
  and `CatKit/Render/CatTheme.swift`: replace them with checked-in lists.
- **The differential tests.** MacShellTests' tests that compare against CatKit (`SettingsBridgeTests`,
  `StatsPlacementTests`, `KeyboardTablesTests`, `PreviewTests.portraitMatchesCatKit` and others that
  link CatKit) become recorded fixtures: record CatKit's answers once, before deleting it.
- **Parity tooling.** Point `make ca-parity`'s reference side at catav-snap's PNGs (tiny-skia), and
  retire `make snap-parity`, `golden-record`, `bench` and `snap` (or move them to Rust). Mind the
  paper clip at 140 pt: the raster passes it only as a known deviation, so the reference side needs
  that list.
- **Stats file version.** Move the stats file's `version` into the core (`StatsBook::to_json` writes
  2) and drop the FFI's and Swift's copies.
- **`CatView.demoKeyInterval`** (`MacShell/View/CatView.swift`) is `public` only so the energy probe
  can set it: make it `@_spi` or document it as probe-only.
- **Minors flagged for the final review:**
  - `scripts/energy-ab.sh:45` greps `"$3"` after `shift 3` (after `shift 3` that is the third remaining argument, not the log path `$3` was);
  - `rust/catav-draw/src/render/cat_renderer.rs` has `props: [SharedList; 10]` indexed by
    `anchor as usize`: a new anchor would index out of bounds (a crash in release). Fixed in the final fix wave: the array
    is sized by `PropAnchor::COUNT` and indexed by `PropAnchor::index`, so a new anchor fails to compile;
  - a permanent kept-versus-fresh renderer test (debug builds check each kept part against a fresh
    build; a test that compares whole frames from a long-lived renderer and from a fresh one at the
    same state would keep that true in release builds' logic too).
- **Release pipeline.** `.github/workflows/release.yml` now installs Rust (`brew install rustup`, then
  `rustup toolchain install <channel> -c <components>` read from `rust/rust-toolchain.toml`). It is
  untested until a tag runs it: the first release from this branch should be watched, and `v1.0.1`
  is the natural one.
