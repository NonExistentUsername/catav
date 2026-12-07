# Phase 4b handoff: Settings, statistics and the first run on Windows and Linux (2026-12-07)

Phase 4b (`docs/superpowers/plans/2026-12-04-desktop-settings.md`, branch `feature/desktop-settings`)
gave the Windows and Linux app (`rust/catav-desktop`) what the Mac's has around the cat: Settings
(General, Cat, Behavior with its ▶ previews, Privacy, About), the statistics popover from the tray,
the first-run window, battery and headphones, keycap labels in the person's layout, the hide
shortcut, launch at login, settings that are saved, and a second launch that opens Settings. All
three windows are egui, laid out in the one desktop program and painted by the app's own CPU
raster into softbuffer: no GL, no GPU stack, no second process. The Mac is unaffected: `make
test`, `make ca-parity`, `snap_hashes.txt`, the golden traces and catav-ffi's C ABI are unchanged.

**The big caveat, as in phase 4a.** Nothing ran on a real Windows PC or a real Linux desktop, and
nothing was pushed, so CI has never run. Everything marked verified below ran on the Mac or in
Docker on the Mac (arm64 Linux under Xvfb and openbox; the Windows build cross-compiled with
mingw and run under Wine 10 on amd64 emulation). The try checklists below are what only real
machines can settle.

## Where it ended

**Commits** (`main..feature/desktop-settings`; the first is the plan):

| Commit | What |
|---|---|
| `a1cd8c5` | docs: the phase's map, the egui spike and the plan |
| `954a645`, `e37bb73` | Task 1: the window host (egui on the CPU, softbuffer on Windows too); Settings from the tray and a second launch; review fix (raising a minimized Settings on Linux) |
| `5088aa6` | Task 2: the Settings model and its one `apply` path in `catav-shell`; settings saved |
| `a6698e6` | Task 3: Settings' tabs generated from the core's catalog, the ▶ previews (a cat pane that redraws only its rectangle) |
| `eb5fad6`, `d3a9b5c` | Task 4: the statistics popover and the tray's Statistics…, Settings…, Nap Now; review fix (the model made only for a redraw) |
| `3dda4f8`, `96f0339`, `18d2c4d` | Task 5: battery and headphones; rulings R5, R6; review fixes (`pactl` untranslated, the probe ticks the senses) |
| `f7eb878`, `1867972` | Task 6: keycap labels in the active layout, the ISO keyboard remembered; the XKB group switch tested against a real X server |
| `d4613fc`, `29cc6de` | Task 7: the hide shortcut and launch at login; review fix (recording ends when Settings closes, blurs or leaves General) |
| `7d7b3a7`, `9965538`, `70c76d0` | Task 8: the first-run window; R13's serde_json bump; review fix (the Keys step's warning, xdotool in CI) |
| Task 9 | the design pass, the UI screenshots and goldens in CI, this note |

**What runs where** (phase 4a's table still holds for the cat; this is what 4b added):

| | Windows 10/11 x86-64 | Linux x86-64 (X11, XWayland) |
|---|---|---|
| Settings, statistics, first run | winit windows on the app's one loop; egui laid out, painted by `ui::raster` into softbuffer (GDI) | the same; softbuffer's X11 SHM put |
| A ▶ preview | its cat stepped and drawn without egui, only its damage presented (`present_with_damage`) | the same |
| Light or dark | the app mode (winit's system theme) | the XDG portal's `color-scheme`, read as a window opens (light without a portal) |
| Coming to the front | from the tray, with the foreground rights the click gives; no injected Alt reaches the cat (Review Focus 2) | the tray click's XDG activation token (ksni), or the launch's |
| The statistics | a popover next to the tray icon on a left click; Statistics… in the menu opens it at the display's top right | a popover by the tray on a left click (the Show Cat switch moved into it) |
| Battery | `GetSystemPowerStatus` | `/sys/class/power_supply/BAT*` (R4, R5) |
| Headphones | the default render endpoint, read every 2 s on a thread | `pactl subscribe` with `LC_ALL=C` (R6) |
| Keycap labels | `ToUnicodeEx` with the foreground layout, looked at on the 2 s tick | the X server's XKB keymap and group (XKB notifications) |
| The hide shortcut | `RegisterHotKey`, Ctrl+Alt+Win+C (not at the lock screen: R12) | matched in the key flow from evdev, Ctrl+Alt+Super+C (first press only: R9) |
| Open at login | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `Catav` | `~/.config/autostart/catav.desktop` |
| The first run's Copy | none (no commands to copy) | arboard's X11 clipboard (egui-winit's `clipboard` feature, Linux only) |
| Files | `%APPDATA%\Catav\prefs.json`, `settings.json` | `~/.config/catav/prefs.json`, `settings.json` |

**What was verified, and how** (Task 9's final runs, on its commit's tree):

| Check | How | Result |
|---|---|---|
| The portable suite (core, draw, snap, shell, desktop) | Docker `catav-t9` (Rust 1.92, bookworm, arm64), `--privileged`, `dbus-run-session -- xvfb-run`; sources copied in with `tar -m` and checked against the host's sha256 sums | 997 passed, 2 failed, 1 ignored; `catav-desktop` again on the final UI code: 156 passed, the same 2 failed. The 2 are the uinput keys tests (`the_reader_reads_a_keyboard_plugged_in`, `the_reader_stops_reading_a_keyboard_it_may_no_longer_read`): this VM has no evdev devices, as at every task since Task 1 |
| The Mac | `make test`; `make ca-parity SIZES="140 240"` | 75 Swift tests and 1015 Rust tests passed; parity 1061 frames at each size, 0 failed (the 8 known deviations at 140 pt) |
| Clippy, `-D warnings` | the Mac (`catav-desktop`, all targets), Linux arm64 and `x86_64-pc-windows-gnu` in Docker | clean |
| Licenses, advisories, bans, sources | `cargo deny check` | ok (R13's serde_json bump) |
| The windows' pixels | the UI goldens (`raster_matches_golden`, `tabs_match_golden`, `the_window_matches_golden`, `steps_match_golden`): the Mac (arm64), Linux arm64 in Docker, the Windows build under Wine (x86-64 on amd64 emulation) | match on all three |
| The look (Task 9) | `tests/ui_style.rs`: contrast from the colours, the type scale, the grid, a focus ring at every Tab stop; the fit tests (`every_tab_fits_the_window`, `every_step_fits_its_window`, `the_window_is_as_tall_as_what_it_shows`) | pass on the Mac and in Docker; under Wine the 4 quick ones (the focus sweep is skipped there: dozens of emulated debug passes) |
| The smoke run | `scripts/desktop-smoke.sh` under Xvfb in Docker (DejaVu Sans as the system face) | OK: the cat at 20.0 fps; Settings with each tab, the statistics and the first-run window opened, shown, screenshotted and closed, the cat at 20.0 fps after each; the first run shown again until Start |
| Windows | mingw cross-build in Docker; every `catav-shell` and `catav-desktop` test executable under Wine 10 (`--test-threads=1`) | 39 of 40 executables pass (221 tests, 1 ignored), and `ui_host`'s other 4. Its `settings_closed_costs_nothing` panics in winit 0.30.13 (`platform_impl/windows/window.rs:1194`, `left: -2147467262`, E_NOINTERFACE) and the run hangs — the same at base 70c76d0 (built and run here); `ui_stats` passes 13 with its `host::stats_popover_closes_on_focus_loss` skipped (the same panic, known since Task 8). Both are this Wine image's; their checks are on the Windows try checklist |
| CPU | `--probe` in Docker, base and head in one session (below) | Settings closed unchanged; open and untouched paints nothing; a preview 1.57× typing |
| CI | never ran (nothing pushed); the workflow parses (Ruby's YAML), its smoke script passes shellcheck, the new goldens step's command run on the Mac | unverified until a push |

## Sizes against 10 / 8 MB

Release binaries as cargo writes them (`strip = true`), cross-built in Docker at the end of Task 9
(`desktop-cpu.md`, "Phase 4b's end"). Budgets (a planning ruling): 10 MB on Linux x86-64, 8 MB on
Windows.

| Target | Binary | gzip -9 | Budget | Headroom | Phase 4a's end |
|---|---|---|---|---|---|
| Linux x86-64 (cross gcc) | **9.86 MB** (9,864,768 B) | 4.17 MB | 10 MB (10,485,760 B) | **0.62 MB** | 6.01 MB |
| Windows x86-64 (mingw; CI builds MSVC, ±10 %) | **6.52 MB** (6,517,803 B) | 2.87 MB | 8 MB (8,388,608 B) | 1.87 MB | 3.02 MB |
| Linux arm64 | 8.80 MB (8,799,968 B) | 3.80 MB | — | — | 5.63 MB |

The plan expected about 9.3 MB on Linux x86-64; the first run's clipboard (+0.23 MB, Linux only),
the senses, labels, hotkey and autostart (+0.18 MB) and the statistics (+0.08 MB) make the rest.
**0.62 MB is what's left** for anything else on Linux: AccessKit alone (+0.75 MB with a patch)
wouldn't fit without trimming (the 4a handoff's levers: the desktop crate's `opt-level = 3` only
where pixels are converted, a smaller StatusNotifierItem than ksni) or a further raise. `NEEDED` is
unchanged (libxkbcommon, libxkbcommon-x11, libgcc_s, libm, libc).

## CPU

The user's target is unchanged: app CPU at the Large size on a typical laptop, **≤ 3 % idle,
≤ 1.5 % asleep, ≤ 10 % typing**, each of one core. There is still no laptop measurement: the
figures below are Docker on the M4 (arm64, Xvfb, openbox; `desktop-cpu.md`, "Phase 4b's end"),
base 70c76d0 and the final head alternated in one session, 10 s after the 10 s warm-up, 1×.

| Run | Busy VM (closest to the render bench) | Quiet VM | Settings painted |
|---|---|---|---|
| Settings closed, idle (base → head) | 1.86, 1.74 % → **1.89, 1.85 %** | 7.10, 7.83 % → 6.72, 5.49 % | — |
| typing (base → head) | 3.62, 3.43 % → **3.65, 3.45 %** | 9.54, 12.76 % → 10.60, 12.29 % | — |
| Settings open and untouched | **1.90, 1.81 %** | 7.15, 7.54 % | 0 passes, 0 pane frames |
| a ▶ preview playing | **5.75, 5.42 %** (1.57× typing; target ≤ 2×) | 15.32, 19.70 % | 0 passes, 300–301 pane frames |

Settings closed costs what phase 4a's cat does (the same wake-ups: 404 against 404–411 in 10 s on
the quiet VM). Open and untouched, it paints nothing; the loop wakes about 1.6 times a second
more (X events, no paint). A playing preview costs about a second typing cat, egui not running.
Frames held at 20.0 / 30.0 fps in every run.

Against the target, phase 4a's estimate stands: the M4's figures ×2–4 for a mid-range x86 core
give idle 3.0–7.6 %, asleep 1.5–3.9 %, typing 6.1–15 % — idle and asleep meet the target only on a
core at most about 2× slower than the M4, so d-CPU (with the user's OK) stays the first lever once
a real laptop has been measured (the Windows try checklist's probe lines, now with `--open
settings --keep-open` and `--preview reactions` too). Wine's figures still don't count.

## The design pass (Task 9)

Every window was reviewed against the Mac's (`build/uisnap/`) at 1× and 2×, light and dark, and
measured rather than eyeballed. The look now lives in one module, `ui::style`, which every
window's egui context gets (`style::install`, from the painter):

- **One type scale:** 11 (captions, footnotes, the chart's days), 13 (body, buttons), 15
  (headings, the popover's name, the privacy promise) and 22 pt (the first run's headings, the
  tiles' figures, About's name). egui's Small was 9 pt, unreadable at 1×.
- **The 8-pt grid:** page margins and a group's sides 16, rows 32, controls 24, 16 between groups,
  24 above a heading, 4-pt half steps inside a control. A test reads every `add_space` in
  `src/ui` and egui's spacing.
- **Contrast** (WCAG 2, computed from the colours; light / dark): secondary text was 2.9 / 2.5–2.7:1
  (egui's weak text) and is 4.8–5.1 / 5.4–6.2:1; dark body text on a group was 4.50:1 and is
  11.4:1; the warning red was 3.3:1 on dark and is 5.4:1; today's gold bar was 2.0:1 in light (the
  Mac's #E0A800) and is 3.4:1 (#B07F00), dark unchanged at 11.8:1; the other days' bars were
  1.4 / 1.5:1 and are 3.2 / 3.1:1; a switch that is on was 1.65 / 2.05:1 against its group and is
  6.3 / 3.1:1.
- **Focus rings:** the swatches, the accessory tiles and the popover's rows showed no keyboard
  focus at all, the ▶ buttons and switches only egui's 1-pt outline; every control now shows a
  2-pt ring in the focus blue (outside a filled button, where egui's would sit on the fill), and
  a scroll area brings a focused control that is out of view into view (egui doesn't).
- **Aligned columns:** Behavior's options are switches on the right like the Mac's (they were
  checkboxes, their labels indented); the size, the scene and the tabs are one segmented
  picker; the accessories are a row of the Cat tab's group (it didn't fit the window at 1×).
- **Nothing clipped at 1×:** at the new sizes Privacy's status lines ran past the window (they now
  wrap) and the Cat tab's tiles past its bottom (now a row); the popover measures its height
  from its laid-out content each pass (its hand-summed height would have clipped the last rows
  under a taller system face: a Task 4 minor), with the Mac's two row groups. Tests check every
  widget's edges in each tab and each first-run step.

What it didn't change: R3 (the preview's cat at 240 pt), R14 (the udev commands in the
proportional face), no AccessKit, no bold face (only regular faces are loaded: headings get size,
not weight), and nothing of the cat's drawing (`catav-draw`, `catav-core`, `catav-ffi`).

## The Windows try checklist: additions

Phase 4a's list (`2026-12-04-phase4a-handoff.md`, "The Windows try checklist") still stands; on the
same PC, with the CI artifact, add:

**Settings, the statistics and the first run**
- [ ] Tray › Settings… brings Settings to the front with the keyboard focus, and no key reaches
  the cat as it opens (no Alt: the paws don't move, `%APPDATA%\Catav\stats.json` doesn't grow).
  Minimize it, choose Settings… again: it comes back. Launch the exe a second time: Settings opens.
- [ ] A left click on the tray icon opens the statistics next to it, above the taskbar; a click
  elsewhere or Escape closes it; Tray › Statistics… opens it at the display's top right.
- [ ] Close Settings (✕, Alt+F4), the statistics and the first-run window: only that window goes,
  the cat keeps running.
- [ ] First run (an empty `%APPDATA%\Catav`): the window comes; closing it early brings it back at
  the next launch; Start doesn't. SmartScreen's warning, if it shows, matches the Keys step.
- [ ] Windows' app mode dark (Settings › Personalization › Colors): the windows open dark.
- [ ] Tab through Settings: every control shows the blue ring; Behavior scrolls to it. Segoe UI
  everywhere, nothing clipped at 100 % (the goldens are Noto Sans; Segoe's metrics differ a
  little).

**DPI across monitors**
- [ ] Settings on a 100 % monitor, dragged to a 150 % one (and back): crisp text and cats, the
  same layout in points; a ▶ preview playing across the move. Change the scale with Settings
  open. The statistics popover on a 150 % monitor's tray.

**The hotkey**
- [ ] Ctrl+Alt+Win+C hides and shows the cat from any app, also typing in a password field (no
  key counted). Record another in General; a chord another app owns says "Another app uses this
  shortcut" (R10). Start recording, close Settings, press Ctrl+C in Notepad: the shortcut is
  unchanged. At the lock screen it does nothing (R12).

**The Run key**
- [ ] Open at login on: `HKCU\...\Run` has `Catav` = the quoted path of the exe; sign out and in:
  the cat starts. Off removes it. Turned off in Task Manager › Startup apps (`StartupApproved`),
  General still says on (a deferred minor).

**Headphones on real endpoints**
- [ ] With Headphones on: wired headphones in the jack, a USB headset, Bluetooth headphones, and
  switching the default output in the sound flyout: the cat puts its headphones on within about
  2 s and takes them off for speakers. A Bluetooth speaker shouldn't count (the endpoint's form
  factor, and `PKEY_Device_EnumeratorName` read through `IMMDevice`, which Wine couldn't show).

**The layout-switch labels**
- [ ] Settings › Cat's cat and a ▶ preview in your layout; switch layouts (Win+Space: US, German,
  Ukrainian): the keycaps follow within about 2 s (Y and Z swap, Cyrillic). Wine only had a
  stand-in for `WinLabels`' source.

**Battery** (a laptop)
- [ ] Battery on: running low, the cat droops; on the charger, it perks up.

**The probe with the windows open**
- [ ] `start /wait catav-desktop.exe --probe idle --open settings --keep-open`, and with
  `--preview reactions`: the ENERGY lines beside the plain idle and typing ones (the CPU section).

## Linux desktops to try

The 4a table (the cat on GNOME, KDE Plasma 6, Cinnamon, Xfce) stands. For 4b, on each:

| Desktop | Check |
|---|---|
| All | Settings from the tray menu and from a second launch comes to the front with the focus; the statistics from a left click on the tray, closed by a click elsewhere or Escape; the first-run window at the first launch (an empty `~/.config/catav`); Copy then paste the commands in a terminal (without a clipboard manager, Copy then Start loses them: a deferred minor); Open at login writes `~/.config/autostart/catav.desktop` and the cat starts at the next login; Headphones through `pactl` (PulseAudio, or PipeWire's pulse server; a `pactl` without `--format=json`, PulseAudio before 16 — check Ubuntu 22.04's 15.99 — counts as available but never answers: a deferred minor); Battery from `BAT*`. |
| GNOME (Wayland, XWayland) | **Focus through the activation token**: Settings from the AppIndicator menu should come forward, not as a "Catav is ready" notice. **The portal's dark mode** (Settings › Appearance › Dark): the windows open dark (read as each opens; no live follow). GNOME's own layout switcher isn't seen through XWayland (the labels stay in the first layout). Whether GNOME takes Ctrl+Alt+Super+C. |
| KDE Plasma 6 (Wayland, XWayland) | **Focus through the activation token** (KWin's focus-stealing prevention set to its default and to High). **The portal's dark mode** (a dark global theme, through xdg-desktop-portal-kde). The popover closing on a click elsewhere. Layout switching (X11 or XWayland: the XKB group). |
| Cinnamon, Xfce (X11) | The XKB group switch from the desktop's own layout applet relabels the keys (tested against Xvfb's XKB, not a real desktop's switcher). No portal: light only. |

## Carries into phase 5

- **Packages:** a Windows installer or zip with the notices (SmartScreen: signing), Linux packages
  (.deb, .rpm, AppImage or Flatpak) with the udev rule; an AppImage's autostart entry must name
  `$APPIMAGE`, not the mounted executable (Task 7's carry).
- **The Mac DMG's third-party notices** (phase 4a's ruling): the Rust crates through catav-ffi,
  `scripts/third-party-notices.py --package catav-ffi --target aarch64-apple-darwin`.
- **The purr sound:** Petting's purr options are hidden on the desktop until a sound exists.
- **AccessKit, if wanted:** +0.75 MB on Linux x86-64 with a patch to egui-winit (+1.21 MB stock),
  plus duplicate crates; Settings' controls already carry their roles and labels (the tests read
  them through AccessKit's consumer).
- **CI's first run:** push the branch before merging (as phase 4a's handoff says); the UI goldens
  on the real macOS, Linux and Windows runners (any frame that misses is uploaded as
  `ui-actual-<os>`); drop `continue-on-error` from the Windows smoke step once it's green.
- **CPU on real hardware**, and d-CPU only with the user's OK (phase 4a's handoff, CPU).
- **Optional:** a bold face for headings (a Noto Sans Bold subset); R3's 320 pt preview; R14's
  monospace commands (a fontconfig `monospace` lookup).

## Rulings

The plan's own (made while planning; the plan, "Rulings made while planning"):

- **Ruling:** Settings uses egui with the app's own CPU raster into softbuffer, not GL. The reason: GL loads a driver into the always-running cat for good (+27 MB anonymous, +61 MB file-backed memory and +9 threads under llvmpipe), and leaves machines without usable GL with no Settings at all. The CPU path draws the same pixels within 1/255 (spike §1). **Cost if wrong:** previews cost more CPU on slow machines. The GL backend is a ~205-line module behind the same interface (+0.15 MB).
- **Ruling:** the Linux x86-64 budget becomes 10 MB and Windows stays at 8 MB. This follows the user's "raise budget", with the spike's measured 8.98 MB plus the real form (expected about 9.3 MB). **Cost if wrong:** a later feature needs a further raise.
- **Ruling:** no AccessKit (screen readers) in 4b. It costs +0.75 MB on Linux x86-64 even with a patch to egui-winit (+1.21 MB stock), plus duplicate crates. The cat is a visual companion, and the Settings controls are standard. **Cost if wrong:** screen-reader users can't read Settings until it's added. Flagged to the user at plan review.
- **Ruling:** keys typed into Catav's own windows reach the cat like any typing, as on the Mac, whose event tap is global too. **Cost if wrong:** the stats count a few Settings keystrokes.
- **Ruling:** the hide shortcut defaults to Ctrl+Alt+Win/Super+C, the Mac's ⌃⌥⌘C with ⌘ as Win. Ctrl+Alt alone is AltGr on many layouts (Polish Ctrl+Alt+C types "ć"). **Cost if wrong:** a clash with a desktop's own binding; the person can record another.
- **Ruling:** the stats window opens on a left click of the tray icon, as the Mac's menu-bar popover does, and the right-click menu keeps the actions. Phase 4a's Linux left click (Show) moves into the popover's Show Cat switch. **Cost if wrong:** one more click to show a hidden cat on Linux.
- **Ruling:** headphones on Windows poll the default endpoint every 2 s on a sensor thread instead of implementing `IMMNotificationClient`. Linux uses `pactl subscribe`. It's simpler, and the cost is one cheap read every 2 s. **Cost if wrong:** up to 2 s of lag when headphones are plugged in.
- **Ruling:** Petting's purr options are hidden on the desktop until a sound exists (spec: the purr is "Later"). **Cost if wrong:** none; they return with the sound.

Made during execution, verbatim from the ledger (which is gitignored):

- Ruling R1: Task 1 adds the tray's Settings… item; Task 4 adds Statistics… and Nap Now and keeps Settings… — the plan names Settings in both — cost if wrong: none (menu order set in T4).
- Ruling R2: Task 8 may add a third CatPane mode (a wave via ActivityRequested{wave}) — the welcome step needs it and T3 doesn't define it — cost if wrong: a small CatPane API change in T8.
- Ruling R3: keep the Settings preview cat at 240 pt (Mac 320 pt) — 320 pt (1.78× area) would put a preview at ~2.5× the cat's typing CPU, over the plan's ≤2× target — cost if wrong: previews smaller than the Mac's; a one-constant change (behavior.rs:27) if the user prefers 320. Flag to the user at the end.
- Ruling R4: a Linux machine with several BAT* uses the first one in name order that has a readable capacity — KISS, matches the Mac's single internal battery — cost if wrong: a laptop with two batteries shows one battery's level
- Ruling R5: Linux "Not charging" counts as on the charger — the brief's rule is "counts as on AC" and a laptop held at a charge limit is plugged in (the Mac reports AC power then) — cost if wrong: one word in battery.rs.
- Ruling R6: a Linux Bluetooth sink counts as headphones when its device.form_factor is headphone, headset or hands-free, OR when it has no form factor (the Mac's rule: Bluetooth always, since it can't tell); an explicit other form factor (speaker, car, hifi, portable…) is off — the brief chose form factors but many sinks lack one, and the spec says "as on the Mac" — cost if wrong: a Bluetooth speaker with no form factor counts as headphones, exactly as on the Mac.
- Ruling R7: the remembered ISO keyboard is already wired (Task 2: app.rs:1184-1188 learns it via Change::IsoKeyboard; app.rs:1434 starts PcIso) — Task 6 adds iso_is_remembered (may pass on first run; recorded as a test of Task 2's untested glue, not a TDD breach) and the relabel on an ISO switch — cost if wrong: none, the test pins it either way
- Ruling R8: accept the core-remap group-2 smoke screenshot in place of the brief's "setxkbmap de" screenshot — Xvfb recompiles plain US after setxkbmap/xkbcomp (wrapper logs in task-6-report) — cost if wrong: no screenshot of a real de symbols layout; CI's Ubuntu runner may manage it in Task 9.
- Ruling R9: the Linux hide shortcut matches only a key's first press (evdev value 1, not autorepeat 2), so holding the chord toggles once — the brief says "each key-down" — cost if wrong: none visible; a held chord flickering the cat would be the alternative
- Ruling R10: if RegisterHotKey fails (another app owns the chord), the General tab shows "Another app uses this shortcut" next to the recorder and the shortcut stays saved — the brief is silent; the Mac's recorder warns too — cost if wrong: one string
- Ruling R11: the recorder takes chords only from keys that passed the gate (Settings is never a password field); an unreadable catav.hideShortcut value falls back to DEFAULT (Review Focus 3) — cost if wrong: none
- Ruling R12: on Windows the hide shortcut isn't delivered at the lock screen (RegisterHotKey doesn't reach the secure desktop); Review Focus 4's "at the lock screen" holds on Linux only — the cat isn't drawn on the secure desktop, so there's nothing to hide — cost if wrong: none visible.
- Ruling R13: bump serde_json to ≥ 1.0.157 for RUSTSEC-2026-0649/0650 in its own commit on this branch, not a deny.toml ignore — CI's cargo deny must be green and the patch release is semver-compatible; prefs are local files so exposure is low, but an ignore would hide a real advisory — cost if wrong: one Cargo.lock line to revert
- Ruling R14: the Keys step's udev commands render in the proportional face, not monospace as the brief says — fonts.rs maps Monospace to the same faces because egui's built-in fonts are off (Global Constraints) and a system monospace lookup would mean a new catav-draw font-loader path; the text stays selectable and Copy carries it exactly — cost if wrong: commands read less like code (l/1, quotes); a fontconfig `monospace` lookup can be added later

Other decisions the ledger records: the golden PNGs are recorded by the app's own raster
(regression pins, no GL reference: accepted at the pre-flight); Task 7's review accepted "Open at
login" as a switch like its neighbours, not the brief's checkbox; Task 8's note for the final
review (below) on when the Keys step shows the commands.

Task 9's own choices, for the final review: the light theme's gold is #B07F00, not the Mac's
#E0A800 (2.0:1 on the window, under the 3:1 a mark needs), and the other days' bars were darkened
to 3:1 likewise, so the chart is heavier than the Mac's; the accessories are a row of the Cat tab's
group rather than a section of their own, so the tab fits 560 pt; Behavior's options are switches
(the Mac's) rather than checkboxes; headings are 15 pt regular, not semibold (no bold face is
loaded); the popover sizes itself to its laid-out content each pass.

## Deferred minor findings

Every task review's minor findings that were not fixed, verbatim from the ledger ("minor
(deferred)" lines, its carries and its note for the final review); Task 9's fixes are marked.

- Task 1: minor (deferred): portal theme read can block the loop ~0.6–0.9 s if the portal hangs (ReadOne→Read fallback on timeout, new connection per open) — read once off-thread / fall back only on UnknownMethod
- Task 1: minor (deferred): tests/ui_host.rs:381 late-event check vacuous if no late event arrives; real round trip closes via windows.close() not a routed CloseRequested (RF1 end-to-end path unexercised)
- Task 1: minor (deferred): tests/ui_host.rs:225 focus_window source guard weak (nearest #[cfg( heuristic, 3 files) — assert exactly one occurrence in host.rs, zero elsewhere in src/
- Task 1: minor (deferred): desktop-smoke.sh doesn't detect a Settings present failure (screenshot is the app's own frame; "window's pixels:" stderr unchecked); second run overwrites $OUT artifact
- Task 1: minor (deferred): two close mechanisms — Outcome::Close strips Action::Close, so act()'s Action::Close arm is dead for real windows
- Task 1: minor (deferred): fonts.rs:38 copies the whole system face per open (Noto Sans CJK TTC ~19 MB on CJK-locale Linux → +20 MB while open) — cap size or note
- Task 1: minor (deferred): app.rs 1,431 lines — move Probe into its own module before Tasks 3–8; host.rs mixes host/routing/portal (ui/theme.rs would make scheme() testable)
- Task 1: minor (deferred): app.rs:1085 unreachable TrayCommand::OpenSettings arm needs a clearer comment
- Task 2: minor (deferred): app.rs layout_of inserted between random_seed's doc comment and fn random_seed (doc displaced)
- Task 2: minor (deferred): settings.json unknown keys kept only if bool/number (FileStorage::open drops strings/arrays/objects); doc overclaims; no test with an unknown settings key
- Task 2: minor (deferred): Cat::apply / ISO hook / tick_soon (app.rs glue) have no direct tests
- Task 2: minor (deferred): Visible(true) on a visible cat rewrites prefs.json (save only on change)
- Task 2: minor (deferred): Change::Module can switch an unavailable module (UI must not offer it; not pinned by a test)
- Task 2: minor (deferred): TDD red runs missing except Petting (tests written after impl; they pin exact Effects)
- Task 3: minor (deferred): every Slider/TimeOfDay drag step runs Cat::apply → save_settings with fsync on the loop thread (~17 fsyncs dragging 23→6) — save on drag_stopped/lost_focus or batch
- Task 3: minor (deferred): app.rs:383–388 builds the full Model (sections + ModuleSettings clone) for every window event while a window is open (CursorMoved 125–1000 Hz) — pass a &dyn Fn() -> Model
- Task 3: minor (deferred): a preview scrolled out of view keeps rendering at 30 fps (pane_next should be None while rect() is None)
- Task 3: minor (deferred): Cat tab's live demo pane CPU unmeasured and excluded from untouched_settings_paint_nothing — measure and state the exception next to RF5
- Task 3: minor (deferred): ~+2 Hz wake-ups while Settings open+untouched (0 passes, same CPU) — count window events by kind once to name the source
- Task 3: minor (deferred): ▶/■/↻/scene picker, tab-leave drops pane, Cat-tab swatch → Change::Theme untested via clicks
- Task 3: minor (deferred): tests/ui_host.rs:488 asserts "presented as their damage" but counts pane_frames, not Painted::Rect presents
- Task 3: minor (deferred): probe --preview accepts features this computer can't serve (silently measures nothing)
- Task 3: minor (deferred): app.rs 1,614 lines; View::show_page is a probe-only hook on the production trait — move Probe out
- Task 3: minor (deferred): format_g (%g parity) tested on one value only
- Task 4: minor (deferred): ui/host.rs:229 popover is resizable — Alt+drag on openbox/KDE, Win+Up maximizes it on Windows; keep non-resizable (winit resizes from code anyway)
- Task 4: minor (deferred): ui/stats.rs:82 height_for sums heights by hand, no scroll — a wider/taller system font clips the bottom rows; take height from laid-out content [Task 9: fixed — the popover measures its laid-out content each pass and the host follows; `the_window_is_as_tall_as_what_it_shows`]
- Task 4: minor (deferred): ui/host.rs:377-382 popover resized after open is not re-placed — grows under a bottom taskbar
- Task 4: minor (deferred): Windows menu Statistics… opens at the display's top-right; TrayIcon::rect() could anchor it
- Task 4: minor (deferred): ui/stats.rs:158/330 one separator before four rows; Mac has [Pause, Nap] | [Settings…, Quit] [Task 9: fixed — two groups, a line above each]
- Task 4: minor (deferred): ui/stats.rs:168 changed compares raw f64 wpm — repaints every 2 s for ~1 min with no visible change
- Task 4: minor (deferred): doc drift — host.rs:207 UiWindow::open doc, probe.rs:27 "beside the cat", desktop-cpu.md:464 "6.06 MB" should be 6.36 MB [Task 9: the desktop-cpu.md figure fixed; the two doc comments stand]
- Task 4: minor (deferred): tray tests no RED run; 400 ms reopen guard and Action::OpenSettings untested; tests/ui_stats.rs:271 weak assertion
- Task 4: minor (deferred): desktop-cpu.md ~line 27 still says "CPU: not re-measured" above the Task 4 fix section that measures it [Task 9: fixed]
- Task 5: minor (deferred): headphones.rs:297-305 every sink change event (volume keys) spawns 2 pactl processes — coalesce bursts
- Task 5: minor (deferred): headphones.rs:76-84 a pactl without --format=json (PulseAudio < 16; check Ubuntu 22.04 / Mint 21's 15.99.1) counts as available but never answers — dead switch on Settings; making a failed first read "unavailable" would misfire when the sound server starts after the app at login — re-grade at final review
- Task 5: minor (deferred): headphones.rs:247-262 a read() child is not tracked, so quit can wait on a hung pactl
- Task 5: minor (deferred): doc lines >100 cols at headphones.rs:12, 88-89; desktop-cpu.md:497 says five windows features, six listed [Task 9: the desktop-cpu.md count fixed; the long doc lines stand]
- Task 5: minor (deferred): battery.rs:28 batteries not named BAT* (CMB0, macsmc-battery) read as none — filter type==Battery && scope!=Device
- Task 5: minor (deferred): Wine run prints ALSA warnings
- Task 5: minor (deferred): the probe image has no battery, so the probe's SenseLoop poll exercises little of the battery read
- Task 6: minor (deferred): Settings' preview panes keep the shape they were created with when ISO is learned while Settings is open
- Task 6: minor (deferred, privacy-adjacent — re-grade at final): linux.rs:675-699 StateNotify selected with all details, so modifier/latch events (with the changing keycode) buffer on the label connection up to 2 s, also while gated; select only GROUP_STATE via SelectEventsAux, and fix the now-false "Docker can't try it" comment
- Task 6: minor (deferred, near-verbatim duplication — re-grade at final): linux.rs:658-675/702-735 repeat XkbTranslator::from_x_server's connect→setup_xkb_extension→device→keymap→state block; extract one helper
- Task 6: minor (deferred): stale comments tests/labels.rs:245-248 and linux.rs:676 ("group switch can't be made here")
- Task 6: minor (deferred): the probe returns before relabel, so the 2 s changed() poll isn't in --probe figures; mirror it gated or reword desktop-cpu.md:562
- Task 6: minor (deferred): keys/mod.rs:160 Labeler::source() has no callers
- Task 6: minor (deferred): preview panes can get ISO labels on an ANSI pane if ISO is learned while Settings is open (carry the labels' PhysicalLayout in the model)
- Task 6: minor (deferred): iso_is_remembered tests form::apply + Store, not the app's learn path or Cat::new; Cat::relabel untested
- Task 6: minor (deferred): X tests pass silently without DISPLAY (labels.rs:259, 336) — #[ignore] with opt-in or fail in Docker when skipped
- Task 6: minor (deferred): group test restores [sym,sym,0,0], not the server's original mapping (read GetKeyboardMapping first)
- Task 6: minor (deferred): no test of XkbLabels' no-X-server fallback (US defaults, never changes)
- Task 7: carry for phase 5: Linux autostart Exec=current_exe is wrong for an AppImage (mounted under /tmp/.mount_*); packaging must use $APPIMAGE or the installed path
- Task 7: minor (deferred, recorder UX on Windows — re-grade at final): Settings isn't woken when the recorder takes or refuses a chord on Windows (take_keys app.rs:540 lacks Linux's ShortcutUi compare-and-wake, app.rs:489-497) — "Type a shortcut…" can stay stale
- Task 7: minor (deferred): the_hide_shortcut_works_behind_the_gate is lighter than password_focus_drops_keys_and_covers_eyes (down_keys only after release, lock branch skips popup_count/drawn keys, no wpm, toggle itself not exercised)
- Task 7: minor (deferred): hotkey.rs:57-113 Shortcuts untested; escape_cancels_recording only repeats pure record()
- Task 7: minor (deferred): the probe attaches OsLoginItem (app.rs:320), so General screenshots read the machine's real login state
- Task 7: minor (deferred): autostart "on" = an entry exists — stale entry (other exe) shows on; "Hidden = true" with spaces unrecognised; Windows StartupApproved\Run ignored; non-UTF-8 exe path written lossily
- Task 7: minor (deferred): autostart config_home() (XDG_CONFIG_HOME/HOME choice) untested
- Task 7: minor (deferred): a Hotkey::new failure only goes to stderr (app.rs:787); Settings gets no note
- Task 7: minor (deferred): CPU head > base in all 4 pairs (idle +0.1 pp, typing +0.3 pp), wake-ups equal — a head-first round would settle it
- Task 7: minor (deferred): app.rs end_recording_if_due/blurred wiring has no automated test (only Shortcuts::must_stop); settings/mod.rs redundant `let mut actions = actions;`
- Task 8: minor (deferred): arboard X11 clipboard thread per egui window; Copy then Start loses the commands without a clipboard manager; closing after Copy can block the loop up to 100 ms (x11.rs:790-794)
- Task 8: minor (deferred): first_run_shows_until_start's "closed early" assertion (ui_welcome.rs:174) can't fail; its "saves" half calls form::apply by hand
- Task 8: minor (deferred): dead `ok` binding in keys_step_follows_access_state (ui_welcome.rs:231-235)
- Task 8: minor (deferred): the_commands_are_the_readmes reads ../../README.md outside the workspace (ui_welcome.rs:275) — unclear panic when only rust/ is present
- Task 8: minor (deferred): app.rs welcome wiring (startup open + probe exclusion app.rs:426-430, access-change wake app.rs:518) has no automated test; smoke covers the startup open
- Task 8: minor (deferred): README "Using it" (README.md:70) is one ~1,300-char paragraph
- Task 8: note for final review: the Keys step shows the commands only for Denied/NoDevices, while Privacy shows them for any non-OK state (a difference in when, not what)
- Task 8: fix round 1/5 (2 addressed, 0 open — I1 CI xdotool, I2 Keys-step warning; commits 7d7b3a7..70c76d0, incl. R13 9965538); re-review sonnet: all addressed, no new breakage; minor (deferred): the_commands_carry_the_warning also reads ../../README.md (same as the earlier README-path minor)
