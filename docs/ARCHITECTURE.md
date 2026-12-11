# How Catav fits together

The cat lives in Rust, in one Cargo workspace under `rust/`. Two shells put it on screen: a SwiftUI app on the Mac, and one Rust program on Windows and Linux. To build, test and change it, see [CONTRIBUTING.md](../CONTRIBUTING.md).

```text
  Mac                                         Windows and Linux

  Catav        the app: menu bar, Settings,   catav-desktop   the program: window, tray,
    |          event tap, sensors               |             Settings, key readers, sensors
  MacShell     Swift framework: the bridge,     |
    |          Core Animation's LayerExecutor   |
  catav-ffi    the C interface (catav.h)        |
    |                                           |
    +----------------> catav-shell <------------+   app logic both shells share
                           |
                       catav-draw                   the art: display list, raster, layer ops
                           |
                       catav-core                   the cat: brain, behaviors, animator

  catav-snap   renders scenes to PNGs, holds them to hashes, checks the Mac's drawing
```

Each line down is "calls". `catav-ffi` and `catav-desktop` also use `catav-draw` and `catav-core` directly, and `catav-snap` uses those two.

## The crates and the Mac shell

- **catav-core** (`rust/catav-core/`): the cat, with no platform code, no I/O and no threads; the shell passes the time in. A `Cat` is a `CatBrain` that decides and a `CatAnimator` that moves. A `CatSession` puts a `Cat` on a clock and adds the key entry point (the pause rules, the pop-up text), the pointer and bedtime. It also holds the keyboard geometry (ANSI, ISO, JIS), the arm IK, the typing statistics (without their file) and the placement math.
- **catav-draw** (`rust/catav-draw/`): the art, as code. The renderer turns a pose, the pressed keys and the props into a `DisplayList`, a tree of groups and shapes shaped like a Core Animation layer tree. `raster` paints it with tiny-skia (Windows, Linux, catav-snap); `layer_ops` diffs it into an op stream for the Mac. Props are drawn by a `PropArt` each, under `rust/catav-draw/src/props/`.
- **catav-shell** (`rust/catav-shell/`): what both shells need around the cat, still with no OS code. `CatDriver` steps a live cat or a Settings preview on the shell's clock and draws each step. It also has Settings' forms generated from the catalog, settings checked against it, the statistics, the polled senses (`SenseLoop`), the local time and the time zone's city, keycap labels, frame pacing, the password-field gate and the hide shortcut.
- **catav-ffi** (`rust/catav-ffi/`): the C interface the Mac app calls, declared by the hand-written `include/catav.h`. It marshals C values and JSON over `catav-shell`, keeps the layer diff, and never panics on any input.
- **catav-desktop** (`rust/catav-desktop/`): the Windows and Linux program. A winit event loop and frame loop; the cat's window (a layered window on Windows, a 32-bit ARGB X11 window on Linux); the key readers; the password-field watcher (UI Automation, AT-SPI); the tray, the hide shortcut, Open at login and one instance per person; the settings files; Settings, the statistics and the first-run window in egui, painted by the CPU raster; the senses (idle time, local time, battery, headphones); and the CPU probe.
- **catav-snap** (`rust/catav-snap/`): renders scripted scenes (idle, typing, each activity and prop, every Settings preview) into PNG frames or op streams, and compares the Mac's drawing with its own.
- **MacShell** (`MacShell/`, a static framework): the Mac's Swift side on the core. `CatView` drives the cat each display-link frame; `LayerExecutor` turns op streams into `CALayer`s; the bridge, settings, statistics, senses and placement wrap the C calls.
- **Catav** (`Catav/`, the app): the menu bar, Settings and onboarding in SwiftUI, the event tap and the permission flow, the floating panel, the sensors (video, sound, battery, headphones, the keyboard backlight), the purr, and the developer probes.

The other folders: `MacShellTests/` (the Mac's Swift tests and their recorded fixtures), `packaging/` (the Linux udev rule, desktop entry and package scripts, the Windows installer's WiX source and icon, the AUR recipe), `scripts/` (building, packaging, releasing and the checks, with their own tests in `scripts/tests/`), `.github/` (CI, the release workflow and the release notes) and `docs/`.

## The behavior architecture

Everything the cat can do is declared in one `BehaviorCatalog`, built once from modules and checked as a whole. The brain, the animator and Settings all read it.

- **Modules.** Each feature is a `BehaviorModule` in a folder of its own under `rust/catav-core/src/modules/` (sleep, popcorn, christmas, routines, …). `CoreModule` is the cat itself and is always on. A module registers its parts into a `CatalogBuilder`, in any order, and the builder reports every problem together. A module also declares its switch, its options and its ▶ previews, which Settings shows with no UI code. `BehaviorCatalog::standard_modules` lists the modules the cat ships with.
- **Modes.** The state the cat is in (idle, typing, asleep, watching a video, …), as a tree of `ModeSpec`s. A child mode inherits its parent's traits (pose, gaze, activities, status text, frame rate) unless it lists its own. Each mode lists its entries: a condition, and a rank.
- **Ranks.** Each tick the brain takes the highest entry open from the current mode whose condition holds. Entries sit in priority bands, from the top: being carried, privacy (eyes covered at a password), a command (Nap Now), attention (petting), wellbeing (the break nudge), work (typing), rest (sleep), ambient moods, and the idle fallback. Within a band, a `Rank` names the moods an entry beats and yields to, and the catalog refuses two entries it can't order.
- **Activities and gestures.** An `Activity` is something the cat does by itself (a wash, a stretch, a meal), picked by weight while its mode lets it. A `Gesture` is a one-off reaction (a startle, a stamp on Save), returned by a `ReactionRule`. Ambient reactions spend from an attention budget, so the cat is never needy. Both play a clip: keyframes on the pose's channels.
- **Senses.** The shell sends a `Stimulus`: a key, the pointer, a video starting, the battery's level. A stimulus never carries typed text. `Projection`s keep the `BrainFacts` current from stimuli and time, and conditions only read the facts. A module keeps its own state as facts. Random choices come from the cat's seed, never from the time.
- **Props.** A `Prop` is something the scene shows because of the facts: the popcorn bucket, the Santa hat, snow, the garland. The core says whether it shows, how full it is and which look it has; `catav-draw` draws it.
- **Layers.** The animator runs the catalog's `AnimationLayer`s in order each frame (the mode's pose, clips, breathing, blinks, gaze, tail, paws, …) to build the `Pose`.
- **Switches** are filters. A module that's off has its entries, activities, rules and props hidden, while its projections keep running, so turning it back on resumes. A feature the computer can't serve (popcorn, music and the backlight on Windows and Linux) reads as off.

## A key press, from the OS to a frame

**On the Mac:**

1. The listen-only event tap (`Catav/Input/KeyboardMonitor.swift`) hands each key down, key up and modifier change to `AppModel`, which passes it to the statistics and to `CatView`.
2. `CatView` calls `catav_handle_key`. That reaches `CatDriver::handle_key` (catav-shell), then `CatSession::handle` (catav-core). The character is kept only for the key pop-up; the brain gets the key as a stimulus.
3. `CatBrain::receive`: the reaction rules, the key mirror (which paw goes to which key) and the activity engine see the stimulus, then each projection updates the facts.
4. At the next display-link frame, `catav_step` steps the session. The brain ticks (projections, the winning mode, activities, gestures, props), the animator builds the pose, and the renderer updates the display list.
5. `catav_layer_ops` returns what changed as an op stream, and `LayerExecutor` applies it to the layer tree in one transaction. An unchanged frame applies nothing.

**On Windows and Linux:**

1. The key readers in `rust/catav-desktop/src/keys/` take Raw Input records (Windows) or read the keyboards' evdev devices on a thread (Linux). `Keyboard` tracks modifiers and repeats and asks the OS for the key's text (`ToUnicodeEx`, xkbcommon).
2. `KeyFlow` keeps the keys and the password and lock watchers' messages in order through the password gate. A key that passes goes to the statistics and to `CatDriver::handle_key`; from there it goes as on the Mac (steps 2 and 3).
3. The frame loop calls `CatDriver::step` at the mode's frame rate: the brain ticks, the animator builds the pose and the renderer updates the display list, as in step 4. The driver says what changed; the window redraws only that region with `raster::render_region` and presents it.

## Where the safety nets are

- **The golden traces** (`rust/catav-core/tests/fixtures/golden/`): the cat's behavior tick by tick in 20 scenarios: mode, activity, gestures, paw commands and pose.
- **The module traces** (`rust/catav-core/tests/fixtures/golden-modules/`): each module's leaves, props, couplings and switches, tick by tick, with why the mode changed.
- **The catalog's own checks**, when it's built, and `rust/catav-core/tests/standard_catalog.rs` (the modules' order, Settings' order). `rust/catav-core/tests/preview_contract.rs` holds each preview to what it shows.
- **The snapshot hashes** (`rust/catav-snap/tests/snap_hashes.txt`): every pixel of every catav-snap scene.
- **The gallery hashes** (`rust/catav-snap/tests/gallery_hashes.txt`, with the palettes in `rust/catav-ffi/tests/fixtures/answers/palettes.json`): every gallery look's idle frames, and the palette each look resolves to.
- **Core Animation parity** (`make ca-parity`): the Mac's drawing against catav-snap's raster.
- **The desktop UI goldens** (`rust/catav-desktop/tests/golden/ui/`): Settings, the statistics and the first-run window, as PNGs.
- **MacShellTests' fixtures** (`MacShellTests/Fixtures/`): what 1.0.0 wrote and answered, so existing users' files keep loading.
- **The C header's test** (`rust/catav-ffi/tests/header.rs`): `catav.h` and the Rust side declare the same functions and types.
- **The answer logs** (`rust/catav-ffi/tests/fixtures/answers/`): what the Mac's answer tests asked the core and what it answered, replayed through the C ABI.
- **The script tests** (`scripts/tests/`): the packaging scripts, the version, the size budgets, and that the docs name only files and `make` targets that exist.
- **CI** (`.github/workflows/`): the tests on all three systems, each package installed and run in a clean image, the size budgets, the glibc floor and `cargo deny`.

What each one protects and how to re-record one on purpose is in [CONTRIBUTING.md](../CONTRIBUTING.md#the-guards).
