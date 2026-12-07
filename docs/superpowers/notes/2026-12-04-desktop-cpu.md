# What the desktop cat costs: dirty rects and skipped frames

Written 2026-12-04 for phase 4a's Task 5, on the Apple M4 Pro (a P-core). The user's target for
Windows and Linux (plan, Global Constraints) is app CPU at the Large size on a typical laptop:
**≤ 3 % idle, ≤ 1.5 % asleep, ≤ 10 % typing**, each of one core, at the desktop's frame rates
(idle 20, typing 30, asleep 10 fps).

**Headline.** The exact raster with dirty rects and skipped frames costs, on the M4, 1.5–1.9 % of
a core idle, 0.8–1.0 % asleep and 3.0–3.8 % typing at 100–125 %. A mid-range x86 laptop core is
taken as 2–4× slower (ecosystem study §7), which gives **idle 3.0–7.6 %, asleep 1.5–3.9 %,
typing 6.1–15 %**. Idle and asleep miss the target even at the fast end (they meet it only on a
core at most 1.6–2× slower than the M4); typing meets it on a core up to 2.6–3.3× slower.
The holiday scenes miss widely. Dirty rects save only 1–5 % per frame, and no frame is skipped:
the cat breathes every frame.

Per the plan, the inexact bitmap reuse (ecosystem study §7, "d-CPU") is the next lever, and it
needs the user's OK. Task 7's probes on the user's Windows PC were to replace the 2–4× guess with a
measurement. Task 7 was skipped (the user had no Windows PC at hand) and d-CPU wasn't built, so
phase 4a ends on this estimate; the phase 4a handoff (`2026-12-04-phase4a-handoff.md`) says what
to measure on real hardware, and how.

## How it's measured

Run `CATAV_BENCH_DESKTOP=1 make draw-bench`: the `desktop` lines of
`rust/catav-draw/benches/render.rs` (release; 600 frames per scene, the best of 3 runs). Or run
plain `make draw-bench` for every line. `CATAV_BENCH_SCALES=1.5,2` sets other scales.

Each line runs what the Windows and Linux app does per frame:

- **Setup:** the Large cat (240 pt) at 100 % (240 × 206 px) or 125 % (300 × 258 px), with the
  desktop's options (`on_screen`, `text`, no Core Animation) and the bundled Noto Sans subset.
- **Rate:** frames are stepped at the desktop policy's rate for the mode at each step
  (`catav_shell::pacer`, `Policy::Desktop`).
- **Per frame:** the session's step, then `Renderer::apply` (the build). Then the frame's damage
  against the last (`DamageTracker::next`). Then `render_region` into the window's buffer, which
  redraws only the damage, or nothing for a frame that didn't change.
- **Included:** the CPU share is all of that over the cat's seconds the frames covered: the share
  of one core at the rates the frames ran at.
- **Not included:** presenting the buffer (`UpdateLayeredWindowIndirect` or the X11 put, Task 6;
  the ecosystem study estimates 0.3–0.9 % for a whole 310 KB buffer, the 125 % one, at
  30 fps), the event loop and the OS.
- **Comparison:** the same frames drawn whole into a cleared buffer every frame (`full`). The two
  runs hash every frame's pixels, and the hashes must be equal.

Typing has the pop-ups off, the desktop's default. The other scenes are the bench's own: asleep
after 150 s, Christmas always on, and New Year's Eve from 23:59:58 with the garland in waves.

## The numbers (M4 Pro, P-core)

| Scene | Scale | fps | Damage + raster, µs/presented | Skipped | Damaged share | Full raster, µs/frame | CPU, damage | CPU, full |
|---|---|---|---|---|---|---|---|---|
| idle | 100 % | 20 | 3.0 + 739 = 742 | 0 % | 40 % | 756 | **1.50 %** | 1.53 % |
| idle | 125 % | 20 | 3.0 + 943 = 946 | 0 % | 39 % | 969 | **1.91 %** | 1.95 % |
| typing | 100 % | 29.8 | 5.7 + 1002 = 1008 | 0 % | 43 % | 1016 | **3.03 %** | 3.06 % |
| typing | 125 % | 29.8 | 5.9 + 1266 = 1272 | 0 % | 42 % | 1288 | **3.82 %** | 3.87 % |
| asleep | 100 % | 10 | 5.8 + 750 = 756 | 0 % | 46 % | 765 | **0.76 %** | 0.77 % |
| asleep | 125 % | 10 | 5.8 + 962 = 967 | 0 % | 45 % | 981 | **0.97 %** | 0.99 % |
| christmas | 100 % | 20 | 4.5 + 1543 = 1548 | 0 % | 78 % | 1556 | **3.12 %** | 3.14 % |
| christmas | 125 % | 20 | 4.6 + 1835 = 1840 | 0 % | 77 % | 1847 | **3.70 %** | 3.72 % |
| newYear-waves | 100 % | 20 | 19.1 + 2405 = 2424 | 0 % | 88 % | 2397 | **4.95 %** | 4.90 % |
| newYear-waves | 125 % | 20 | 19.3 + 2734 = 2753 | 0 % | 87 % | 2731 | **5.61 %** | 5.57 % |

The step and build add 1.3–3.2 µs and 5.6–10 µs a frame (New Year's build: 47 µs). A second run
(plain `make draw-bench`) gave figures 1–3 % lower.

At HiDPI scales (`CATAV_BENCH_SCALES=1.5,2`), where dirty rects save the most:

| Scene | Scale | Damage + raster, µs/presented | Full raster, µs/frame | Saved | CPU, damage |
|---|---|---|---|---|---|
| idle | 150 % | 1159 | 1200 | 3.5 % | 2.33 % |
| idle | 200 % | 1352 | 1418 | 4.6 % | 2.72 % |
| typing | 150 % | 1522 | 1550 | 1.8 % | 4.56 % |
| typing | 200 % | 1755 | 1801 | 2.5 % | 5.26 % |
| asleep | 150 % | 1186 | 1208 | 1.9 % | 1.19 % |
| asleep | 200 % | 1398 | 1450 | 3.6 % | 1.41 % |

## Against the target on a mid-range x86 laptop

Here the M4's figures are taken ×2–4, the ecosystem study's assumption (Geekbench-class gaps of
1.7–3.3× plus SSE2 against NEON). The break-even column gives how much slower than the M4 a core
may be and still meet the target.

| Scene | Scale | M4 | x86 laptop (×2–4) | Target | Break-even | Verdict |
|---|---|---|---|---|---|---|
| idle | 100 % | 1.50 % | 3.0–6.0 % | ≤ 3 % | 2.0× | misses (meets only at ×2) |
| idle | 125 % | 1.91 % | 3.8–7.6 % | ≤ 3 % | 1.6× | misses |
| asleep | 100 % | 0.76 % | 1.5–3.0 % | ≤ 1.5 % | 2.0× | misses (meets only at ×2) |
| asleep | 125 % | 0.97 % | 1.9–3.9 % | ≤ 1.5 % | 1.5× | misses |
| typing | 100 % | 3.03 % | 6.1–12 % | ≤ 10 % | 3.3× | meets up to ×3.3 |
| typing | 125 % | 3.82 % | 7.6–15 % | ≤ 10 % | 2.6× | meets up to ×2.6 |
| christmas | 100 % | 3.12 % | 6.2–12 % | ≤ 3 % (idle) | 1.0× | misses |
| christmas | 125 % | 3.70 % | 7.4–15 % | ≤ 3 % (idle) | 0.8× | misses |
| newYear-waves | 100 % | 4.95 % | 9.9–20 % | ≤ 3 % (idle) | 0.6× | misses |
| newYear-waves | 125 % | 5.61 % | 11–22 % | ≤ 3 % (idle) | 0.5× | misses |

Presenting adds to all of these: the study's 0.3–0.9 % at 30 fps for a whole 125 % buffer,
less for the damage alone.

## Why dirty rects save so little, and no frame is skipped

- **The cat is the cost, and it's always in the damage.** A frame is about 0.54 ms of fixed
  work plus about 4.4 µs per 1000 px (ecosystem study §7, E: idle 756 µs at 49 K px and
  1418 µs at 198 K px fit it). The fixed part is per shape: stroking the wide strokes into
  outlines (the rim light), setting up gradients and masks, and the cat's own fills. All of it
  is the cat's, and the cat moves every frame, so the damage is its bounding box (39–46 % of
  the window). Outside it lie the keyboard's and the ground shadows' kept bitmaps and the clear,
  which are cheap at desktop pixel counts. Idle saves 14 µs a frame at 100 %, 23 µs at 125 %
  and 66 µs at 200 %, less than the desktop map's 0.25 ms estimate, which came from an older 2×
  profile.
- **Holiday scenes damage most of the window.** Falling snow, the garland and the fireworks
  change all over it (77–88 %). Drawn that way, a frame costs what a full one does. New Year at
  87–88 % costs about 1 % more than a full frame, because the region pass clears and copies
  the rect besides.
- **No frame is skipped.** The cat breathes in every mode, asleep included, so every frame's
  display list differs from the last (`unchanged_frames_are_empty_damage` shows a still cat
  costs nothing beyond the step, the build and a pointer-equal walk). Skipping frames would need
  breathing quantized to whole pixels, which isn't exact.

## What the dirty rects are worth anyway

- **Exactness:** every frame drawn through its damage is, pixel for pixel, a fresh full render of
  it (`catav-draw/tests/damage.rs`: every bench scene, 300 frames at the desktop's rates, 100 %
  and 125 %, plus 150 % and 200 %). So they cost nothing in fidelity.
- **Presenting less:** the damage is what Task 6 presents (`prcDirty` on Windows, the put's
  rect on X11). For the cat that's 40 % of the window's bytes rather than all of them.
- **The inexact levers rely on them:** reusing the body's and head's bitmaps under sub-pixel
  motion (d-CPU) re-rasterizes only the leaves that change. That only pays off once the
  untouched rest isn't redrawn, which is what the damage does.

## What's left (for the user to decide)

1. **d-CPU, the inexact bitmap reuse** (ecosystem study §7). Composite the breathing body and
   head from kept bitmaps, resampled, rather than re-rasterizing them. The study estimates idle
   at 0.8–3.6 % at 20 fps on the x86 range. This needs the user's OK (Global Constraints): the
   on-screen pixels soften at sub-pixel offsets. The parity path stays exact.
2. **Measure before deciding.** The probes on the user's Windows PC (Task 7's, skipped; now the
   handoff's try checklist). If its core is about half as fast as the M4's, idle and asleep at
   100 % sit right at the target and 125 % misses by about a quarter.
3. **Presenting** (Task 6) is still to be measured on top: ULW from a DIB with `prcDirty`, X11
   SHM. (X11 SHM: 6–10 µs a frame, below; Windows' ULW needs the user's PC.)

## Task 6: the app on screen, its size and its probe

Task 6 built `catav-desktop`: the cat in its window, presented, with the probe
(`catav-desktop --probe <idle|asleep|idle-christmas|typing> [--seconds N]`, `make energy`'s
presets, 10 s warm-up, 30 s measured, the process's own CPU time). Nothing here ran on Windows
or on a real Linux desktop: Linux ran under Xvfb in Docker on the M4 (arm64, 4 vCPUs), Windows was
cross-built only. **These figures aren't the user's laptop and don't replace Task 7's
measurement.**

### Binary sizes (release profile, stripped; budget 8 MB)

| Target | Binary | gzip -9 | Headroom |
|---|---|---|---|
| Linux x86-64 (cross-built `x86_64-unknown-linux-gnu`, gcc) | **3.39 MB** (3,387,416 B) | 1.46 MB | 4.6 MB |
| Windows x86-64 (cross-built `x86_64-pc-windows-gnu`, mingw) | **2.39 MB** (2,389,264 B) | 1.06 MB | 5.6 MB |
| Linux arm64 (Docker) | 3.15 MB (3,151,960 B) | 1.38 MB | 4.8 MB |

This is the cat, winit, softbuffer and x11rb (Linux) or the windows crate (Windows), and the
bundled fonts; the tray, Settings (egui) and the key readers come later (ecosystem study §9 measured
the whole stack at 7.58 MB on Linux x86-64). The Linux binary links only libc, libm and libgcc_s;
the X libraries are loaded at run time. MSVC builds (CI) can differ by about ±10 % from mingw's.

### Presenting on Linux: the spike

softbuffer 0.4.8's X11 backend on winit's transparent window (a depth-32 TrueColor visual) under
Xvfb: a premultiplied ARGB pattern read back with `GetImage` came back exact, alpha and colour,
3072 of 3072 pixels. The buffer keeps the last frame (age 1), so the app copies in and puts
(MIT-SHM) only the damage. Presenting costs 6–10 µs a frame on a busy core (below).

### The probe under Xvfb in Docker (not representative)

Large at 100 % (240 × 206 px) unless marked, bundled fonts, pointer polled but not sent (as the
Mac's probe). (Measured before the fix round's changes, which don't touch the frame: the window's
hints, device events off, the Windows console and cycle count.) On Windows the ENERGY line adds
`cycles Y%` (`QueryProcessCycleTime` over the time-stamp counter), since `GetProcessTimes` is
sampled at the 15.6 ms tick and can miss part of a 1 ms frame. The `PROBE` lines give the frames and where each frame's time goes. Two conditions:

- **Quiet VM:** the probe alone in the container. Docker's Linux VM then sits mostly idle, and
  macOS runs its vCPU threads slowly (an efficiency core or a low clock is the likely reason):
  the same frame costs 4–5× what it costs on a busy core.
- **Busy VM:** three busy loops on the other vCPUs keep the VM on performance cores at full clock.
  These figures sit close to the render bench's (the "M4" column above).

| Preset | fps | Quiet VM: CPU | µs a frame (pointer / step / draw / present) | Busy VM: CPU | µs a frame | Bench (M4, raster only) |
|---|---|---|---|---|---|---|
| idle | 20.0 | 7.95 % | 166 / 167 / 3606 / 43 | **1.68 %** | 16 / 21 / 795 / 6 | 1.50 % |
| asleep | 10.0 | 4.30 % | 185 / 272 / 3787 / 34 | **0.90 %** | 70 / 35 / 856 / 7 | 0.76 % |
| idle-christmas | 20.0 | 11.39 % | 154 / 231 / 5272 / 31 | **3.54 %** | 23 / 33 / 1717 / 10 | 3.12 % |
| typing (8 keys/s) | 30.0 | 13.10 % | 148 / 227 / 3941 / 34 | **3.40 %** | 25 / 33 / 1087 / 6 | 3.03 % |
| idle, 125 % (300 × 258 px) | 20.0 | — | — | **2.17 %** | 23 / 23 / 1086 / 9 | 1.91 % |

Every frame was presented (the cat breathes), at exactly the policy's rates.

What this says:
- **The app adds 10–15 % to the raster's cost** on a busy core: the pointer poll (an X round
  trip), the step and the present together cost 40–110 µs a frame. The raster is still the cost.
- **A light, bursty load can cost 4–5× more on a core that idles between frames.** Run back to
  back (a test build stepping as fast as it could), a frame drew in 662 µs in the quiet VM; at
  20 fps it drew in about 3600 µs. A laptop doing little else can behave the same way: Windows 11
  may put a background app's threads on efficiency cores (EcoQoS, Thread Director on hybrid
  CPUs), and the clock drops between frames. Task 5's estimate (the bench's busy-core figures ×
  2–4) assumes a busy core, so it may be optimistic on such machines. Only a run on the user's
  PC (`catav-desktop.exe --probe idle`, Task 7's instructions) can tell.

## Task 8: the keyboard readers

Task 8 added the key readers: Raw Input and `ToUnicodeEx` on Windows (the windows crate's
`Win32_UI_Input`; no new crate), evdev 0.13 and xkbcommon 0.9 (`x11`) on Linux, with evdev's
nix 0.29 and bitvec (funty, radium, tap, wyz). Same profile and cross toolchains as Task 6.

| Target | Binary | gzip -9 | Change | Headroom |
|---|---|---|---|---|
| Linux x86-64 (cross-built, gcc) | **3.49 MB** (3,494,152 B) | 1.50 MB | +107 KB | 4.5 MB |
| Windows x86-64 (cross-built, mingw) | **2.45 MB** (2,448,384 B) | 1.09 MB | +59 KB | 5.6 MB |
| Linux arm64 (Docker) | 3.24 MB (3,239,344 B) | 1.42 MB | +87 KB | 4.8 MB |

(After the review's fixes: lost key-ups and session notifications on Windows, which now also
imports `wtsapi32.dll`; inotify and the access re-checks on Linux.)

The Linux binary now links `libxkbcommon.so.0` and `libxkbcommon-x11.so.0` besides libc, libm
and libgcc_s (`NEEDED`). Both are on every X11 and XWayland desktop (winit loads
`libxkbcommon-x11` at run time already); building needs `libxkbcommon-dev` and
`libxkbcommon-x11-dev`.

The reader costs nothing between keys: its thread sleeps in `poll`, woken by inotify when a
device comes, goes or changes permissions (and every 30 s anyway; every 3 s without inotify). Under Xvfb in Docker (no keyboard to read), the idle probe ran at 20.0
fps with 200 loop wake-ups in 5 s, as before the readers (201); its CPU figure (6.18 %, quiet VM)
is within the quiet VM's noise of the same run of the Task 6 binary (7.19 %).

## Task 9: password fields

Task 9 added the password watcher: UI Automation on Windows (the windows crate's
`Win32_UI_Accessibility` and `Win32_System_Com`; no new crate), and AT-SPI on Linux through
`atspi` 0.30 (proxies only) on `zbus` 5.19 (`async-io`, `blocking-api`), which brings zvariant,
zbus_names, enumflags2, async-io, async-executor, event-listener and the other smol crates. The
profile and cross toolchains are Task 6's. Sizes are the release binaries as cargo writes them
(`strip = true`), measured the way Task 8 measured them; Task 8's figures were re-measured from
its commit with the same toolchain.

| Target | Binary | gzip -9 | Change | Headroom |
|---|---|---|---|---|
| Linux x86-64 (cross-built, gcc) | **4.68 MB** (4,678,432 B) | 1.97 MB | +1.18 MB | 3.3 MB |
| Windows x86-64 (cross-built, mingw) | **2.51 MB** (2,507,016 B) | 1.11 MB | +59 KB | 5.5 MB |
| Linux arm64 (Docker) | 4.42 MB (4,418,848 B) | 1.89 MB | +1.18 MB | 3.6 MB |

(After the review's fixes: the ISO latch kept out of password fields, Windows' synchronous
`ES_PASSWORD` check, the AT-SPI registry's restart and the retry backoff.)

The Linux increase is zbus and atspi, as the ecosystem study measured (§4: evdev, xkbcommon,
atspi and zbus together at 1.32 MB). The tray's `ksni` (Task 10) uses the same zbus 5, so that cost
is paid once. `NEEDED` is unchanged: zbus is pure Rust. The Windows binary now also imports
`ole32.dll` and `combase.dll` (COM).

The watcher costs nothing between focus changes. On Linux its thread blocks on the accessibility
bus and gets one small message per focus change; on Windows UI Automation calls the handler on
its own threads. Under Xvfb in Docker without a session bus, the idle probe ran at 20.0 fps with
201 loop wake-ups in 5 s, as before (201), and printed
`PROBE idle password fields: not detectable, 0 focus changes`.

## Task 10: the tray, placement, single instance, idle and time

Task 10 added the tray (`tray-icon` 0.28 with `muda` 0.22: Windows' own backend; on Linux the
`ksni` 0.3.8 StatusNotifierItem backend on the same zbus 5, with `png` 0.18 for menu icons and
`crossbeam-channel`), the idle and lock watchers on D-Bus (Mutter, the screen savers, logind), the X
screen saver extension (x11rb's `screensaver` feature), the single instance, the config files and
the CLDR Windows-zone table (15 KB of text). Sizes are the release binaries as cargo writes them
(`strip = true`), Task 9's method.

| Target | Binary | gzip -9 | Change (vs Task 9) | Headroom |
|---|---|---|---|---|
| Linux x86-64 (cross-built, gcc) | **6.01 MB** (6,007,312 B) | 2.54 MB | **+1.33 MB** | 2.0 MB |
| Windows x86-64 (cross-built, mingw) | **3.01 MB** (3,013,234 B) | 1.34 MB | +0.51 MB | 5.0 MB |
| Linux arm64 (Docker) | 5.63 MB (5,630,784 B) | 2.43 MB | +1.21 MB | 2.4 MB |

After the review's fixes (the window manager's moves, logind's session alias, the screen savers'
names, quitting on signals and at the end of a Windows session): Linux x86-64 6,011,880 B
(+4.6 KB), Windows 3,013,604 B (+0.4 KB), Linux arm64 5,631,760 B (+1.0 KB).

Where the Linux bytes go (an unstripped x86-64 build, code symbols by crate, 4.1 MB of code in
all): zbus 352 KB and zvariant 267 KB (now serving atspi, ksni and the new watchers' calls,
instantiated at the desktop crate's opt-level 3), ksni 258 KB, catav-desktop's own 347 KB, tray-icon
19 KB, muda 8 KB, crossbeam-channel 15 KB, png's deflate (miniz_oxide, flate2) 24 KB. The ecosystem
study (§2) put ksni with its own zbus at 1.57 MB; with zbus already paid for by AT-SPI, the tray
costs well under that, and the rest is Task 10's own code and its D-Bus calls. `NEEDED` is unchanged
(libxkbcommon, libxkbcommon-x11, libgcc_s, libm, libc).

**Headroom for phase 4b is about 2 MB on Linux x86-64**, which egui (Settings and the statistics)
must fit in. If it doesn't, the places to look: the desktop crate's `opt-level = 3` (only the
pixel conversion needs it; the D-Bus watchers' generic code is compiled at 3 with it), and ksni
(the ecosystem study's ~300-line StatusNotifierItem over zbus would drop it and its executor
glue).

The senses add a half-second tick to the loop (the Mac's poll), shared with the frame timer
when they coincide: under Xvfb in Docker the idle probe still ran at 20.0 fps with 202 loop wake-ups
in 5 s (201 before), the typing probe at 30.0 fps with 301. On Linux the idle time is read on its own
thread twice a second (one D-Bus round trip, or one X request); the lock watcher and the tray's
thread block on their buses between messages.

**Under Wine (Docker, amd64 emulation) the Windows build's loop woke about 8,000 times a second**
(25,078 wake-ups in a 3 s idle probe, 35 % CPU, 20.0 fps): the same at Task 9's commit, so it isn't
Task 10's. It is Wine's: see the next section.

## Wine's figures don't count

The investigation (`2026-12-04-wine-wakeups.md`) found the cause in Wine 10, not in Catav. winit's
hidden window asks for an internal paint at each message, Wine's server never counts that paint
down, so `QS_PAINT` stays set and every wait of winit's returns at once. A bare winit loop spins the
same way under Wine. Windows sends an internal paint once and clears the flag.

So **every CPU and wake-up figure from the Windows build under Wine is invalid** (about 35 % of a
core and 8,000 wake-ups a second whatever the app does) unless the note's Wine-only patch is
applied. With it, the idle probe woke 427 times in 10 s at 20 fps under Wine. The patch isn't
shipped (a ruling: Wine isn't a target). CI's Windows job gates on the count instead: its 3 s idle
probe must wake at most 300 times (about 60–75 expected on Windows).

## Phase 4a's final sizes (Task 11)

Release binaries as cargo writes them (`strip = true`), cross-built in Docker the way Tasks 8–10
measured, at the end of phase 4a. Budget: 8 MB.

| Target | Binary | gzip -9 | Change (vs Task 10's fixes) | Headroom |
|---|---|---|---|---|
| Linux x86-64 (cross-built, gcc) | **6.01 MB** (6,011,880 B) | 2.54 MB | none | 2.0 MB |
| Windows x86-64 (cross-built, mingw) | **3.02 MB** (3,016,164 B) | 1.34 MB | +2.6 KB | 5.0 MB |
| Linux arm64 (Docker) | 5.63 MB (5,631,760 B) | 2.43 MB | none | 2.4 MB |

The Windows change is the Unicode License's full text, now in the header of the CLDR table the
binary embeds (`rust/catav-desktop/data/windows_zones.tsv`). The Linux binaries don't keep that
table, since only Windows looks zones up in it. The artifacts CI builds are MSVC's on Windows, which
can differ from mingw's by about ±10 %.

Phase 4b's Settings and statistics (eframe/egui 0.35 on glow: about 3.5 MB alone on Linux arm64,
ecosystem study §3 and §9) don't fit in the 2.0 MB left on Linux x86-64. The handoff lists the
options.

## Phase 4b, Task 1: the window host (egui on the CPU)

Task 1 added Settings' window host: `egui` 0.35 and `egui-winit` 0.35 (no default features: no
egui fonts, clipboard, links, Wayland or AccessKit), the app's own CPU raster (`ui::raster`, a u8
frame) into softbuffer, now on Windows too (GDI), and the tray's Settings… item. `ksni` is named
directly (tray-icon's own 0.3.8, no features of its own) for a menu click's XDG activation token.
Sizes are the release binaries as cargo writes them (`strip = true`), cross-built in Docker as
Tasks 8–11 measured them. Budgets (phase 4b): 10 MB on Linux x86-64, 8 MB on Windows.

| Target | Binary | gzip -9 | Change (vs phase 4a's end) | Headroom |
|---|---|---|---|---|
| Linux x86-64 (cross-built, gcc) | **8.89 MB** (8,886,360 B) | 3.74 MB | **+2.87 MB** | 1.60 MB |
| Windows x86-64 (cross-built, mingw) | **5.89 MB** (5,886,758 B) | 2.58 MB | +2.87 MB | 2.50 MB |
| Linux arm64 (Docker) | 7.93 MB (7,927,464 B; not re-measured since Task 1) | 3.41 MB | +2.30 MB | — |

Task 2 (the Settings model, `apply`, saving): Linux x86-64 +36,072 B, Windows +31,452 B.

Close to the spike's measure of the bare stack (+2.96 MB on Linux x86-64, spike §4); the real
Settings form adds to it in Task 3. `NEEDED` is unchanged on Linux (libxkbcommon,
libxkbcommon-x11, libgcc_s, libm, libc). The bundled fonts are shared with the cat (catav-draw
exports their bytes), and egui's own fonts (1.42 MB) stay out.

**Settings closed costs nothing.** The idle and typing probes of phase 4a's binary (a1cd8c5) and
this one, alternated in one Docker session (Xvfb, openbox, the quiet VM; 20 s measured after the
10 s warm-up; Settings never opened):

| Run | Phase 4a | This branch |
|---|---|---|
| idle, round 1 | 8.05 %, 400 frames (20.0 fps), **810** wake-ups | 7.74 %, 400 frames, **808** wake-ups |
| idle, round 2 | 7.87 %, 400 frames, **809** wake-ups | 7.51 %, 400 frames, **810** wake-ups |
| typing, round 1 | 12.65 %, 601 frames (30.0 fps), **1213** wake-ups | 11.97 %, 601 frames, **1211** wake-ups |
| typing, round 2 | 12.57 %, 600 frames, **1207** wake-ups | 11.47 %, 600 frames, **1213** wake-ups |

The wake-ups are the same; the CPU differences are within the quiet VM's noise (about ±1 point,
spike §3). Nothing of egui exists until a window opens (no context, fonts or timers; tested by
`settings_closed_costs_nothing`).

**Memory.** Resident memory with Settings never opened, 15–20 s in: phase 4a 11.2–11.5 MB, this
branch 12.5–12.9 MB (anon 3.3 → 3.7 MB, file-backed 7.8 → 8.8 MB: the larger binary's pages).
Around Settings (`--probe idle --open settings`, two runs; the probe prints these lines):

| | Before opening | Just opened | Open 10 s, untouched | Closed | 12–20 s after |
|---|---|---|---|---|---|
| RSS | 10.5–10.7 MB | 16.0–16.2 MB | 17.7–18.0 MB | 13.7–14.0 MB | 13.7–14.0 MB |
| of which anon (sampled 3 s in / after closing) | — | 6.6–6.8 MB | — | 3.6–3.9 MB | — |

Closed, the anonymous memory is back to the never-opened level (3.7 MB): the window, its egui
context, font atlas and frame are gone (glibc returns them by itself; `malloc_trim` made no
difference). What stays is file-backed (+1.2 MB: egui's code and the libraries softbuffer
loaded, paged in; clean and shared). Opening took 4–7 ms, the first frame included. The cat
kept 20.0 fps with every frame presented after Settings closed (the smoke run checks it).

Under Wine the CPU and wake-up figures aren't valid (see "Wine's figures don't count"); the
Windows build's tests ran there, a real Settings window included.

## Phase 4b, Task 3: the Settings window and its ▶ previews

Task 3 filled Settings' tabs (General, Cat, Behavior, Privacy, About), generated from the core's
catalog, with a cat pane (`ui::pane::CatPane`) for the ▶ previews and the Cat tab's demo cat.
New dependency: `egui_kittest` 0.35, dev-only (no default features: no eframe, no wgpu), for the
interaction tests; the release graph is unchanged (egui still has no features enabled).

| Target | Binary | gzip -9 | Change (vs Task 2) | Headroom |
|---|---|---|---|---|
| Linux x86-64 (cross-built, gcc) | **9.29 MB** (9,285,688 B) | 3.93 MB | **+399,328 B** | 1.20 MB |
| Windows x86-64 (cross-built, mingw) | **6.27 MB** (6,272,620 B) | 2.77 MB | +385,862 B | 2.12 MB |
| Linux arm64 (Docker) | 8.30 MB (8,301,416 B) | 3.58 MB | +373,952 B (vs Task 1; not measured in Task 2) | — |

`NEEDED` unchanged on Linux. The spike's estimate for the real form was +0.2–0.4 MB (spike §4).

**The previews' two CPU cuts (spike §8), as built.** A playing pane's frame doesn't run egui:
the painter (`ui::painter`) steps the pane at the desktop pacer's rates, the pane redraws only
the cat's damage (`render_region`), composes that rectangle over its stage, and the painter
copies just those pixels into the window's frame (`raster::blit`), converts just those rows to
0RGB and presents them with `present_with_damage` (an X11 SHM put of the rectangle; a GDI
`BitBlt` on Windows). egui runs only on input or when it asks. The model the app shows
Settings is made only for egui's passes, never for a pane's frame. The preview's cat is 240 pt
wide (the Large cat's size; the Mac's stage is 320 pt).

**Measured (Docker `catav-t9`, Xvfb, arm64 build, Large cat; each run 10 s after the 10 s
warm-up, two rounds alternated in one session per condition; `WINIT_X11_SCALE_FACTOR` sets 1×
or 2× for the cat and Settings alike).** "Settings open" is `--probe idle --open settings
--keep-open` (on General, untouched); "preview" is `--probe idle --preview reactions`
(Behavior, Reactions' "In the zone" playing: it types for its first 20 s, so the whole
measurement is typing at 30 fps). The probe prints the passes and pane frames Settings painted
while measured.

Busy VM (three busy loops on the other vCPUs keep the VM on performance cores; closest to the
render bench):

| Run | 1×: CPU | 1×: Settings painted | 2×: CPU | 2×: Settings painted |
|---|---|---|---|---|
| cat idle | 1.76 %, 1.74 % | — | 3.07 %, 3.12 % | — |
| cat typing | 3.40 %, 3.47 % | — | 6.10 %, 6.24 % | — |
| Settings open, untouched | 1.77 %, 1.70 % | 0 passes, 0 pane frames | 3.27 %, 3.14 % | 0 passes, 0 pane frames |
| preview playing | 5.42 %, 5.83 % | 0 passes, 300–301 pane frames | 10.26 %, 10.06 % | 0 passes, 300 pane frames |

Quiet VM (the probe alone; the VM's vCPUs run slow, 4–5× the busy figures, see Task 6 above):

| Run | 1×: CPU | 2×: CPU |
|---|---|---|
| cat idle | 7.92 %, 7.76 % | 10.82 %, 11.71 % |
| cat typing | 11.43 %, 12.53 % | 17.63 %, 17.05 % |
| Settings open, untouched | 7.72 %, 7.44 % (0 passes) | 11.27 %, 11.59 % (0 passes) |
| preview playing | 18.52 %, 17.77 % (300–301 pane frames) | 22.67 %, 25.72 % (300 pane frames) |

Against the targets:
- **A playing preview ≤ 2× the cat's own typing at the same scale: met.** Busy VM 1.64× at 1×
  (5.63 % vs 3.44 %) and 1.65× at 2× (10.16 % vs 6.17 %); quiet VM 1.52× and 1.40×. That is the
  whole process: the cat idling at 20 fps plus the preview's cat typing at 30 fps. The pane ran
  at exactly 30 fps (300 frames in 10 s), egui not once.
- **Settings open and untouched ≈ the cat's idle: met.** The same CPU within noise at both
  scales, and Settings painted nothing (0 passes, 0 pane frames) while measured: no periodic
  repaint. The loop woke a little more often (busy VM 230–253 wake-ups against idle's 207–227 in
  10 s; quiet 414–421 against 400–402), with no paint behind them: X events for the open window
  that egui-winit says need no repaint (not traced further).
- The cat kept exactly 20.0 fps (30.0 typing) in every run.

## Phase 4b, Task 4: the stats popover and the tray

Task 4 added `ui::stats` (the popover), the tray's Statistics…, Nap Now and left click, and the
shell's `bars`, `weekday_short`, `format_count`, `format_wpm` and `recap_line`. No new
dependencies. Release builds, stripped, as cargo writes them:

| Target | Binary | Budget | Headroom |
|---|---|---|---|
| Linux x86-64 (cross-built, gcc) | **9.37 MB** (9,367,440 B) | 10,485,760 B | 1.12 MB |
| Windows x86-64 (cross-built, mingw) | **6.36 MB** (6,358,922 B) | 8,388,608 B | 2.03 MB |

(Task 3: 9,285,688 B and 6,272,620 B: +81,752 B and +86,302 B.) The Linux arm64 build was
8,372,968 B in the smoke run before the last small edits (not re-measured).

CPU: measured in the fix below. The statistics window is open only from a tray click. While open it wakes
every 2 s, makes the model, and compares it with the last one: a pass, raster and present run only
if a figure changed (`View::changed`). The probe's `--open stats` (smoke) opens and closes it; the
cat stays at 20.0 fps after it.

### Task 4 fix: the model per event, and CPU with the stats popover open

`route_event` and `Host::window_event` now take a model maker (`&dyn Fn() -> Model`); the model
(Settings' form and the statistics' figures) is made only for `RedrawRequested`, not for the
cursor moves over the popover or the cat window's events (`stats_popover_closes_on_focus_loss`
routes an event with a maker that panics).

Docker `catav-t9`, Xvfb + openbox, arm64 release build, Large cat, one session, two rounds
alternated, 10 s warm-up then 10 s measured, on the quiet VM (4–5x the busy-VM figures, noisy):

| Run | CPU | Loop wake-ups (10 s) | Frames |
|---|---|---|---|
| `--probe idle`, stats closed | 5.32 %, 7.34 % | 411, 420 | 200 (20.0 fps) |
| stats open, untouched (`--open stats --keep-open`) | 7.33 %, 5.37 % | 423, 425 | 200 (20.0 fps) |

Stats open painted 0 passes and 0 pane frames while measured; CPU is within the run-to-run noise
of the closed runs (the two pairs overlap). The popover adds about 0.3–1.4 wake-ups a second (the
2 s look at the figures plus X events), none faster than 1 Hz and no repaint while the figures
don't change.

## Phase 4b, Task 5: battery and headphones

Task 5 added `senses::{battery, headphones}` and the `SenseLoop` the desktop's `Senses` now owns.
No new crates; six `windows` features on Windows (`Win32_System_Power` for
`GetSystemPowerStatus`; `Win32_Media_Audio`, `Win32_UI_Shell_PropertiesSystem`,
`Win32_Devices_FunctionDiscovery` and `Win32_System_Variant` for the default endpoint's form
factor, enumerator and name; `Win32_System_Com_StructuredStorage` for PROPVARIANT's readers).
Release builds, stripped, as cargo writes them:

| Target | Binary | Budget | Headroom | Change (Task 4's end) |
|---|---|---|---|---|
| Linux x86-64 (cross-built, gcc) | **9.43 MB** (9,431,744 B) | 10,485,760 B | 1.05 MB | +64,304 B |
| Windows x86-64 (cross-built, mingw) | **6.38 MB** (6,383,034 B) | 8,388,608 B | 2.01 MB | +24,112 B |
| Linux arm64 (Docker) | 8,447,952 B | | | +74,880 B (vs 8,373,072 B at the base commit) |

Wake-ups: the battery rides the existing half-second tick; the headphones' thread blocks on
`pactl subscribe` (Linux) or sleeps 2 s between reads (Windows) and never wakes the loop (the
tick takes its last answer). `--probe idle`, 20 s, arm64 release, base commit and this one
alternated in one Docker session (Xvfb, openbox), 400 frames (20.0 fps) every run:

| Run | Base | This task | This task, a real PulseAudio running (`pactl subscribe` live) |
|---|---|---|---|
| round 1 | 809 wake-ups | 810 | 841 (base: 835) |
| round 2 | 835 | 805 | 839 (base: 840) |

The same within the run-to-run noise of the VM (the pulse rounds are higher for base too).

### Task 5 fix round: the probe now runs the SenseLoop

The first Task 5 comparison was blind to the new per-tick work: the probe returned before
`poll_senses`. The probe now also ticks the `SenseLoop` on each half-second tick (the battery's
read, its result not sent to the cat), as the app does. Earlier rows in this note (before this
commit) don't include that work; the rows below do. `--probe idle|typing`, 20 s, arm64 release,
Large cat, d3a9b5c (base) against this head, alternated in one Docker session (Xvfb, openbox, the
quiet VM, no battery and no `pactl` in the image):

| Run | Base CPU, wake-ups | Head CPU, wake-ups |
|---|---|---|
| idle, round 1 | 4.60 %, 815 | 5.16 %, 840 |
| idle, round 2 | 5.52 %, 809 | 5.19 %, 830 |
| typing, round 1 | 7.99 %, 1200 | 3.76 %, 1176 |
| typing, round 2 | 9.78 %, 1228 | 9.47 %, 1229 |
| idle, three more rounds, head first | | 837, 803, 828 (base 809, 736, 837) |

Frames were 20.0 fps idle and 30.0 fps typing every run. CPU swings 4-10 % run to run on this VM,
more than any difference between base and head. Idle wake-ups over eight runs average 801 (base)
and 828 (head): a spread of 736-840 on both sides, so within noise, with no per-tick wake-up added
(the poll rides the existing tick).

## Task 6: keycap labels in the active layout

Sizes (release, `--locked`): Linux x86-64 **9,520,056 B** (budget 10,485,760; +88,312 B on Task 4's
9,431,744, the XKB request and event code of x11rb's new `xkb` feature plus the labels), Windows
**6,399,781 B** (budget 8,388,608; +16,747 B on 6,383,034), Linux arm64 8,464,576 B (8,449,232 B at
18d2c4d). No new `windows` feature or crate; Linux gains x11rb's `xkb` feature (the XKB group,
keyboard and map notifications that tell the labels when the layout changed).

Wake-ups and CPU: `--probe idle|typing`, 20 s, arm64 release, Large cat, 18d2c4d (base) against
this head, alternated in one Docker session (Xvfb, openbox). Frames were 20.0 fps idle and 30.0 fps
typing every run.

| Run | Base CPU, wake-ups | Head CPU, wake-ups |
|---|---|---|
| idle, round 1 | 5.52 %, 830 | 5.48 %, 807 |
| idle, round 2 | 5.52 %, 809 | 5.45 %, 800 |
| typing, round 1 | 9.92 %, 1238 | 9.71 %, 1213 |
| typing, round 2 | 10.11 %, 1230 | 9.83 %, 1201 |

No change: the labels are made at the start, on a layout change and when the gate opens, and the
layout is asked of the OS on the existing 2 s tick; no thread or timer was added.

## Task 7: the hide shortcut and launch at login

Sizes (release, `--locked`): Linux x86-64 **9,551,168 B** (budget 10,485,760; +31,112 B on Task 6's
9,520,056), Windows **6,437,469 B** (budget 8,388,608; +37,688 B on 6,399,781), Linux arm64
8,534,344 B (8,464,576 B at 1867972). New: the `windows` crate's `Win32_System_Registry` feature
(the Run key); no new crate.

Wake-ups and CPU: `--probe idle|typing`, 20 s, arm64 release, Large cat, 1867972 (base) against
this head, alternated in one Docker session (Xvfb, openbox). Frames were 20.0 fps idle and 30.0 fps
typing every run.

| Run | Base CPU, wake-ups | Head CPU, wake-ups |
|---|---|---|
| idle, round 1 | 5.35 %, 810 | 5.47 %, 805 |
| idle, round 2 | 5.48 %, 808 | 5.56 %, 815 |
| typing, round 1 | 9.65 %, 1214 | 9.95 %, 1208 |
| typing, round 2 | 9.54 %, 1207 | 9.86 %, 1205 |

No change beyond noise: the shortcut is one comparison per key down in the flow, Windows registers
it with the OS, and no thread or timer was added.

## Task 8: the first-run window

Sizes (release, `--locked`): Linux x86-64 **9,846,664 B** (budget 10,485,760; +295,496 B on Task 7's
9,551,168), Windows **6,503,093 B** (budget 8,388,608; +65,624 B on 6,437,469), Linux arm64
8,797,808 B (8,534,592 B at 29cc6de).

**The Copy button's clipboard.** egui-winit's `clipboard` feature (arboard's X11 side, plus
smithay-clipboard and `image` it brings; Linux only, so Windows ships none of it): measured alone, before
the window's code existed, at **+229,904 B** on Linux x86-64 (9,551,168 to 9,781,072 B), under the
0.3 MB (314,573 B) limit; the window's own code is the rest (arm64: 6,216 B without the feature,
263,216 B with it). Kept. Wake-ups, arm64 release, `--probe idle --open welcome --keep-open`, 10 s,
three rounds alternated, with and without the feature: 810, 813, 807 against 809, 808, 813; no
thread of its own appears while the window is open (the counts, 10 to 12, jump by one between runs
with or without it). The cat's own loop never creates egui-winit's `State`, so with the window closed
the clipboard isn't even opened.

Wake-ups and CPU: `--probe idle|typing`, 10 s after the 10 s warm-up, arm64 release, Large cat,
29cc6de (base) against this head, alternated in one Docker session (Xvfb, openbox), the window
closed (CPU on this VM is noisy: 7.5 to 12 % for the same binary; compare the wake-ups):

| Run | Base wake-ups | Head wake-ups | Head, window open (`--open welcome --keep-open`) |
|---|---|---|---|
| idle, round 1 | 402 | 405 | 815 |
| idle, round 2 | 421 | 407 | 808 |
| typing, round 1 | 600 | 605 | 861 |
| typing, round 2 | 600 | 601 | 947 |

Frames were 20.0 fps idle and 30.0 fps typing every run. Closed: no change. Open and untouched: no
pass at all (`0 passes`), only the waving or typing pane's 200 frames redrawn in its own rectangle,
which is the other ~400 wake-ups (the cat's frame and the pane's, as with Settings' ▶ preview); the
typing rows add the pane's typing frames on top (the pane's own pacer, 30 fps while it types).
Opening the window costs about 8.5 MB resident and two threads (egui, the X connection), all gone
when it closes (rss 20.7 to 15.7 MB after).

Wine: `ui_welcome` (10), `probe` (5) and `ui_settings` (15) pass under Wine 10 (the goldens match
on Windows too). `ui_stats` hangs under Wine in this image (a popover test; the file is unchanged
by Task 8) and was not run to the end.

## Phase 4b's end (Task 9: the design pass)

Task 9 gave the three windows one look (`ui::style`: the type scale, the 8-pt grid, colours
chosen for contrast, focus rings) and re-recorded their goldens. No new crate or feature.

**Sizes** (release, `--locked`, stripped, cross-built in Docker as Tasks 8–11 measured them):

| Target | Binary | gzip -9 | Budget | Headroom | Change (Task 8's end) | Change (phase 4a's end) |
|---|---|---|---|---|---|---|
| Linux x86-64 (cross-built, gcc) | **9.86 MB** (9,864,768 B) | 4.17 MB | 10,485,760 B | **0.62 MB** | +18,104 B | +3.85 MB |
| Windows x86-64 (cross-built, mingw) | **6.52 MB** (6,517,803 B) | 2.87 MB | 8,388,608 B | 1.87 MB | +14,710 B | +3.50 MB |
| Linux arm64 (Docker) | 8.80 MB (8,799,968 B) | 3.80 MB | | | +1,408 B (vs 8,798,560 B at 70c76d0, built in the same session) | +3.17 MB |

`NEEDED` is unchanged on Linux (libxkbcommon, libxkbcommon-x11, libgcc_s, libm, libc). The Linux
x86-64 binary sits 0.62 MB under its 10 MB budget; the plan expected about 9.3 MB, and the first
run's clipboard (+0.23 MB, Task 8), the senses, labels, hotkey and autostart (Tasks 5–7,
+0.18 MB) and the statistics (+0.08 MB, Task 4) are most of the difference. The artifacts CI
builds are MSVC's on Windows (±10 % of mingw's).

**CPU.** Docker `catav-t9`, Xvfb + openbox, arm64 release, Large cat at 1×, 10 s measured after
the 10 s warm-up, one session: 70c76d0 (base, built in the same session) and this head
alternated, then the windows open; the busy VM is three busy loops on the other vCPUs (closest to
the render bench), the quiet VM the probe alone (4–5× the busy figures, noisy). "Settings open"
is `--probe idle --open settings --keep-open` (General, untouched); "preview" is `--probe idle
--preview reactions` (Behavior, Reactions' "In the zone": the preview's cat types throughout).

| Run | Busy VM: CPU (round 1, 2) | Busy: wake-ups / 10 s | Quiet VM: CPU | Quiet: wake-ups | Settings painted while measured |
|---|---|---|---|---|---|
| Settings closed, idle — base | 1.86 %, 1.74 % | 230, 232 | 7.10 %, 7.83 % | 404, 411 | — |
| Settings closed, idle — head | 1.89 %, 1.85 % | 228, 229 | 6.72 %, 5.49 % | 404, 403 | — |
| typing — base | 3.62 %, 3.43 % | 338, 319 | 9.54 %, 12.76 % | 606, 606 | — |
| typing — head | 3.65 %, 3.45 % | 327, 319 | 10.60 %, 12.29 % | 604, 612 | — |
| Settings open, untouched — head | 1.90 %, 1.81 % | 238, 232 | 7.15 %, 7.54 % | 420, 420 | 0 passes, 0 pane frames |
| a ▶ preview playing — head | 5.75 %, 5.42 % | 528, 441 | 15.32 %, 19.70 % | 964, 921 | 0 passes, 300–301 pane frames |

Every run kept 20.0 fps idle and 30.0 fps typing (20.1 and 30.1 in a few: one frame more in the
window), every frame presented.

- **Settings closed: unchanged.** Base and head are the same within noise in both VMs, the
  wake-ups the same (the design pass touches only what runs while a window is open).
- **Settings open and untouched: the cat's idle.** No pass and no pane frame while measured, CPU
  within noise of idle; the loop wakes about 1.6 times a second more (420 against 404 in 10 s),
  the X events Task 3 measured (no paint behind them).
- **A preview playing: 1.57× the cat's typing** on the busy VM (5.59 % against 3.55 %), under the
  plan's ≤ 2×; egui doesn't run, the pane is stepped and presented alone at 30 fps.
- **Typing:** 3.45–3.65 % busy, the 4a figure (3.40 %).

On a typical x86 laptop phase 4a's estimate stands (the M4's figures ×2–4: idle 3.0–7.6 %, asleep
1.5–3.9 %, typing 6.1–15 % against 3 / 1.5 / 10 %); a preview adds about one more typing cat while
it plays. Under Wine the Windows build's CPU and wake-up figures still don't count ("Wine's figures
don't count" above).

## The final fix wave: the first-run window's cat, and a pane that rests

The final review found that a window's cat pane rested only while its window was minimized, so
the first-run window (shown at every launch until Start, its cat waving or typing) cost a second
cat for as long as it stayed open behind other windows, and that no CPU figure had it open. The
fix (FW4): a pane rests, holding its frame and its clock, while its window is unfocused or covered
whole (winit's `Focused(false)`, and `Occluded(true)` where X11 reports it), and plays on from
there when the window is back; every pane (Settings' previews and Cat tab too), not the desktop cat.

Docker `catav-t9`, Xvfb + openbox, arm64 release, Large cat at 1×, `--probe idle --seconds 10`
after the 10 s warm-up; "open" is `--open welcome --keep-open` (its Hello step, the waving cat);
"unfocused" is the same with `xmessage` started 4 s in, which openbox gives the focus (checked with
`xdotool getwindowfocus`: "xmessage"; "Welcome to Catav" when focused). Base 5a85895 and this head
alternated in one session, two rounds, the quiet VM then the busy one (three busy loops on the
other vCPUs). Pane frames are those the window painted while measured; every run kept 20.0 fps
(20.1 in two closed runs), every frame presented.

| Run | Busy VM: CPU | Busy: wake-ups / 10 s | Quiet VM: CPU | Quiet: wake-ups | Pane frames |
|---|---|---|---|---|---|
| first-run window closed — base | 1.93 %, 2.11 % | 234, 231 | 7.77 %, 7.04 % | 405, 409 | — |
| first-run window closed — head | 1.98 %, 2.29 % | 223, 240 | 7.27 %, 6.75 % | 407, 410 | — |
| open, focused — base | 3.92 %, 4.02 % | 460, 444 | 12.99 %, 11.38 % | 813, 420 | 200, 200 |
| open, focused — head | 3.92 %, 5.21 % | 442, 444 | 12.85 %, 12.73 % | 754, 805 | 200, 200 |
| open, unfocused — base | 4.35 %, 4.12 % | 445, 456 | 12.46 %, 12.83 % | 418, 821 | 200, 200 |
| **open, unfocused — head** | **2.02 %, 2.06 %** | **235, 240** | **7.29 %, 6.66 %** | **420, 421** | **0, 0** |

An earlier session the same day, base only, measured the same: closed 1.98 / 2.12 % busy (222,
233 wake-ups), open and focused 4.18 / 4.05 %, open and unfocused 4.06 / 4.17 % with 200 pane
frames.

- **Before:** the first-run window open costs about a second idle cat whether it has the focus or
  not: 2.0× the CPU (busy 4.0–4.4 % against 1.9–2.1 %), 200 pane frames in 10 s. On a typical x86
  laptop (×2–4) that is 8–18 % for as long as the window is left open behind other windows.
- **After, unfocused:** within noise of the window closed (busy 2.02 / 2.06 % against 1.98 /
  2.29 %, the same wake-ups), no pane frame. **Focused:** unchanged, as the brief asked (the cat
  the person is looking at plays: 3.9–5.2 % busy).
- The wake-ups alone don't tell the pane's frames: when its 20 fps falls in step with the cat's,
  one wake-up serves both (base's 418 and 420 with 200 pane frames). The pane frames are the
  measure.

**Sizes** (release, `--locked`, stripped, cross-built in Docker as before): Linux x86-64
**9,865,344 B** (budget 10,485,760 B; headroom 620,416 B = 0.59 MiB / 0.62 MB; +576 B on Task 9's
9,864,768), gzip -9 4,167,191 B; Windows x86-64 (mingw) **6,519,559 B** (budget 8,388,608 B; +1,756
B on 6,517,803), gzip -9 2,871,650 B; Linux arm64 8,800,616 B (the measured head, before a
clippy-only rewrite of one expression; +648 B on base 5a85895's 8,799,968, built in the same
session). No crate or feature added.
