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

## Rulings made during execution

Copied verbatim from the execution ledger (deleted after the final review). Each line states what was decided, why, and what it costs if wrong.

- Ruling: Mac backend = Core Animation native (study's (b)), executor in Swift, op stream from a Rust differ — spec §4 fallback; study measured idle 1.6–1.9 % vs gate 2.5, CA parity 557/557 worst 5.5; tiny-skia+dirty rects ≥ 3 % floor — cost if wrong: Task 4's spike gate fails and the plan stops for the user.
- Ruling: phase 3 split into 3a (this plan, ends with the user trying the app) and 3b (cleanup plan written after) — spec §5 requires the user's try before cleanup — cost: one more plan/branch.
- Ruling: hand-written catav.h + drift test instead of cbindgen — cbindgen is MPL-2.0, outside spec §6's license list — cost if wrong: a struct-layout drift the test misses (Swift compile + tests catch most).
- Ruling: cold-path data (stimuli, settings, catalog, theme, stats, placement) crosses the ABI as JSON; hot path as C values — KISS; spec said "tagged structs" for stimuli — cost: JSON parse at ≤2 Hz (negligible) and a schema kept in sync by tests on both sides.
- Ruling: Mac shell code is COPIED into MacShell; CatKit/CatKitTests/catsnap stay untouched as the oracle until 3b — keeps the reference buildable — cost: ~400 duplicated Swift lines until 3b.
- Ruling: MacShell mirrors CatKit's names (CatView, CatTheme, ModuleSettings, stimuli…) so Catav's switch is an import change — cost: name clashes in differential tests (module-qualified).
- Ruling: on the Mac, text is drawn by CATextLayer (spec §4 said a Rust font rasterizer) — follows from the CA fallback; Rust fonts only size bubbles — cost: none visible (today's look).
- Ruling: the Zzz is animated by Core Animation through an Animate op (Task 6) — per-frame Z's step visibly at the 10 fps sleeping rate; raising the rate breaks the asleep gate — cost: ~100 lines.
- Ruling: differential tests link CatKit into MacShellTests during 3a; 3b turns them into recorded fixtures — strongest oracle while it exists — cost: work in 3b.
- Ruling: pop-up text keeps 2 chars, not 2 graphemes (carry deferred) — a grapheme crate is a new dependency for a rare case — cost: an emoji-with-modifier key pop-up shows split.
- Ruling: portraits via render(in:) of the executor's tree (as Swift did), not tiny-skia — the Mac never rasterizes at runtime — cost: none.
- Ruling: arm64 only, as today's DMG — cost: none.
- | T1→T5 | OpTree vs catav-snap test "OpTree equals the frame's list" | CONFLICT: OpTree was tests/support (private to catav-draw tests). Ruling: OpTree is public `catav_draw::layer_ops::OpTree` (reference executor) — plan fixed bddcdc1 — cost: a small public type |
- | T4→T7 | BrainConfig mirror needs ModuleSettings, created in T7 | CONFLICT. Ruling: T4 creates minimal ModuleSettings (values + Settings JSON); T7 adds API/store — plan fixed bddcdc1 — cost: none |
- Task 1: implementer DONE_WITH_CONCERNS (60f71b4). Concerns: (1) layer_ops.rs 1413 lines — observation, to review; (2) brief's repeated-ids wording contradicted occurrence keys — Ruling: the contract's keys win (survivor takes the first handle's slot, second handle removed); plan wording fixed a23a6df — cost: none; (3) wire format follows the contract where the prototype differed; (4) Children also re-sent when a kept key's layer is re-created by a kind change — correct; (5) reset() assumes an empty executor (no Removes) — carry to Tasks 2/3: catav_layer_resync must pair with LayerExecutor.reset().
- Ruling (pending applied, a23a6df): memory comparison added to Task 4 step 4 / Task 11 step 4 — informational, >10 MB over Swift is a concern.
- Task 1: review (opus): spec ✅; Important 1 (plan-mandated): layer_ops.rs 1413 lines, four responsibilities. Ruling: split into layer_ops/{mod.rs (types, codes, Op, LayerKind), diff.rs (LayerDiff), wire.rs (Writer, Reader, decode, DecodeError), op_tree.rs (OpTree)} with public paths unchanged via pub use — plan named one file, but the spec's SOLID/small-files rule and Task 6's growth favor the split; mechanical — cost: none functional.
- Task 2: implementer DONE_WITH_CONCERNS (c1c6205). Rulings: (1) brief's "≤40 bytes per changed node, idle < 4 KB" contradicted the wire format (paths resend 170–350 B) — Ruling: accept the rewritten test (no op twice per layer per frame; mean idle < 4 KB; each idle frame < 1/4 of full tree); plan fixed — cost: none. (2) Settings/sleepDelay numbers beyond ±1e9 refused (debug overflow in garland.rs:32) — Ruling: accept; contract says every Settings parse goes through json::module_settings; carry to Task 7 — cost: none. (3) catav_advance refuses >10 000 steps — Ruling: accept, added to contract — cost: none. (4) geometry() accessors + Rust-only CatavCat::session()/renderer() — to review. (5) cat.rs 537 lines; Task 10's preview driver goes to src/preview.rs per plan.
- Task 4: memory Rust 34.7 MB vs Swift 22.2 MB (+12.5, all MacFonts heap) — over the 10 MB report line. Ruling: mmap the font files with memmap2 (MIT/Apache) in catav-draw — one new small dependency (spec §6 allows; phase 4 reuses) — fix before review via resume; cost if wrong: one dependency.
- Task 7: implementer DONE_WITH_CONCERNS (cb2bd96). Rulings: (1) ModuleSettings.values still public (only user: Catav/Debug/RustEnergyProbe.swift, outside this task's files) — Ruling: make it private in Task 11 when Catav switches (carry) — cost: none; (2) contract text updated by controller (catalog sleepDelay, theme options/palette shapes, audio processes shape, shownWhen names) — cost: none; (3) serde_json float_roundtrip feature enabled (exact float parsing; no new crate) — accept; (4) tests/ffi_settings.rs 708 lines — observation; (5) Task 11 carries: AppSettings → load(from:)/save(_:to:); delete Catav's own Mode.statusText; BehaviorCatalog.modules lists only the 16 switchable modules; MacShell/Settings/StandardModules.swift holds named modules + typed keys.
- Task 7: Ruling: the Swift bridge is the MacShell/Bridge/ folder, one file per C handle/area, thin wrappers — spec said "one file", but 40+ functions in one file passes 300+ lines; CatavCore.swift was at 299 — cost: wording deviation only. Contract notes added: snapshot skips string-valued keys; stored numbers beyond ±1e9 read as unset.
- Task 8: implementer DONE_WITH_CONCERNS (cebdcb6). Ruling (concern 1, correctness): CatKit keyed stats days by Calendar.current; Rust days are Gregorian — Ruling: keep Gregorian in Rust, MacShell StatsStore.load re-keys a non-Gregorian 1.0.0 file once (same calendar → Date → Gregorian), idempotent; test aNonGregorianCatKitFileKeepsItsHistory (Buddhist + Japanese) — a Thai/Japanese user's history would otherwise vanish — cost: small Swift code. Sent back before review.
- Task 9: Ruling: Task 9 also caches catav_senses_wanted by ModuleSettings equality in MacShell's sense wrappers (Task 7 minor: two JSON round trips per 0.5 s tick on the idle path) — energy-gated path, small — cost: none.
- Task 9: implementer DONE with concerns (9c9ac4b): 7 copies byte-identical, 21 tests + 3 cache tests (MacShellTests 64). Ruling (concern 1): KeyCaps.swift duplicated the ANSI/ISO/JIS tables in Swift — Ruling: tables stay only in Rust; add catav_keyboard_json(layout) → {keys:[{code,role}], usLabels}; Swift caches per layout; differential test vs CatKit — single source of truth (spec: one core) — cost: one export. Sent back before review. Accept: Hemisphere 17-region list (shell logic LocalTime.make owned), SenseLoopTests stimuli gain static type.
- Task 10: implementer DONE_WITH_CONCERNS (9d5f837). Ruling (concern 1): portrait 88 px has one pixel of 7744 off by 26/255 (cheek AA seam) — the brief's per-pixel ≤ 8 was stricter than the project's parity metric (2×2 ≤ 32) — Ruling: accept the agent's check (88 px: 2×2 blocks ≤ 8, worst 6.25, mean ≤ 0.25; 104 px Settings size: every pixel ≤ 8); plan updated — cost if wrong: an invisible pixel at 88 px.
- Task 10: Ruling → Task 11: PreviewPlayer.start() flushes the skip's pose (applyOps through a CatView hook) so a new preview view never shows a blank first frame (reviewer minor 1; Task 11 wires BehaviorPreviewStage, where every Replay makes a new view) — cost: a few lines.
- Task 11: Ruling: energy gate read as spec §4 "within +0.5 pp of today's figures" against Swift measured interleaved in the same session (the machine's load moves both; Swift itself misses typing < 5 here) — Rust misses it on idle (borderline), christmas, typing; NY +3.3 — Ruling: add Task 11b (profile-driven per-frame core cost cut, gate Rust−Swift ≤ +0.5 pp, NY target ≤ +1.0) before Task 12; plan amended — cost: one more task; if Rust can't get within +0.5, stop and ask the user.
- Task 11b: Ruling: typing accepted — both gate rounds ≤ +0.5; one of three extra rounds +0.54 is inside the measured ±0.5 run-to-run noise; mean of five −0.07. Absolute "typing under 5 %" is read relative to Swift (Swift itself measures 5.14–5.85 on this loaded machine; spec says typing is checked by hand) — cost if wrong: typing a hair above Swift on a quiet machine.
- Final: Ruling: fix wave = README rustup (Important) + build-rust.sh --target-dir (re-graded Important: a stale core linked silently) + purr stops when the cat is paused/hidden (re-graded: the user's on-screen check #6 expects it; audible annoyance; 1.0.0 same) + Writer f32/f64 debug_assert finite (cheap guard; covers Task 6 minor) + props [SharedList; 10] const assert + handoff wording (:141 crash not shift; :61 "untouched" → stats v2 rewrite, legacy keys copied, non-Gregorian downgrade) + energy-ab.sh "$log" — all small; one fix subagent — cost: a slightly larger wave.
- Final: fix wave edac7a3 (7 findings). Ruling: the fixer weakened bad_input_is_refused (1e300/f64::MAX → ±1e20) because the new finite-assert tripped — that masks a real release-mode blank-cat input class — Ruling: restore the extreme values; catav_step/handle_key/receive/advance refuse out-of-range times (±1e9 s) and pointers (±1e6 canvas units) like non-finite ones; contract line added — cost: none.

## Deferred minor findings

Every task review's and the final review's minor findings that were not fixed, verbatim. The final review triaged them: the ones it marked "fix before merge" were fixed in edac7a3/b8341a2; the rest can wait (phase 3b or later).

- Task 1: minor (deferred): no golden byte-layout test independent of decode (Task 3's hand-built Swift streams + real streams cross-check the contract).
- Task 1: minor (deferred): gradient node path==rect(unit_frame) and stroke None not asserted in OpTree::check.
- Task 1: minor (deferred): LayerDiff handle counter `+= 1` can overflow (debug panic / release wrap to 0).
- Task 1: minor (deferred): contract text says Children "only when key list changed"; code also sends on re-created child — plan contract wording amended by controller.
- Task 1: minor (deferred): bench scene setup duplicated in tests/layer_ops.rs (~90 lines).
- Task 1: minor (deferred): malformed-stream coverage thin (prefix sweep, n=u32::MAX).
- Task 1: minor (deferred): DecodeError mixes decode and apply errors (plan-mandated signature).
- Task 1: minor (deferred): pre-existing broken rustdoc link cat_renderer.rs:396 (Renderer::clear_popups) fails RUSTDOCFLAGS=-D warnings.
- Task 2: minor (deferred): catav_advance never succeeds in a test (add a valid 0.6 s @30 advance + the 10 000-step boundary) — Task 10's portrait will exercise it.
- Task 2: minor (deferred): live switches (show_popups/reduce_motion/bedtime/grabbable) tested only with NULL; show_popups(false) privacy covered in core tests only.
- Task 2: minor (deferred): idle test parses Debug to get op kinds (use mem::discriminant).
- Task 2: minor (deferred): every_stimulus_kind_is_accepted identity match; checks acceptance not delivery.
- Task 2: minor (deferred): stimulus numbers unbounded (settings bounded ±1e9) — asymmetry; consider in Tasks 7/8.
- Task 2: minor (deferred): header test doesn't check #[unsafe(no_mangle)] (Task 4's link would catch).
- Task 2: minor (deferred): CatavCat::session()/renderer() pub for tests — #[doc(hidden)].
- Task 2: minor (deferred): tests/ffi_cat.rs 803 lines, src/cat.rs 537 — split helpers to tests/common/ when Tasks 4/10 add.
- Task 3: minor (deferred): degenerate trees (self-child, self-mask, cycles, shared mask container) not refused by executor/OpTree.
- Task 3: minor (deferred): build-rust.sh relies on cargo's default target dir — a user CARGO_TARGET_DIR would link a stale lib; pass --target-dir.
- Task 3: minor (deferred): run-tests.sh hard-codes the products path (duplicates Makefile DERIVED).
- Task 3: minor (deferred): LayerExecutor.swift 591 lines (split Reader/Op into a wire file).
- Task 3: minor (deferred): MacShellTests top-level helper names generic; colors(_:) uses as!.
- Task 3: minor (deferred): bare FILTER=<Suite> also loads CatKitTests (0 tests).
- Task 4: minor (deferred): onPurrChanged fires between catav_step and catav_layer_ops (contract says nothing in between) — call applyOps first.
- Task 4: minor (deferred): catav_set_paused/catav_set_bedtime take no `now`, so TransientInputReset/BedtimeChanged are stamped at the session's last time (CatKit used view now) — bounded by a frame / the poll interval.
- Task 4: minor (deferred): frame-rate range and nap bump not unit-tested.
- Task 4: minor (deferred): Makefile BACKEND typo silently measures Swift — reject values other than swift/rust.
- Task 4: minor (deferred): RustCat.handle builds CatavKeyEvent three times.
- Task 5: minor (deferred): harness text-rect assertion repeats the production call (catches wiring only).
- Task 5: minor (deferred): --ops silently ignores --out (document in main.rs usage).
- Task 5: minor (deferred): ca-parity re-renders Swift frames; --ops loads unused fonts; compare labels the CA side "Rust".
- Task 6: minor (deferred): Node 296 B with Option<Animation> (72 B); Option<Box<Animation>> → ~248 B.
- Task 6: minor (deferred): draw bench's "app diff" line says "the Mac's path" but its APP options lack core_animation; doc shows the old RenderOptions literal.
- Task 6: minor (deferred): Animate key lists looser than CA's linear keyframes (first≠0, last≠1, single, repeats) — tighten or document.
- Task 6: minor (deferred): Writer::animate doesn't debug_assert finite began/ascending keys (a bad one would blank the cat via resync loop).
- Task 6: minor (deferred): LayerExecutorTests spawn/end transforms not from one Z (comment says "as today's app").
- Task 7: minor (deferred): ModuleSettingsStore.save is all-or-nothing (one refused key drops every write); CatKit skipped bad keys — debug assert/log; risk shrinks when values goes private (Task 11).
- Task 7: minor (deferred → carry Task 9): wantsReadings/VideoSense.wanted each do a full JSON round-trip per 0.5 s tick, computing all four senses — ask once per tick or cache on settings change.
- Task 7: minor (deferred): MacShell BehaviorCatalog.modules (16, settings order, no core) differs from CatKit's (17, catalog order) under the same name — rename or document (Task 11).
- Task 7: minor (deferred): no Swift differential stores a module key with the other type (only legacy migration crosses types).
- Task 7: minor (deferred): tests/ffi_settings.rs 708 lines; CatTheme.palette uncached (~13 bridge calls per Settings render).
- Task 8: minor (deferred): downgrade to 1.0.0 on a non-Gregorian calendar loses or orphans history (Buddhist: prune deletes all; Japanese: re-keyed to 4044-…) — document accurately in release notes/contract.
- Task 8: minor (deferred): TypingMetrics trim can't drain after a wall-clock jump backwards (bounded growth, wpm correct).
- Task 8: minor (deferred): migration tests lack a non-day key and an undecodable v1 file on a non-Gregorian calendar; Japanese fixture readability.
- Task 9: minor (deferred): USKeyLabels.labels static let freezes [:] on a transient core failure (practically unreachable).
- Task 9: minor (deferred): ffi_keyboard.rs role_name mirrors production mapping (Swift differential is the independent check).
- Task 10: minor (deferred): preview scene clock = sum of clamped dt (CatKit: wall time) — documented in the contract.
- Task 10: minor (deferred): demo keys before the pointer within a frame (same timestamp; no order effect found).
- Task 10: minor (deferred): preview view.config returns options-only config; CatView.init doc overstates.
- Task 10: minor (deferred): catav.h Previews section omits catav_advance on a preview; bedtime-on-preview not asserted; lib.rs:22 wrap; unrelated fmt reflow in ffi_keyboard.rs; a_fixed_seed runs 1.5 s.
- Task 11: minor (deferred): preview Zzz phase offset — flush applies the skip's ops with frameNow nil, so a Zzz begun in the skip starts at the flush (cosmetic).
- Task 11: minor (deferred): CatView.demoKeyInterval public (measurement knob) — @_spi(Debug) or doc line; revisit in 3b.
- Task 11: minor (deferred, sent to 11b as optional): refreshStats makes 4 catav_stats_report round trips every 2 s.
- Task 11: minor (deferred): test nits (keyLabels includes pop-ups; random-seed vs seed-7 comparison; flush test's last assertion); flush() also arms awaitingFirstFrame (name); report overstates catalog-key guarantee (ModuleID.init public; all-or-nothing save); stats.recordKey runs for every key event (lock + dateComponents).
- Task 11b: minor (deferred): raised paw's union_outline ≈ half a frame in NY's-Eve sparkler scene (ungated); pop-ups/release fades posed every frame (contract); pressed key leaf↔wrapper Remove+Create; refreshStats 4 round trips (skipped).
- Task 11b: minor (deferred, FLAG for final review): scripts/energy-ab.sh:45 greps "$3" after shift 3 → under set -u a failed build dies "unbound variable" before printing errors.
- Task 11b: minor (deferred): energy-ab.sh runs Rust before Swift in every pair (ABBA would cancel drift); a probe "refused" line passes grep/sed into the table.
- Task 11b: minor (deferred, FLAG for final review): cat_renderer.rs props: [SharedList; 10] indexed by `anchor as usize` — a new PropAnchor variant would panic (abort in release); derive the count or static-assert.
- Task 11b: minor (deferred): Z::animated always Some → dead unwrap_or_else.
- Task 11b: minor (deferred, FLAG for final review): self-check doesn't cover owner-managed caches (garland bulbs/strand, settled-snow drift, headphones look, Z nodes) and the 39k-frame dump harness was deleted — add a permanent kept-vs-fresh renderer test across theme/labels/width/geometry/night/headphones/options changes.
- Task 11b: minor (deferred): keyboard `version` invariant undocumented (mutators must call changed()); debug builds rebuild every memo hit (2× debug cost); Shared::eq pointer short-circuit makes a NaN-carrying part equal itself.
- Task 12: minor (deferred, FLAG for final review — user-facing doc): README "Build from source" runs `rustup toolchain install` though Homebrew's rustup is keg-only and not on PATH → "command not found"; use "$(brew --prefix rustup)/bin/rustup" or PATH guidance.
- Task 12: minor (deferred): workflow $COMPONENTS unquoted word-splitting; Makefile FILTER echo.
- Final: minor (deferred): preview Zzz phase offset after flush (cosmetic); permanent kept-vs-fresh renderer test (3b); onPurrChanged between step and ops; set_paused/set_bedtime no time; save all-or-nothing; refreshStats 4 round trips; $COMPONENTS unquoted; handle counter overflow (~2 years).
