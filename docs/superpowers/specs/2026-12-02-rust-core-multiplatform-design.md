# Catav: a Rust core, and Catav on Windows and Linux (design)

*Status: draft for the user's approval · 2026-12-02. The user's words: "Let's focus on building arch, ubuntu and windows versions of app, maybe you have some others in mind"; Linux keyboard access "Let's do A" (the packages grant it); "Let's go with full rewrite to Rust, do some refactoring to make it more flexible during rewrite, keep thing simple, keep in mind TDD, SOLID and KISS. Make this package small and cleanup after rewrite"; the Mac's interface "Let's do B" (Rust core; the Mac keeps its SwiftUI interface through a bridge). After the builder check: password fields "Detect password fields" (with key-letter pop-ups off by default on Windows/Linux); the art "Port today's cat". **[call]** marks Claude's decisions.*

## 1. Intent

Catav runs only on macOS today: a Swift app (`Catav`) on a Swift engine (`CatKit`, about 13,500 lines plus 7,100 lines of tests). The goal is Catav on Windows and the main Linux families, with one engine shared by every platform. The engine moves to Rust. Each platform keeps a thin shell for what only that platform can do: windows, menus, sensors, settings UI.

## 2. Goals, non-goals, anti-goals

**Goals**
- **One core in Rust:** brain, animation, every feature, the drawing of the cat and its props, settings specs, previews and stats logic. Used by all platforms.
- **The Mac** keeps its SwiftUI menu bar popover, Settings and native sensors, now on the Rust core through a C bridge.
- **Windows 10/11 and Linux** get a new Rust desktop app:
  - Debian family (Ubuntu, Debian, Mint): `.deb`;
  - Fedora: `.rpm`;
  - Arch: AUR;
  - Windows: installer and zip.
- **CI builds and tests every platform**, and the release workflow publishes every package.
- **Cleanup:** when the Mac runs on the Rust core, the Swift `CatKit`, its tests and `catsnap` are deleted.

**Non-goals**
- A redesign of behaviors or art. The rewrite reproduces today's Ink cat (the user: "Port today's cat"); a new design later is a change to the Rust drawing code.
- Mobile.
- Store distribution.
- Paid signing on any platform.

**Anti-goals**
- **Behavior drift:** the Rust core must reproduce the 20 golden traces byte for byte on macOS before the Mac switches.
- **Energy regression on the Mac:** the measured CPU budget must hold (§6).
- **Size:** big frameworks, web views or a GPU stack just for a 2D cat.
- **Privacy:** no typed text stored, logged or sent; no networking; on Linux, keyboard access is granted by the package (the user's choice "A") and documented.

## 3. Approaches

**The engine** (the user picked C):
- **A. Swift everywhere:** shares today's core as is. Swift's Windows/Linux tooling is younger, and the runtime adds about 30–40 MB.
- **B. Rust for Windows and Linux only:** two cores that drift apart.
- **C. One Rust core for all three, chosen:** the largest rewrite, made safe by the golden traces and tests as the parity oracle.

**The Mac's interface** (the user picked B):
- **A. All Rust:** one app, a Rust settings UI on the Mac too.
- **B. Rust core plus the existing SwiftUI shell, chosen:** native Mac polish, at the cost of two languages and a bridge.

## 4. Architecture [call]

A Cargo workspace at `rust/`, in four crates with one-way dependencies:

```
catav-core      no platform code, no I/O, no threads. Brain, animation, features (modules), keyboard
                geometry, settings specs, previews, stats logic. Deterministic from (seed, events, clock).
   ↑
catav-draw      the cat's art as a display list (paths, fills, gradients, transforms, opacity, per-layer
                ids), built from the core's frame and the theme; and a tiny-skia rasterizer for it.
   ↑                         ↑
catav-ffi (C ABI → Swift)    catav-desktop (Windows + Linux app)
```

**Boundaries:**
- **Plain values cross every boundary:** stimuli in; frames out. A frame is the mode, gestures, pose, props, pressed keys, lighting and decisions.
- **No callbacks into the core.**
- **Platform code implements small traits, owned by the shell, not the core:**
  - `KeyboardSource`;
  - `Sensor`, one per sense, polled by a Rust `SenseLoop`;
  - `Presenter`, which shows pixels in the window;
  - `Tray`.

**Refactoring during the port** (SOLID and KISS), each step covered by tests that pass before and after:
- **Modules are trait objects** with one `register` method, as today. Facts become a typed map keyed by type (`TypeId`). Ranks, wake calls and sense specs keep their designs (they're recent and tested).
- **No `CGFloat`, no `CALayer`, no Apple types in the core:** `f64` and plain geometry structs.
- **Art is data:** each part of the cat and each prop builds display-list nodes in a function of (pose, theme, scene). The current `CALayer` code becomes these functions.
- **Remove what only existed for Core Animation:** for example, layer-tree bookkeeping and transaction plumbing.
- **Bit-for-bit randomness:** SplitMix64 plus re-implementations of Swift's `Int`/`Double` `random(in:)` algorithms, so the traces match. They're kept behind one `Random` type, so they can be simplified after the Mac switches.

**Rendering** [call]:
- **One renderer everywhere:** the display list rasterized by `tiny-skia` (pure Rust, small) into a premultiplied RGBA buffer at the window's backing scale.
- **Static parts are cached to bitmaps** (keyboard body, keycaps, unchanging props) and only moving parts redrawn. Frames stay mode-dependent: 60 fps while typing, lower while resting or asleep, as today.
- **On the Mac,** the shell shows each frame as a `CALayer`'s contents.
- **Energy gate:** measured as `make energy` does today, in a real window at the Large size, app CPU only (WindowServer is too noisy to gate on). Each must stay within +0.5 percentage point of today's figures: idle 2.0 %, asleep 0.8 %, idle with Christmas 2.2 %. Typing ("under 5 %") is checked by hand.
- **Text** (keycap labels, key pop-ups, the Zzz, chips) is drawn by a small pure-Rust font rasterizer (`fontdue` or `ab_glyph`), from the platform's own font files:
  - SF on the Mac, loaded from the system, never bundled;
  - Segoe UI on Windows;
  - the desktop's UI font on Linux, found via fontconfig's usual paths.

  A small bundled Latin and Cyrillic subset is the fallback when none is found. Text regions are excluded from phase 2's pixel-parity check.
- **If it doesn't:** the fallback, decided then, is a Core Animation backend on the Mac fed by the same display list, which keeps the art single-sourced.

**The Mac bridge (`catav-ffi`)** [call]:
- **A small hand-written C ABI**, with the header generated by `cbindgen`:
  - an opaque `CatavCat*`;
  - `catav_receive(cat, stimulus)` with tagged structs;
  - `catav_step(cat, dt, now) -> frame`;
  - `catav_render(cat, buffer, scale)`;
  - settings-spec and preview queries;
  - stats functions.
- **No UniFFI** (smaller and simpler).
- **Swift wraps it in one file.** The Mac's SwiftUI Settings stays generated from the specs the core reports.

**The desktop app (`catav-desktop`)** [call]:
- **Window:**
  - `winit`, transparent, undecorated, always on top, click-through except ⌥/Alt-drag, presented with `softbuffer`;
  - on Linux it runs as an X11 client (XWayland on Wayland desktops), so GNOME keeps it on top and lets it sit in a corner.
- **Tray and menus:** native, via `tray-icon` and `muda`.
- **Settings and the stats popover:** `egui` on a small window. **[call]** It's the smallest well-maintained Rust UI, and settings are generated from the core's specs, as on the Mac.
- **The keyboard drawn on Windows and Linux** is a PC layout (Ctrl, Win/Super, Alt, ANSI/ISO), as new geometry data in today's keycap style (data, not an art redesign).
  - Shortcut reactions (copy, paste, save) use Ctrl there.
  - Keycaps are labelled in the active layout, as on the Mac: `ToUnicodeEx` on Windows, `xkbcommon` on Linux.
- **Pointer on Wayland:** as an X11 client the app can't see the pointer over Wayland windows. So the window's input region covers the cat's head and back: petting and Alt-drag work there, and clicks elsewhere pass through. Looking at the pointer elsewhere on screen is "not available" on Wayland. Idle time comes from the keyboard plus the desktop's idle service where one exists (GNOME's IdleMonitor, `org.freedesktop.ScreenSaver`).
- **Keyboard:**
  - Windows: a low-level keyboard hook (`windows` crate);
  - Linux: `evdev` from `/dev/input`. The packages install a udev rule tagging keyboards `uaccess`, so the logged-in user can read them (the user's choice "A"). The README and package description explain the trade-off.
- **Sensors in the first Windows/Linux release:**
  - **included:** idle time, date and time zone, battery (power APIs), headphones (default audio output kind, best effort);
  - **added later:** video detection, music, keyboard backlight (Mac-only today).

  Features whose sense is missing behave as switched off. Their Settings section says "not available on this system".
- **Password fields** (the user: "Detect password fields"). Windows and Linux don't hide password keys the way macOS's Secure Input does, so the first release detects them:
  - Windows: UI Automation focus-changed events, where the focused element's `IsPassword` is true;
  - Linux: the accessibility bus (AT-SPI) focus events, where the focused object's role is password text;
  - while one has focus, the cat behaves exactly as for Secure Input on the Mac: it covers its eyes, and no key reaches the brain, its stats or its pop-ups;
  - detection is best effort, because some apps and terminal prompts (`sudo`) don't report it. So key-letter pop-ups are **off by default** on Windows and Linux: the cat shows key presses, not letters. The README and the first-run window say so.
- **Also in the first Windows/Linux release:**
  - the hide shortcut: `RegisterHotKey` on Windows; on Linux, read from the same keyboard events, since Wayland has no global hotkeys;
  - launch at login: the `Run` registry key, or an XDG autostart entry;
  - stats and the weekly chart, in the egui popover;
  - a short first-run window: on Linux it explains the keyboard access; on Windows it mentions SmartScreen;
  - corner memory per display;
  - single-instance: launching Catav again opens Settings, which is the way in on GNOME, which has no tray.

  **Later:** the purr sound (an audio dependency) and hiding in full screen.

**Packages and CI** [call]:
- **Windows:**
  - an `.msi` via `cargo-wix` and a portable `.zip`;
  - unsigned, so SmartScreen warns once. The README explains it, as with Gatekeeper.
- **Linux:**
  - `.deb` via `cargo-deb`;
  - `.rpm` via `cargo-generate-rpm`;
  - an AUR `PKGBUILD` in `packaging/aur/`, published to the AUR by the user;
  - each installs the binary, a desktop entry, the icon and the udev rule.
- **The Mac** keeps its DMG, now linking the Rust core as a static library.
- **CI on every push:**
  - `cargo test` on macOS, Ubuntu and Windows;
  - golden-trace parity on macOS (the platform where the traces were recorded: math functions come from the same libm);
  - on Linux and Windows the trace tests compare with a tolerance (1e-9 per number).
- **The release workflow:**
  - builds the DMG, `.msi`, `.zip`, `.deb` and `.rpm`;
  - checks the size budgets;
  - attaches everything to the GitHub release.
- **Size budgets:** the release profile is `opt-level="s"`, LTO, `codegen-units=1`, `strip`, `panic="abort"`.
  - desktop binary ≤ 8 MB;
  - each Linux/Windows package ≤ 6 MB compressed;
  - the Mac app grows by at most the core library (≤ 3 MB).

## 5. Phases (each its own plan, branch, review and merge)

1. **`catav-core`:** the brain, animation and every feature's logic in Rust, test-first against ported tests. Done when all 20 golden traces match byte for byte on macOS and the ported test suite passes. The Mac app is untouched.
2. **`catav-draw`:** the art as a display list and the tiny-skia rasterizer. Done when, for every catsnap scenario and preview scene, the Rust image matches the Swift render within a small pixel tolerance (a perceptual diff), at 2 sizes.
3. **The Mac on Rust:** `catav-ffi` and a Swift `RustCat` replacing `CatView`'s brain, animator and renderer, plus previews and stats through the bridge. Done when the Mac app passes its checks, the energy gate holds, and the user has tried it. Then cleanup removes Swift `CatKit`, `CatKitTests` and `catsnap`, with their roles taken by Rust tests and a Rust `catsnap` binary.
4. **`catav-desktop`:** the Windows and Linux app with the first-release sensors and egui settings.
5. **Packaging and CI:** the packages, the matrix, the release workflow and the size budgets; README install sections per platform.

## 6. Constraints

- **TDD throughout:** every port step starts from the existing test (ported to Rust) failing, then passing.
- **Golden traces stay the acceptance test until phase 3 ends;** after that, the Rust-recorded traces become the fixtures.
- **Energy (Mac):** as in §4's energy gate: measured with `make energy` (Large size, app CPU), idle within 2.0 % + 0.5 pp, asleep within 0.8 % + 0.5 pp, idle with Christmas within 2.2 % + 0.5 pp of one core.
- **Dependencies:** each one must be MIT/Apache/BSD/zlib-compatible and small; `cargo deny` checks licenses and duplicates.
- **Privacy, energy and never-needy rules:** as on the Mac today.
- **Releases:** the existing Mac release workflow keeps working throughout; v1.x Mac releases can continue while phases run.

## 7. Left to the builder

The exact module layout inside each crate, test file organization, the FFI struct layouts, egui styling, how the tiny-skia layer cache is keyed, and the CI job layout, all within the budgets and gates above.
