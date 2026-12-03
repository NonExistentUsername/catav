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

Copied verbatim from the execution ledger (deleted after the final review). Each line states what was decided, why, and what it costs if wrong.

- Ruling: 3b starts right after the 3a merge — the user chose merge after the try prompt (spec §5's try gate) and the standing direction is to continue — cost if wrong: deleting the reference before the user finished trying; reversible from git (main still has it until this merges).
- Ruling: the icon generator becomes a standalone Swift script (scripts/make-icon.swift, CoreGraphics only), not a Rust port — it draws design art, not the cat engine; the app icon PNGs are committed — cost: one Swift script remains in scripts/.
- Ruling: make energy-ab's Swift baseline defaults to the v1.0.0 tag — main loses Swift at this merge — cost: none.
- Ruling: snap-parity, snap-review and the Swift bench are retired (ca-parity vs tiny-skia, draw-bench, energy-ab take their roles) — cost: no Swift|Rust review sheets after 3b.
- Task 1: implementer NEEDS_CONTEXT — CatKitTests BehaviorGoldenTests.swift:8 reads fixtures from #filePath/Fixtures at runtime; moving them turns make test red. Ruling: allow the one-line path change in BehaviorGoldenTests.swift to the new rust/ location (file deleted in Task 4) — simplest, keeps every task green — cost: a throwaway one-line edit in the reference tests.
- Task 3: Ruling: accept the weaker CA oracle (CA vs tiny-skia, margin 3.75–5 levels; was 3.75–7.5 vs Swift) — tiny-skia is CG's emulation and its pixels are frozen by snap_hashes; archiving 2000+ Swift PNGs in git is too heavy — cost if wrong: a small CA-only drawing regression could pass the metric unnoticed (the user's eye and op-stream replay tests remain).
- Task 3: Ruling: make snap (catav-snap) drops catsnap's dev extras (--video, --trace, --bg, contact sheets, gallery/icon scenarios) — dev aids, not engine roles; the icon has make icon — cost: those aids are gone.
- Task 3: Ruling: remove catav-snap's `review` subcommand (review.rs) — it reads snap-parity's Swift|Rust output, which no longer exists — dead tooling — cost: no review sheets (ca-parity writes diff sheets for failures).
- Task 4: Ruling: ~300 doc comments naming CatKit/... paths as provenance stay (history; the files live at tag v1.0.0) — Task 5 adds a PORTING.md/handoff line saying Swift provenance paths refer to v1.0.0 (`git show v1.0.0:<path>`) — cost: none.
- Task 4: Ruling → Task 5: audit README "Adding a behavior" against the Rust API (it still uses Swift-era names) — contributor-facing doc — cost: a doc pass.
- Final review (opus): With fixes — Important 1: handoff ## Rulings empty (ledger is gitignored) → controller fills it with every Ruling line and the deferred minors (incl. the two kept_matches_fresh gaps). Recommendation: make build CONFIG=Release on final HEAD (controller runs it with make test).

## Deferred minor findings

Every task review's and the final review's minor findings that were not fixed, verbatim. The final review triaged all of them as able to wait; the two `kept_matches_fresh` gaps (on-screen frames right after a change; props' own caches warm in the fresh renderer) matter more in phase 4, where tiny-skia draws on screen.

- Task 1: minor (deferred): golden.rs fully qualified Path types; recorder test races golden_* only in record mode; Makefile golden-record warning is a comment (no @echo).
- Task 2: minor (deferred): recorder rewriting fixtures if the env var is set on an unfiltered run (documented; recorder deleted in Task 4).
- Task 4: minor (deferred → folded into Task 5): catav-snap usage `<swift_dir>` → `<ref_dir>`; lib.rs "catsnap's scenes" wording.
- Task 4: minor (deferred): check-no-swift-engine.sh's naive comment stripping (`//` in a string, `#` in a quoted string) could hide a later reference on the same line; Catav.xcodeproj excluded (generated).
- Task 5: minor (deferred): StatsBook::from_json accepts any version; compare's second side labeled <rust_dir>; PreviewTests needs @_spi(Probe) import. Bench: raster >99% of a 240-pt frame — 11b memos barely help phase 4 (handoff).
- Task 5: minor (deferred, FLAG for final review): kept_matches_fresh skips on-screen frames within 3 s of a theme/width/keyboard change (312 samples) — the moment a stale memo would show on screen; parity frames cover the look/keyboard memos; tighten with an on-screen run without bubbles/Z's.
- Task 5: minor (deferred): props' own caches warm in the fresh renderer (per-frame-input staleness missed); from_json accepts any version; RustStats.fileVersion fatalError (unreachable).
- Final: minor (deferred): README.md:73 core_module.rs path (it's behavior/core_module.rs); known_deviations.txt:12-14 stale "Swift | Rust" sheet paths; snap_hashes/regression.rs re-record gate should also require a person's look (CA and tiny-skia share the display list); make golden-record off macOS would replace macOS-libm fixtures — refuse or document; T1 recorder test races golden_* in record mode (early return when recording).
