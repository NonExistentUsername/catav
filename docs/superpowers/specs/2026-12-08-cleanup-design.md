# Catav: a deep clean-up for newcomers (design)

*Status: draft for the user's approval · 2026-12-08. The user's words: "Let's investigate what is no
longer needed in the code and drop all dead code. Let's work towards improving README and code
readability and simplicity, while preserving our modular architecture for behavior." The user
chose "deep cleanup A+B" (A: clean-up; B: also untangle the big files). **[call]** marks Claude's
decisions, which the user can overrule.*

## 1. Intent

Catav 2.0.0 has just shipped on three platforms, and the user is about to share the repository
with the community. The code and docs still read like a port in progress: comments explain what
the deleted Swift engine did, tools guard a migration that is finished, 16,500 lines of plans
and hand-off notes sit beside the code, and a few files are too large to hold in one's head. The
goal is a repository a newcomer (a user, or a contributor) can read: the README for using Catav,
a short contributor guide and architecture note for changing it, and code whose comments say what
it does and why.

## 2. Goals, non-goals, anti-goals

**Goals**
- Remove dead code and everything that only served the Swift→Rust port.
- Comments, test names and docs say what the code does and why, in present terms; no references
  to deleted Swift files, finished plans ("Task N", "phase 4b", "Review Focus N", "map §").
- The README serves users; contributors get `CONTRIBUTING.md` and `docs/ARCHITECTURE.md`.
- The largest files and functions are split into focused pieces.

**Non-goals**
- New features, behavior changes, art changes, performance work (d-CPU stays a separate decision).
- Changing the behavior architecture: `BehaviorCatalog`, modules, activities, gestures, modes,
  props, stimuli/senses and ranks keep their shape; only comments and file-internal structure
  around them change.
- Re-recording the golden traces or snapshot hashes.

**Anti-goals (a failure even if it compiles)**
- Any change in what the cat does or draws: the 20 golden traces, `snap_hashes.txt`, the desktop
  UI goldens and the Mac's drawing parity must be byte-identical before and after.
- A clean-up that breaks the Mac app's C ABI (`catav.h`), the release workflow, the packages or
  data compatibility with 1.0.0 files (stats, settings, placement).
- Readability "improvements" that add indirection: macros or new layers to save a few lines.

## 3. Approaches

- **A. Clean-up only:** delete dead and port-only code, rewrite comments, reshape the README,
  prune the docs. Small, low-risk diff.
- **B. A, plus untangling the big files:** also split `catav-desktop/src/app.rs`, the cat
  renderer and other oversized files and functions. Larger diff; behavior proven unchanged by
  the guards in §5.

**The user picked A+B.**

## 4. What changes

### 4.1 Remove: dead code (from the surveys of 2026-12-08)
- `catav-shell`: `Policy::Mac` in `pacer.rs` (the Mac's rate comes from the display link) and its
  test uses.
- `catav-draw`: `make_rotation` in `display_list.rs` (test-only; move into the test or drop).
- `catav-core/tests/data/random_vectors.swift` (the generator of a fixture, referenced by nothing).
- `catav-snap/tests/harness.rs`: the tests that compare against recorded copies of the deleted
  `catsnap`'s lists (`scenario_list_matches_swift`, `gallery_list_matches_swift`,
  `SWIFT_ACTIVITIES`, `SWIFT_GALLERY_RULE`, `swift_cases`) and their data files
  `tests/data/{swift_scenarios,theme_defaults,gallery_rule}.txt`. **[call]** Replace them with a
  plain test that `--list` and `--list-gallery` print what the scenario and gallery tables hold.
- Swift: `KeyEvent.producesCharacter` (MacShell/Model/KeyEvent.swift), the unused `double`/`int`
  helpers in `AppSettings.init`, and the undocumented launch switches `-CatavAudioProbe` and
  `-CatavBacklightProbe` (Catav/App/AppDelegate.swift) with any code only they reach.
- Desktop: the "CatKit" comment in `ui/pane.rs` and the "phase 4b / Task N" comments.

### 4.2 Remove: tooling that only guarded the port
- `scripts/energy-ab.sh` and `make energy-ab` (A/B against the v1.0.0 Swift app). `make energy`
  and the Mac's energy probe stay (plain measurement).
- `scripts/check-no-swift-engine.sh` and its step in `make test`.
- `rust/PORTING.md`.

### 4.3 Keep (they guard behavior or compatibility), renamed where the name is port-era
- The golden traces (`catav-core/tests/fixtures/golden`, `make golden-record`), `snap_hashes.txt`
  and the regression test, `catav-snap compare` + `known_deviations.txt` + `make ca-parity` (the
  only check of the Mac's Core Animation drawing), the desktop UI goldens.
- Data-compatibility fixtures: `stats_swift.json`, the MacShellTests `*MatchCatKit*` recordings
  (≈1.7 MB), the float round-trip, settings-key, theme and placement JSON tests. **[call]** Rename
  files, tests and comments to say what they protect ("files written by 1.0.0"), not where they
  came from; no content changes.
- `random.rs` and `math.rs` keep their exact algorithms (changing them would change the traces);
  their docs say "deterministic, pinned by the golden traces" instead of "Swift-identical".
  `rust/clippy.toml` keeps its float-method bans with that reason.
- Dev aids that stay and get documented in `CONTRIBUTING.md`: `-CatavDemo`, `-CatavSnapshotUI`,
  `-CatavEnergyProbe`, `-CatavLayerSnap`, `make snap`, `make draw-bench`, `make icon`,
  `scripts/make-readme-gif.sh`, `scripts/subset-fonts.sh`, `.github/actionlint.yaml`.

### 4.4 Rewrite: comments and names
- The 157 module docs that only name the old Swift file (`//! \`Modules/…/X.swift\`.`) become a
  one-line statement of what the module is for, or are removed where the module name says it.
- About 430 source and 280 test comment lines that explain Swift equivalents: rewrite to say what
  the code does; keep a reason only where an ordering or a numeric choice must stay as it is
  (then the reason is "the golden traces pin it", not "Swift does it").
- Test names `*_matches_swift`, `*catsnap*`, and test-module docs citing `CatKitTests/*.swift`:
  rename to the behavior they check.
- Comments that cite plan documents (`Review Focus N`, `phase N`, `Task N`, `map §`, `spike §`):
  state the reason inline. Where a comment points to one of the five docs that code references
  (§4.6), fold the needed substance into the comment.

### 4.5 Untangle: large files and functions (B)
Same behavior, smaller pieces; each split keeps public APIs unless a name only existed for the
port.
- `rust/catav-desktop/src/app.rs` (1,894 lines): split into the winit event handler, the `Cat`
  (its 236-line `Cat::new` broken into named steps), the `Probe` and `Timing`.
- `rust/catav-draw/src/render/cat_renderer.rs` (1,625 lines): split by part (body, face/eyes,
  paws/keyboard, …); `look_parts` (~162 lines) and `draw_eyes` (~135) broken up.
- `rust/catav-snap/src/scenarios.rs` `named` (~320 lines): one short function per scene family,
  or a table; the scene list and every frame stay identical.
- `rust/catav-desktop/src/ui/host.rs` (888) and `keys/{linux,windows}.rs` (~790/760): split where a
  natural seam exists.
- **[call]** `catav-snap/src/compare.rs`'s hand-written JSON writer/parser (~200 lines) becomes
  `serde` + `serde_json` (already in the workspace's lock file, MIT/Apache).
- Left as they are, by judgment: long art functions whose length is drawing data (the scarf, the
  hat, the tea mug, `CatTheme::palette`), the `Renderer` façade over `CatRenderer`, the FFI
  setters (a macro would read worse), test-only `pub` items that integration tests need.
  Functions in the behavior architecture (e.g. `mode_tree::ranked`) only change if a split reads
  clearly better and touches nothing but that function's body.

### 4.6 Docs
- **README.md** (now 279 lines) for users: the pitch and GIF, Install (the Linux keyboard rule
  explained once), Using it (one section for all platforms, platform differences inline),
  Privacy, License, and a short "Contributing" pointer. Target: well under 200 lines.
- **CONTRIBUTING.md** (new): build from source on each platform, `make test` and what it runs,
  the guards and how to re-record them on purpose, adding a behavior (moved from the README),
  developer switches and debugging, releasing (moved from the README).
- **docs/ARCHITECTURE.md** (new, short): the crates and the Mac shell and how they fit; the
  behavior architecture (catalog, modules, activities/gestures/modes, props, senses, ranks); how
  a frame flows; where the safety nets are.
- **docs/superpowers/**: **[call]** delete the history (finished plans, notes and specs of phases
  1–5); git history keeps it. First fold what the five code-referenced notes say into the
  comments that point to them (`plans/2026-12-03-mac-on-rust.md`,
  `notes/2026-12-03-mac-backend-study.md`, `notes/2026-12-04-password-fields.md`,
  `notes/2026-12-03-mac-energy.md`, `notes/2026-12-04-wine-wakeups.md`). Keep this design and
  its plan while the work runs.
- **The tests that read the README** follow its new layout but keep checking the same facts
  **[call]**: `scripts/tests/docs.test.sh` (every release asset named in the Install section and
  the release notes) must find the section's end by a heading that exists, and fail if it
  doesn't, rather than silently reading to the end of the file; `rust/catav-desktop/tests/
  ui_welcome.rs` keeps finding the Linux keyboard-access commands and the warning sentence
  ("Every program you run can then read and type keys…"), which stays word for word because the
  first-run window shows the same text. These tests are not "behavior" in §5's sense; updating
  their anchors is allowed, weakening what they check is not.
- The README drops its links to the deleted notes (password fields, energy) and the
  `make energy-ab` / 1.0.0 energy text; `CONTRIBUTING.md` or `docs/ARCHITECTURE.md` carries any
  substance still worth having.
- **End state of `docs/superpowers/`** **[call]**: only this design and its implementation plan,
  as the record of the clean-up; everything else there is gone.

## 5. Constraints and proof

- **Behavior byte-identical:** the golden traces, `snap_hashes.txt`, the UI goldens and the
  Mac's MacShellTests fixtures pass unchanged, without re-recording. `make ca-parity` gives the same
  result before and after (run before the first change and at the end).
- **Mac:** `make test` green (Swift tests, clippy, Rust tests, script tests); the C ABI unchanged
  (`catav.h` identical).
- **Windows and Linux:** the desktop crate builds and its tests pass on both; locally via the
  Docker images in `.superpowers/desktop-verify/` (Linux, and the Windows cross-build) where
  possible, and finally on GitHub: CI now runs only inside a release, a `release-test/**`
  rehearsal or by hand, so the work ends with one rehearsal push the user types.
- **Sizes:** the size budgets still pass (a clean-up shouldn't grow anything).
- **Process rules:** TDD where behavior-bearing code is written (new tests for replaced test
  harnesses come first); the existing rules hold: never push, tag or publish; commit messages
  carry no attribution lines; no personal details; Docker hygiene (never prune others' data,
  never stop Docker Desktop).

## 6. Left to the builder

The exact split boundaries and new file names, the order of the work, how to batch the comment
rewrites, and the wording of the new docs — all within §2's anti-goals and §5's proof.
