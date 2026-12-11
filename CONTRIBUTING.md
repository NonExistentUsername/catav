# Contributing to Catav

This file covers building Catav, running its tests, the guards that pin its behavior and drawing, adding a behavior, the developer tools, and making a release. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) shows how the pieces fit; read it first.

Two rules hold for every change. Nothing typed is ever kept, logged, printed or sent. And a change that isn't meant to change what the cat does or how it looks leaves every guard below passing, unchanged.

## Build from source

### Mac

You need Xcode 27.2, [XcodeGen](https://github.com/yonaskolb/XcodeGen) (`brew install xcodegen`) and Rust through rustup (`brew install rustup`). Homebrew's rustup isn't on your `PATH`, and the build finds it anyway. Install the toolchain `rust/rust-toolchain.toml` pins (Rust 1.92.0) once:

```sh
cd rust && "$(brew --prefix rustup)/bin/rustup" toolchain install
```

Then, from the repository's root:

```sh
make sign-setup   # once: creates a local "Catav Local Signing" identity (macOS may ask to allow keychain access)
make test         # the tests (below)
make run          # a Debug build, launched
make install      # a Release build into ~/Applications/Catav.app
```

The Xcode project is generated from `project.yml` and isn't committed: `make gen` writes `Catav.xcodeproj`, which you can open in Xcode (the `Catav` scheme). `make build` builds without launching (`CONFIG=Release` for a Release build), `make stop` quits the running app and `make clean` removes `build/` and the project. Xcode builds the Rust core itself: MacShell's pre-build step runs `scripts/build-rust.sh`, which builds `libcatav_ffi.a` (cargo only rebuilds what changed).

**Input Monitoring.** The first launch asks for it. macOS ties the permission to the app's signature: with `make sign-setup` done, rebuilds keep it; without it, builds are ad-hoc signed and you allow access again after each rebuild. Your builds and the releases share the bundle identifier `app.catav.Catav`, so after switching between them macOS may hold on to the other one's permission. Remove Catav from **System Settings › Privacy & Security › Input Monitoring**, or run `tccutil reset ListenEvent app.catav.Catav`, then allow it again. If the cat doesn't type right after you allow it, quit and reopen Catav.

### Windows and Linux

You need Rust through rustup, with the toolchain `rust/rust-toolchain.toml` pins (`cd rust && rustup toolchain install`). On Windows, rustup's default MSVC toolchain needs Visual Studio's C++ build tools. On Linux you also need `pkg-config`, `libxkbcommon-dev` and `libxkbcommon-x11-dev` (their Debian and Ubuntu names).

```sh
cd rust
cargo build --release -p catav-desktop
```

The program is `rust/target/release/catav-desktop` (`catav-desktop.exe` on Windows). On Linux, let it read the keyboards with the rule the packages carry, then log out and back in (the README's "Keyboard access on Linux" says what that grants):

```sh
sudo cp packaging/linux/70-catav-input.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=input
```

The desktop crate's portable parts also build and test on the Mac; the program itself runs only on Windows and Linux.

From the Mac the desktop crate also type-checks for both systems. Run `rustup target add x86_64-unknown-linux-gnu x86_64-pc-windows-msvc` inside `rust/` once, and `brew install llvm` for `llvm-rc`, which the Windows build script needs on `PATH` (put it there for that one command only). Then, in `rust/`:

```sh
cargo check --locked -p catav-desktop --target x86_64-unknown-linux-gnu
PATH="$(brew --prefix llvm)/bin:$PATH" cargo check --locked -p catav-desktop --target x86_64-pc-windows-msvc
```

## Tests

### `make test` on the Mac

It runs, in order:

1. `make gen`, then a build of the `Catav` scheme for testing (its log is `build/test-build.log`).
2. MacShellTests, through `scripts/run-tests.sh` with `xcrun xctest`, which needs no Developer Mode (`build/test.log`). `make test FILTER=LayerExecutorTests` runs one suite and skips the next two steps; the script's header lists the forms `FILTER` takes.
3. `make rust-test`: `cargo clippy --all-targets -- -D warnings`, which is the only place the float rules in `rust/clippy.toml` are enforced, then `cargo test` for the whole workspace.
4. `scripts/tests/run.sh`: the script tests.

Run `cargo fmt` in `rust/` before you commit.

### On Windows and Linux

What CI runs there:

```sh
cd rust
cargo clippy -p catav-desktop --all-targets -- -D warnings
cargo test -p catav-core -p catav-draw -p catav-snap -p catav-shell -p catav-desktop
```

On Linux, also `scripts/tests/run.sh`. A few tests run only on macOS: the golden traces' exact comparison (elsewhere they compare within 1e-9), the snapshot hashes and the text checked against Core Text. A few desktop tests need an X server or a session bus, and say so when they skip.

## The guards

Catav's behavior and drawing are pinned by recorded references. When one fails, something changed that may not have been meant to: find out why first. Re-record a reference only when moving it is the point of your change (the cat behaves differently on purpose, a drawing is redrawn), and say so and why in the commit message.

- **The golden traces** (`rust/catav-core/tests/fixtures/golden/`, checked by `rust/catav-core/tests/golden.rs`): the cat's behavior tick by tick in 20 scenarios: its mode, the activity it starts, its gestures, its paw commands and its pose. Byte-identical on macOS. Anything that changes a random draw changes them, such as a new weighted activity or a reordered module list. To re-record, run `make golden-record` on macOS; with `CATAV_GOLDEN_OUT=<dir>` it records into another folder, so you can compare first.
- **The module traces** (`rust/catav-core/tests/fixtures/golden-modules/`, checked by `rust/catav-core/tests/golden_modules/main.rs`): each tick's golden-trace line, recorded with decision tracing on, followed by the props the cat shows (fill and variant) and why its mode changed or a request woke it. The scenarios are the leaves, props and couplings the golden traces don't reach, the break nudge, each switchable module switched off and on, and the desktop's catalog. Byte-identical on macOS. Anything that changes a random draw moves them too. Each scenario names what it must show, and recording refuses one that misses it or doesn't trace the same three times. To re-record, run `CATAV_RECORD_MODULE_TRACES=1 cargo test -p catav-core --test golden_modules <test-name filter>` in `rust/` (for example `leaf_`); with `CATAV_MODULE_TRACES_OUT=<dir>` it records into another folder, so you can compare first.
- **The snapshot hashes** (`rust/catav-snap/tests/snap_hashes.txt`, checked by `rust/catav-snap/tests/regression.rs` on macOS): every frame of every catav-snap scene at 140 pt, without text, bit for bit. `make snap SCENARIO=<name>` renders one scene's frames as PNGs into `build/snaps/`, for you to look at. When a change is meant to move pixels and `make ca-parity` still passes, re-record from `rust/` with `CATAV_RECORD_SNAPS=1 cargo test -p catav-snap --test regression`. A hash that changes when no pixel was meant to move is a regression or nondeterminism to find. A new activity or preview is a new scene, so its frames show as not recorded until you check them with `make ca-parity` and re-record.
- **The gallery hashes** (`rust/catav-snap/tests/gallery_hashes.txt` and `rust/catav-ffi/tests/fixtures/answers/palettes.json`, checked by `rust/catav-snap/tests/gallery.rs` on macOS): what each of the gallery's 14 looks draws (the `idle` scene's frames 01, 03, 05 and 07 at 140 pt, without text, bit for bit) and the palette each resolves to. Re-record the hashes with `CATAV_RECORD_SNAPS=1 cargo test -p catav-snap --test gallery every_gallery_look` when pixels are meant to move and `make ca-parity THEMES=gallery` passes; re-record the palettes with `CATAV_RECORD_ANSWERS=1 cargo test -p catav-snap --test gallery` only for a change meant to alter a color.
- **The desktop UI goldens** (`rust/catav-desktop/tests/golden/ui/`): the Windows and Linux windows as PNGs (Settings' tabs, the statistics, the first-run steps, and a fixed scene of the CPU raster), painted with the bundled fonts, so the same PNGs hold on every system. A frame passes within 1/255 a channel on 99.9 % of its pixels; one that doesn't is kept in `rust/target/tmp/ui-actual/`. To re-record, run `CATAV_RECORD_UI=1 cargo test -p catav-desktop --test ui_settings` in `rust/` (or `--test ui_stats`, `ui_welcome`, `ui_raster`).
- **Core Animation parity** (`make ca-parity`): the Mac draws the cat with Core Animation from an op stream, and this holds that drawing to catav-snap's own raster with the parity metric, text left out. It takes `SIZES="140 240"`, `ONLY=<globs>`, `THEMES=gallery` and `JOBS=<n>` (`scripts/ca-parity.sh` explains them); frames that miss get a sheet of the reference, the drawing and their difference in `build/parity/ca/diff/<size>/`. There's nothing to re-record: both sides are drawn fresh. A frame that must miss the metric is listed with its ceiling in `rust/catav-snap/tests/known_deviations.txt`; the metric itself is never loosened.
- **MacShellTests' fixtures** (`MacShellTests/Fixtures/`): the files Catav 1.0.0 wrote (its preferences, statistics and portraits) and the answers it gave (keyboards, the catalog, placement, typing speed), which MacShell must still read and match, so people's existing files keep working. They were recorded from 1.0.0 as released and can't be recorded again: 1.0.0's code is gone. Never edit them.
- **The answer logs** (`rust/catav-ffi/tests/fixtures/answers/`, checked by `rust/catav-ffi/tests/answers.rs`): what MacShellTests' answer tests asked the core and what it answered (bedtime and senses, placement, full screen, typing speed, recorded days, keyboards), as logs of C calls, replayed through the C functions the Mac calls. The seven logs (`*.calls.zlib`) were recorded once by `scripts/baseline/mac/record-answers.sh` (with `CATAV_CALL_LOG`) and are never recorded again to make a change pass: a mismatch is a regression to find. The two files beside them, `catalog_mac.json` and `desktop_form.txt`, were recorded from the core and are held the same way, but are re-recorded deliberately with `CATAV_RECORD_ANSWERS=1 cargo test -p catav-ffi --test answers the_` when a change is meant to alter the catalog or the Settings form. A catalog inside a log is checked against `catalog_mac.json`, so that re-recording never breaks a log.
- **The C header** (`rust/catav-ffi/include/catav.h`): written by hand; `rust/catav-ffi/tests/header.rs` fails unless it declares exactly what `rust/catav-ffi/src/` exports. Change both together.
- **The script tests** (`scripts/tests/`): the packaging, version, size-budget and AUR scripts, and the docs. `docs.test.sh` checks that every file a release publishes is named in the README's Install section and in `.github/release-notes.md`. `references.test.sh` checks that every `scripts/…`, `rust/…` and `docs/….md` path and every `make` target the docs, the Makefile, the workflows and the sources name exists. `port-words.test.sh` checks that the sources describe what the code does, not the Swift code it was ported from. A line that must name Swift or a Swift file for a present-day reason (the oracle script `cg_refs.swift`, say) ends its sentence with `port-words: ok` and the reason.
- **CI** (`.github/workflows/ci.yml`) runs only inside a release, for a rehearsal push to a `release-test/<name>` branch, or by hand: `gh workflow run CI --ref <branch>`, or **Run workflow** on the Actions tab. It runs the Rust tests and the UI goldens on macOS, Windows and Linux, and builds the desktop app on Ubuntu 22.04 (the glibc 2.35 floor) and on Windows. It smoke-runs the app under Xvfb, installs and runs every package in clean Ubuntu, Debian, Fedora and Arch images, and installs, upgrades and uninstalls the `.msi`. It also checks the size budgets (`scripts/check-sizes.sh`) and `cargo deny check` (`rust/deny.toml`), and runs a render-cost bench that doesn't gate and measures the app's CPU, report-only (`scripts/cpu-measure.sh`).
- **Op-stream identity** (`scripts/ops-identity.sh <rev>`) builds `catav-snap` at `<rev>` (in a throwaway worktree) and from the working tree, uncommitted files included, renders every scene `catav-snap --list` names at `--size 140`, and compares the op streams (`.ops` and `.text.json`) byte for byte. The outputs stay in `build/ops-identity/ops-rev` and `ops-work`. A refactor of the drawing must leave it passing against `main`; a difference is found, never re-recorded.
- **The Mac path's allocations** (`make perf-check`) runs draw-bench's `mac` rows for idle, typing and asleep five times and takes, per scene and size, the most allocations per frame in step, apply and diff; any count above `rust/catav-draw/benches/perf-baseline.txt` fails. The µs/frame medians are printed, never gated. A decrease passes as `LOWER`: run `scripts/perf-check.sh --record` and commit the new baseline with the change that made it. An increase is a regression to find, not a number to record.

## Adding a behavior

A behavior is a module: a folder under `rust/catav-core/src/modules/` (declared in its `mod.rs`) with one `BehaviorModule` that registers its parts. `rust/catav-core/tests/extensibility.rs` builds a whole one, `ZoomiesModule`, in a few dozen lines; `modules/break_reminders/` is a small real one and `modules/popcorn/` a big one. A module gives an `id`, a `title` and `summary` for Settings, its `settings`, and a `register` that adds its modes, activities, projections, reaction rules and props to a `CatalogBuilder`. Where its words name the computer ("this Mac") or its keys (⌘C), `settings_on` and `previews_on` give the Windows and Linux wording.

Add the module to `BehaviorCatalog::standard_modules` and, if it has a switch, give it a place in `SETTINGS_RANKING` (Settings › Behavior's order; a test fails without one), both in `rust/catav-core/src/behavior/standard_catalog.rs`. Parts can be registered in any order. `CatalogBuilder::build` checks them all at once and reports every problem together (`CatalogBuilder::problems` lists them): moods in a band left unordered, missing clips, unknown parents, a layer anchored to a layer that isn't there. The parts, each one declaration:

- **A mode** (a state the cat is in): `catalog.add_mode(ModeSpec::new(MY_MODE).with_parent(Mode::AWAKE).with_traits(…).with_entries(…))`. Traits (`UsesPose`, `UsesGaze`, `UsesActivities`, `StatusText`, `FrameRatePreference`, …) are listed only where they differ from the parent. Each `Entry::ranked(when, rank)` says when the cat moves into the mode, and where it ranks among the moods it competes with (`Rank::REST.above(&[Mode::ASLEEP])`; see the bands below); `with_from(&[…])` limits the modes it enters from.
- **A condition**: `When::new("Name", |facts, t| …)`, a pure read of the facts, or a type of its own that implements `Condition`.
- **An activity** (something the cat does by itself) or **a gesture** (a one-off reaction): `Activity::new(name, weight, sleepy_weight, clip)` (`.with_wakes(true)` to wake the cat) or `Gesture::new(name, clip)` owns its clip, `ClipSpec::new("name", mirrors_randomly, |anchors| Clip::new(duration, keys))`, its keys `ClipKey::new(t, &[(PoseChannel::EarL, -0.3)])`, with `.looping()` and `.with_markers(…)`. Weighted activities are picked at random while resting, so a new one changes every later draw and the golden traces: check, then `make golden-record`, and say so in the commit. Activities with weight 0 only play when a mode's strategy or a request picks them.
- **A sense**: a `Stimulus`, a `Fact` (with an `initial` value, read as `facts.fact::<MyFact>()` and kept with `facts.set_fact(…)`) and a `Projection` that keeps it (`catalog.add_projection`). A module keeps its own state this way, and projections also hear `ActivityStarted`, the cat's own actions. Random choices come from `facts.random(module, draw, range)` with a draw counter kept in your fact, never from the time, so a cat with a given seed behaves the same whenever its clock started.
  - **On the Mac**, the app sends a stimulus with `catView.receive(…)`, by the name it has in `rust/catav-ffi/src/stimulus.rs` (its Swift mirror is in `MacShell/Model/Stimuli.swift`). A sensor the app polls is declared once as a `PolledSense` on its `SenseLoop` (`AppModel.makeSenses()`: when it's wanted, how often to read, what to send on a change and when it stops being wanted). Swift code that names a module (`settings.isOn(BatteryModule())`, say) needs it declared in `MacShell/Settings/StandardModules.swift`; its title, options and previews still come from the catalog.
  - **On Windows and Linux**, the program sends it with `CatDriver::receive`. A polled sensor is a `PolledSense` on catav-shell's `SenseLoop` (`catav_shell::senses::battery_sense` is one), read in `rust/catav-desktop/src/senses/`. A feature the program can't sense yet goes in `Desktop::unavailable`, and Settings shows it as not available.
- **A reaction rule**: a `ReactionRule`, added with `catalog.add_reaction(…)`; it reads facts and returns a gesture.
- **A prop** (anything the scene shows because of the facts: an object, weather, light): a `Prop`, added with `catalog.add_prop(…)`, whose `state(facts, t)` returns how full it is, or `None` while it's hidden, and whose `variant(facts, t)` picks a look (a color set, a light mode; 0 by default). Its drawing is a `PropArt` under `rust/catav-draw/src/props/`, registered by its `PropID` in `PropArtRegistry::standard()` (`render/prop_layers.rs`; a test fails for a prop without one). It is made from a `PropScene` (the layout, the keyboard's outline and each key's rect; made again when the keyboard layout changes), and each `draw` returns its parts, each on a `PropAnchor`:
  - `Backdrop`: behind the whole cat.
  - `Scene`: beside it, under the keyboard.
  - `OnKeyboard`: on the keyboard, under the paws.
  - `Head`, `LeftEar`, `RightEar`: following the head and ears.
  - `Neck`: in place of the theme's scarf or bow tie.
  - `LeftPaw`, `RightPaw`.
  - `Foreground`: over everything.

  A drawing animates from `PropPose::clock`, returns the same parts at the same anchors every frame, and may light the keyboard by returning `lighting` (a backlight level and keys lit in a color).
- **Waking the cat**: a module that needs a sleeping cat (a routine, a countdown) adds its id to `facts.wake_calls` from its projection, while it's on, and lets its own mode (in the `REST` band, ranked above `Mode::ASLEEP`) take over. Nap Now outranks every call.
- **Hiding**: the pose channel `duck` (0…1; `PoseChannel::Duck` in a clip) lowers the cat behind the keyboard, cutting it off at the keyboard's top edge.
- **A layer** (a new kind of motion): an `AnimationLayer`, added as a `LayerSpec` with `catalog.add_layer_before(spec, "paws")` or `add_layer_after`, naming the layer it goes beside. A layer hears clip starts, markers and ends in `clip_event`; a clip lists `ClipMarker`s (named moments) for it.
- **A preview**: return `previews()` from the module, each a `BehaviorPreview` (a setup on top of the person's options, scripted `PreviewStep`s, a skip over the wait and the `PreviewTarget`s the scene shows). Settings adds its ▶ with no UI code, `make snap SCENARIO=preview:<module>.<id>` renders it, and `rust/catav-core/tests/preview_contract.rs` holds it to what it shows. The preview's cat runs only its own feature, with a fixed seed.
- **An option**: a `SettingKey<bool>` or `SettingKey<f64>` with a default, listed in `settings()` as a `SettingSpec` (`toggle`, or `number` with a `SettingKind`: a choice, a slider, a time of day), shown always, only while a toggle is on (`with_shown_when`), or only for one choice (`with_shown_when_equals`). It appears in Settings › Behavior under the module's switch with no UI code, and is stored under `catav.<module>.<key>` (the switch under `catav.<module>.on`; only values the person changed are stored). Read it in a condition or strategy as `facts.config.modules.get(MyModule::FAST)`; the example's strategy pauses between zooms unless `FAST` is on, and `a_module_reads_its_option` sets it with `config.modules.set(ZoomiesModule::FAST, true)`.

Switches are filters. A module's switch (`BrainConfig::modules`, on by default unless its `enabled_by_default` is false) hides its modes' entries, activities, rules and props while it is off, and the cat goes on without it; its projections keep running, so turning it back on resumes. Only `CoreModule` can't be switched off.

Bands (`Priority`, and `Rank` to order within one), from the top: `PHYSICAL` 900 (being carried), `SAFETY` 800 (eyes covered at a password), `COMMAND` 750 (Nap Now, a command from the person), `ATTENTION` 700 (petting), `WELLBEING` 600 (break nudge), `WORK` 500 (typing), `REST` 400 (sleep), `AMBIENT` 300 (drowsy and other moods), `FALLBACK` 100 (idle). Within a band, an entry says which moods it beats and which it yields to, `Rank::REST.above(&[Mode::ASLEEP]).below(&[Mode::WATCHING_VIDEO])`, and the tree numbers each band's entries from its base upward (+10, +20 …, never past +40). Two entries in one band with no order between them are reported when the catalog is built ("routine and watchingVideo (band 400): say which wins"), so a new mood's author is told exactly which moods to weigh it against. Name every mood in the band you compete with directly, so a catalog without one of them (its module left out) still orders the rest. A relation to a mood the catalog doesn't have is moot. Tests and benchmarks may still give a fixed number (`Entry::new(when, Priority::AMBIENT - 40)`), outside a band's ranked range (the base to +40); one inside it is reported, since it would move whenever the band's numbering changes.

Reactions in the ambient band (`AMBIENT` ± 50) or lower are rate-limited by the attention budget: none while the person types, at most three in a burst, then one every 20 s. So a large set of behaviors can't make the cat needy.

Behavior tests read best with `TestCat` (`rust/catav-core/tests/support/test_cat.rs`): say what happens and when (`press`, `r#type`, `stroke`, `pointer`, `send`, `nap`, `play`), `run(end)`, then check `mode`, `gestures`, `started_activities` or `pose`.

## Developer switches and debugging

### The Mac app

Launch arguments for a Debug or Release build, for example `make run ARGS="-CatavDemo typing"`, or:

```sh
build/DerivedData/Build/Products/Debug/Catav.app/Contents/MacOS/Catav -CatavDemo typing
```

- `-CatavDemo typing`: the app types a pangram loop at about 80 WPM through the real input path. Use it to check animation and energy.
- `-CatavDemo sleep`: the cat falls asleep after 20 s of no input.
- `-CatavSnapshotUI <dir>`: renders the menu, Settings and onboarding screens to PNGs (light and dark), then quits.
- `-CatavEnergyProbe <preset>`: what `make energy` runs. It shows the cat in a floating panel (Large, bottom-left), prints the app's CPU and WindowServer's over 30 s after a 10 s warm-up, then quits. It reads and writes no settings.
- `-CatavLayerSnap <ops-dir> <png-dir>`: what `make ca-parity` runs. It draws catav-snap's op streams with the Core Animation backend into PNGs, then quits.
- `CATAV_CALL_LOG=<dir>` (an environment variable, not a launch argument; Debug builds only, and only when MacShellTests run under the test runner (`xctest`): the app never logs, even a Debug build with the variable set): every C call of MacShell's `CoreQuery` and `RustStats` is appended to `<dir>/<CATAV_CALL_LOG_TEST, or calls>.json`, with its arguments and result. For a key event that is its code, modifiers and time, as the answer tests send them, and its characters as their kind only. It exists to record the answer logs.

### The Windows and Linux program

`catav-desktop --help` lists its options:

- `--probe <preset>` (`idle`, `asleep`, `idle-christmas` or `typing`): the cat at the Large size with the preset's settings, reading and writing none. After a 10 s warm-up it measures its own CPU over 30 s (`--seconds <n>` for another length), prints `ENERGY <preset> catav X%` (% of one core), then `PROBE <preset> raster X%`, the raster's share of one core, and quits. `--screenshot <path>` saves the window's pixels as a PNG.
- With `--probe`, `--open settings` (or `stats`, `welcome`) opens that window as the cat starts and screenshots it; `--keep-open` keeps Settings open through the measurement, and `--preview <feature>` plays that feature's first ▶ scene.

### Debugging behavior

- `Cat::set_tracing(true)` (or `tracing` on a `Cat` in a test) records why the cat did what it did, frame by frame, in each frame's `output.decisions`: for example `mode idle → typing (500 KeyedRecently)`, `started groom`, or `held back nudge (by NudgeRule): budget`.
- `make snap SCENARIO=typing` draws a scene's frames into `build/snaps/` (`SNAPARGS="--size 240"` for another size). `rust/target/release/catav-snap --list` (built by `make snap`) names every scene: `idle`, `fallAsleep`, `popcorn`, `christmas`, `newYearFinale`, `action:groom`, `preview:<module>.<id>`, ….

### Other tools

- `make energy` measures real use on the Mac: the Release app runs each preset twice (`idle`, `idle-christmas`, `asleep`, `asleep-christmas`, `idle-newyear-waves`, `idle-backlight`, `typing`) without touching the installed app or any setting. `make energy PRESETS="idle typing"` runs some. It measures at the Large size, so a little above the README's figures, which are for the default size. Keep the Mac otherwise quiet, and compare runs made back to back.
- `make draw-bench` times the renderer per frame in a release build (idle, typing, asleep, Christmas and New Year, and the Mac's path). `CATAV_BENCH_ONLY=<prefix,…>` narrows it and `CATAV_BENCH_MAC=1` prints the Mac's path only. CI runs it on Linux and Windows without gating.
- `scripts/baseline/replay-2.0.0.sh` checks out v2.0.0 in a throwaway worktree, copies in the module traces, the answer logs' replay and the gallery test with today's fixtures, and runs them in check mode on macOS, so the recorded behavior is 2.0.0's too. Run it after recording any of them; a difference is ported in the copied test, never in the fixtures.
- `scripts/size-ledger.sh` appends the Release app's and its executable's sizes to `scripts/baseline/size-ledger.tsv`; each sub-project records a row when it ends; the desktop's sizes come from CI's `scripts/check-sizes.sh`.
- `scripts/cpu-measure.sh <catav-desktop>` runs the probe `CPU_RUNS` times (5) of `CPU_SECONDS` (30) for each of `CPU_PRESETS` (`idle asleep typing`) on Linux or Windows, and prints each run, the medians (the cycles figure on Windows) with the raster's share, and each median against its target (idle 3 %, asleep 1.5 %, typing 10 % of one core) and the no-regression limit (the first `scripts/baseline/cpu-ledger.tsv` row for that OS and preset, x 1.1 + 0.2 points). CI runs it for the CPU figures. `CPU_MODE=report` (the default) always exits 0; `CPU_MODE=gate` exits 1 when a median is over its target. `grep '^LEDGER' cpu.txt | cut -f2- >> scripts/baseline/cpu-ledger.tsv` records a run's rows.
- `make icon` draws the app icon (`scripts/make-icon.swift`) into `build/icon`. To change the icon, edit the script and copy the result over `Catav/Resources/Assets.xcassets/AppIcon.appiconset`; `scripts/make-ico.py packaging/windows/catav.ico` then packs the Windows icon from it.
- `scripts/make-readme-gif.sh` renders the README's GIF (`docs/images/catav.gif`) with Catav's own renderer (`rust/catav-snap/examples/readme_gif.rs`). It needs ffmpeg (`brew install ffmpeg`).
- `scripts/subset-fonts.sh` rebuilds the fonts the Windows and Linux program bundles (`rust/catav-draw/assets/fonts/`) from Noto Sans and Noto Sans JP: it downloads them, checks their SHA-256 and subsets them with fontTools. New fonts change the desktop UI goldens.
- `scripts/third-party-notices.py --target <triple> -o THIRD-PARTY-NOTICES.txt` writes the notices the downloads carry; CI runs it for each package. A crate that ships no license file takes the one committed under `scripts/licenses/`.
- Lint a workflow you change with [actionlint](https://github.com/rhysd/actionlint) (`brew install actionlint`, then `actionlint` from the repository's root). `.github/actionlint.yaml` tells it about the `xcode-27` runner label.

## Releasing

For the maintainer. A version tag starts `.github/workflows/release.yml`. It runs CI (which builds and install-tests every package), builds and signs the Mac DMG, then publishes every file on the Releases page, with `.github/release-notes.md` as the release's text: `Catav-<version>.dmg` (with its `.dmg.sha256`), `Catav-<version>-windows-x86_64.msi` and `.zip`, `catav_<version>-1_amd64.deb`, `catav-<version>-1.x86_64.rpm`, `catav-<version>-linux-x86_64.tar.gz`, `catav-bin-<version>-aur.tar.gz` and `SHA256SUMS.txt`. A tag runs the whole of CI first, so expect about 45 minutes. A new kind of file must be named in the README's Install section and in the release notes (`docs.test.sh` checks both).

**Once, for the Mac:**

1. Run `scripts/setup-release-signing.sh`. It creates the "Catav Release" signing identity (self-signed, 10 years) in your login keychain and a password-protected backup in `~/Catav-Release-Signing`, and writes the certificate's public fingerprint to `scripts/release-certificate.txt`: commit that file, and `make dmg` will refuse any release signed with another certificate. **Back the `.p12` and its password up somewhere safe.** Every release must be signed with this same identity: that's what keeps people's Input Monitoring permission across updates. Lose it, and everyone has to allow keyboard access again after the next release. (The script refuses to make a second identity.)
2. In GitHub › Settings › Secrets and variables › Actions, add `RELEASE_P12_BASE64` (the contents of `~/Catav-Release-Signing/RELEASE_P12_BASE64.txt`) and `RELEASE_P12_PASSWORD` (the password the script printed).

**Once, for the AUR:** make an account on aur.archlinux.org and add an SSH public key to it.

**For each release:**

1. Run `scripts/set-version.sh X.Y.Z`. It writes the version into `project.yml` (`CFBundleShortVersionString`), `rust/catav-desktop/Cargo.toml` and `rust/Cargo.lock`. Commit.
2. Optionally rehearse: push the commit to a branch named `release-test/<name>` (`git push origin HEAD:release-test/<name>`). It runs everything a release does, including the files and their `SHA256SUMS.txt`, and publishes nothing. Delete the branch afterwards (`git push origin --delete release-test/<name>`).
3. Tag and push the tag: `git tag vX.Y.Z && git push origin vX.Y.Z`. `scripts/check-version.sh` stops the run if the tag and the files' versions disagree.
4. Publish to the AUR. Download `catav-bin-<version>-aur.tar.gz` from the release, then:

   ```sh
   git clone ssh://aur@aur.archlinux.org/catav-bin.git
   tar -xzf catav-bin-<version>-aur.tar.gz --strip-components=1 -C catav-bin
   cd catav-bin && git add PKGBUILD .SRCINFO && git commit -m "catav-bin <version>" && git push
   ```

   The tarball holds `catav-bin/PKGBUILD` and `catav-bin/.SRCINFO` (`scripts/aur-files.sh` fills them from `packaging/aur/PKGBUILD.in`). The PKGBUILD's checksum is that of the release's own `catav-<version>-linux-x86_64.tar.gz`.

To build the Mac DMG on your own Mac: `make dmg` (it signs with "Catav Release" from your keychain), then find `build/Catav-<version>.dmg`. The Linux and Windows packages are made by `scripts/package-linux.sh` and `scripts/package-windows.sh`, which CI runs; each script's header says what it needs.
