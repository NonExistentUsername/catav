# Phase 4a handoff: the cat on Windows and Linux (2026-12-04)

Phase 4a (`docs/superpowers/plans/2026-12-04-desktop-cat.md`, branch `feature/desktop-cat`) put the
cat on Windows and Linux: `rust/catav-desktop`. The cat sits in a corner, types along, covers its
eyes in password fields and while the screen is locked, and has a tray, corner memory, one
instance per person, idle and local time. Settings, statistics and the rest are phase 4b's. The
Mac is unaffected: `make test`, `make ca-parity`, `snap_hashes.txt`, the golden traces and
catav-ffi's C ABI are unchanged.

**The big caveat.** Nothing ran on a real Windows PC or a real Linux desktop. The user had no
machine to test on ("let's build as is"), so Task 7's probes on their PC were skipped, and nothing
was pushed, so CI has never run either. Everything below marked verified ran in Docker on an
Apple-silicon Mac, under Xvfb or Wine.

## Where it ended

**Commits** (`main..feature/desktop-cat`; the first is the plan):

| Commit | What |
|---|---|
| `0041383` | docs: the phase's code map, ecosystem study and plan |
| `064afed`, `e503df6` | Task 1: push CI on macOS, Linux and Windows; `deny.toml` |
| `eda679b` | Task 2: `catav-shell`, the app logic the Mac and the desktop share |
| `86be0ec` | Task 3: the core for PC keyboards (ANSI and ISO), Ctrl shortcuts, platform strings, availability, AltGr |
| `7dbb29b` | Task 4: fonts on Windows and Linux, the bundled Noto Sans subset |
| `837c1df` | Task 5: dirty-rect redraw for a live window |
| `bfb7eec`, `1626c58`, `98125ea` | Task 6: the desktop's one entry point; the cat in a corner and the CPU probe; review fixes |
| `d8413b7`, `04a3f8a` | Task 8: keys (Raw Input, evdev) and their text (`ToUnicodeEx`, xkbcommon); review fixes |
| `11b756b`, `9eb0128` | Task 9: password fields (UI Automation, AT-SPI); review fixes |
| `f24a568`, `8f5bbb7` | Task 10: tray, corner memory, single instance, idle and local time, the lock gate; review fixes |
| Task 11 | CI artifacts and the wake-up gate, third-party notices, the README's preview section, this note |
| Final review fixes | the key flow (`flow.rs`): a password field's last keys on Windows, no key text while the gate is shut; the README's `udevadm` line; this note completed |

Task 7 (the user's early probes on their Windows PC) was skipped.

**What runs where:**

| | Windows 10/11 x86-64 | Linux x86-64 (X11, XWayland) |
|---|---|---|
| The cat's window | own layered window, `UpdateLayeredWindowIndirect` of the damage | winit ARGB window, softbuffer's X11 SHM put of the damage, SHAPE input region |
| Click-through | `WS_EX_TRANSPARENT` toggled from a pointer poll | input region over the head and back only |
| Keys, and their text | Raw Input (`RIDEV_INPUTSINK`), `ToUnicodeEx` with the foreground layout | evdev (`/dev/input/event*`, the udev rule), xkbcommon with the X server's keymap |
| Password fields | UI Automation focus events and `IsPassword`; a synchronous `ES_PASSWORD` check | AT-SPI `object:state-changed:focused` and `PASSWORD_TEXT` |
| Lock screen | the secure desktop; `WTS_SESSION_LOCK` shuts the key gate | logind `LockedHint` and the screen savers' `ActiveChanged` shut the key gate |
| Tray | `tray-icon` (`Shell_NotifyIcon`, muda) | `tray-icon`'s ksni backend (StatusNotifierItem) |
| One instance | `Local\Catav-<SID>` mutex, `WM_COPYDATA` | abstract socket `\0catav-<uid>` |
| Idle | `GetLastInputInfo` | Mutter, the X screen saver extension, `org.freedesktop.ScreenSaver`, else the keyboard |
| Local time | `GetDynamicTimeZoneInformation` and CLDR's zone table | `TZ`, `/etc/localtime`, `zone.tab` |
| Files | `%APPDATA%\Catav` | `$XDG_CONFIG_HOME/catav` (`~/.config/catav`) |

Pop-ups are off by default on both. There's no Wayland-native window: GNOME and Plasma run the cat
through XWayland.

**What was verified, and how:**

| Check | How | Result |
|---|---|---|
| The portable suite (core, draw, snap, shell, desktop) | Docker (`rust:1.92-slim-bookworm`, arm64), `--privileged`, `dbus-run-session -- xvfb-run`; sources streamed in and checksummed (Docker Desktop once served stale files) | 116 binaries, 886 passed, 0 failed, 1 ignored (a child process); 880 before the final fix wave |
| The Mac | `make test`; `make ca-parity SIZES="140 240"` | 75 Swift tests, 916 Rust passed (911 before the final fix wave); parity 1061 frames at each size, 0 failed (8 known deviations at 140 pt) |
| Licenses, advisories, bans, sources | `cargo deny check` | ok (four documented advisory ignores) |
| The window | Xvfb smoke (`scripts/desktop-smoke.sh`): 32-bit TrueColor visual, `WM_HINTS` input false, every frame presented, a screenshot read back from the X server | OK, 20.0 fps, 200 wake-ups in 5 s |
| Window-manager moves | openbox in Docker: its Alt-drag stored as the corner; `xdotool windowmove` put back | OK |
| Keys | uinput keyboards in privileged Docker: hot-plug, access withdrawn and back (logind's ACL stand-in), held keys let go | OK |
| Password fields | a live AT-SPI bus with real GTK 3, GTK 4, zenity and Qt 5 apps focused by xdotool | GTK 3, GTK 4 `PasswordEntry`, zenity, Qt 5 (X11) reported; GTK 4 `Entry` with hidden text not |
| Lock gate, idle | a fake logind and fake screen savers on a live session bus | OK (logind's `auto` alias resolved to the real session object) |
| Tray | the StatusNotifierItem and its dbusmenu read over D-Bus (no panel in Docker) | OK |
| Windows | cross-built with mingw (`x86_64-pc-windows-gnu`): clippy, release build; the desktop and shell tests under Wine 10 (two real processes for the single instance); the release probe under Wine | OK; the probe presented at 20 fps with 0 failures, but its loop spins under Wine (`2026-12-04-wine-wakeups.md`), and CI's wake-up gate, run on that output, failed it as it should there |
| Linux x86-64 | cross-built with gcc | OK |
| CI | never ran (nothing pushed); the workflow parses (Ruby's YAML) and its scripts pass shellcheck | unverified |

## CPU against the target

The target (the user's, plan Global Constraints): app CPU at the Large size on a typical laptop,
**≤ 3 % idle, ≤ 1.5 % asleep, ≤ 10 % typing**, each of one core, at 20, 10 and 30 fps.

There is no measurement on a laptop, only the estimate (`2026-12-04-desktop-cpu.md`): the render
bench on the M4 Pro taken 2–4× slower for a mid-range x86 core.

| Scene | M4 (100 %, 125 %) | x86 laptop estimate | Target |
|---|---|---|---|
| idle | 1.50 %, 1.91 % | 3.0–7.6 % | ≤ 3 % (misses) |
| asleep | 0.76 %, 0.97 % | 1.5–3.9 % | ≤ 1.5 % (misses) |
| typing | 3.03 %, 3.82 % | 6.1–15 % | ≤ 10 % (meets up to 2.6–3.3× slower than the M4) |
| Christmas, New Year (idle) | 3.1–5.6 % | 6.2–22 % | ≤ 3 % (misses widely) |

Presenting and the loop add 10–15 % on a busy core. In a quiet Docker VM the same frames cost 4–5×
more (cores idling between frames at a low clock); Windows 11 can do the same to a background app
on a hybrid CPU (EcoQoS), so the estimate may be optimistic.

**A known risk, not a decision.** The inexact bitmap reuse (d-CPU) wasn't built: the user's OK was
conditional on a measured miss, and there's no measurement ("build as is" = the exact raster).

**CI runners:** no numbers yet. Once pushed, the `bench` job's summary gives µs a frame on the Linux
and Windows runners (shared VMs, noisy, a stub font), and the Windows smoke step prints the app's
`ENERGY` line on the runner.

**What to measure on real hardware, and how.** Quit the running cat first (tray › Quit Catav). Then
run each preset (10 s warm-up, 30 s measured) from the folder with the app:

- Windows, cmd: `start /wait catav-desktop.exe --probe idle` (then `asleep`, `typing`). PowerShell:
  `.\catav-desktop.exe --probe idle | Out-Default`. The app has no console window, so a plain run
  returns the prompt at once and prints after it.
- Linux: `./catav-desktop --probe idle`.

Read `ENERGY <preset> catav X%`: the process's CPU over the 30 s, as a share of one core. On
Windows it also prints `cycles Y%` (`QueryProcessCycleTime`; `GetProcessTimes` is sampled at the
15.6 ms tick and can miss parts of 1 ms frames). If the two differ much, trust cycles. Compare with
3 %, 1.5 % and 10 %. Also note the `PROBE … frames` line (20, 10 and 30 fps expected) and `loop
wake-ups`: on Windows about once a frame (roughly 600–750 for a 30 s idle run; thousands mean the
loop spins), on Linux about twice. Run on battery and on the
charger, and once at 125 % or 150 % scale if the laptop uses it. If idle or asleep misses, the
levers in order: d-CPU (needs the user's OK; ecosystem study §7 estimates idle 0.8–3.6 % on the
x86 range), a lower idle rate, then the holiday scenes' own costs.

## Size

| Target | Binary (release, `strip = true`) | Budget 8 MB |
|---|---|---|
| Linux x86-64 (cross gcc) | **6.01 MB** (6,012,056 B) | 2.0 MB left |
| Windows x86-64 (mingw; CI builds MSVC, ±10 %) | 3.02 MB (3,017,248 B) | 5.0 MB left |
| Linux arm64 | 5.63 MB (5,631,880 B) | 2.4 MB left |

On Linux x86-64, zbus and zvariant (AT-SPI, the tray, logind, the screen savers) take about 0.6 MB
of code, ksni 0.26 MB and the app's own code 0.35 MB. **Phase 4b's Settings and statistics on
eframe/egui 0.35 (glow) measured about 3.5 MB alone** (ecosystem study §3, §9; somewhat less over
the winit already linked). That doesn't fit in the 2.0 MB left. The options, roughly by cost:

1. **Settings as a second process.** A separate binary, or the same one started as `--settings`,
   is what the ecosystem study calls the simpler design anyway: GL is loaded only while Settings is
   open, and it talks to the cat over the single-instance socket. As a separate binary each one
   stays under 8 MB, but the download grows by egui's size.
2. **Trim the cat's binary:** `opt-level = 3` only where pixels are converted, not for the D-Bus
   code (the desktop crate is at 3 today); a ~300-line StatusNotifierItem over zbus instead of
   ksni; plain zbus calls instead of the `atspi` crate (0.2–0.4 MB, estimated).
3. **egui 0.38** saves about 0.26 MB, but needs Rust 1.95 (the toolchain is pinned at 1.92; a
   ruling keeps egui at 0.35).
4. Ask the user to raise the budget for the Linux binary.

## Linux desktops

The cat targets GNOME (Ubuntu, Fedora) through XWayland, KDE Plasma 6, Cinnamon (Linux Mint) and
Xfce. **Verified:** Xvfb (no window manager, no compositor) and openbox (a window manager) in
Docker, with the live D-Bus parts above. **Untested on every real desktop.** What to check on each:

| Desktop | Check |
|---|---|
| All | Install the udev rule, log out and in: the tray's "Keyboard not readable" goes away and the cat types along; without it, the notice shows. Transparency (a compositor is needed: without one an ARGB window shows black where it should be clear). The cat stays above other windows, isn't in the taskbar or the window switcher, and never takes the keyboard focus. Alt-drag, corner memory after a restart, a monitor unplugged and back, a resolution or scale change. Lock the screen, type the password: nothing counted (`~/.config/catav/stats.json`). Switch users: the first user's cat stops reading. Suspend for over a minute: Welcome back. A password field in a GTK app covers the eyes. |
| GNOME (Wayland, XWayland) | The tray needs the AppIndicator extension (Ubuntu has it on; Fedora doesn't). Idle from Mutter's IdleMonitor. Fractional scaling: XWayland windows may be scaled blurry. The keymap is XWayland's; GNOME's own layout switcher isn't followed (pop-ups and 4b's labels would want it). Whether GNOME Shell's own password prompts (polkit, keyring) are seen. Super is GNOME's move modifier, so Alt-drag reaches the cat. |
| KDE Plasma 6 (Wayland, XWayland) | KWin's own Alt- or Meta-drag (the person's move path: stored as the corner). Idle: `GetSessionIdleTime` is skipped on KDE (its units are unclear), so the X screen saver extension or the keyboard answer; check that the cat dozes off. Lock: KDE sets `LockedHint`. Qt apps native on Wayland report password fields only with accessibility on. |
| Cinnamon (Mint, X11) | Muffin's Alt-drag (the window manager's move). The tray through xapp's StatusNotifierItem watcher. `org.cinnamon.ScreenSaver`'s lock signal. |
| Xfce (X11) | xfwm4's compositor may be off: transparency then fails (black). xfwm4's Alt-drag. The tray in the panel's status tray plugin. `org.xfce.ScreenSaver`'s lock signal. |

## The Windows try checklist

Gathered from the task reports. On the user's PC, with the CI artifact (README, "Windows and Linux
preview").

**The window**
- [ ] It appears at once, bottom-right, at the Large size, above other windows and the taskbar, with
  a clear background (no black box) and no console window.
- [ ] Clicks pass through the keyboard and paws to the window below; clicks over the head and back
  are the cat's, and it never takes the focus from the app you type in.
- [ ] Alt-drag moves it; on release it stays where dropped. After an Alt-drag in Notepad or
  Explorer, releasing Alt shouldn't open that app's menu bar (if it does: the vkE8 "menu mask"
  key-up fix).
- [ ] Two monitors at 100 % and 150 %: drag across, the cat stays under the pointer and is crisp
  on arrival, with no stale pixels. Change the scale in Windows' display settings (Settings ›
  System › Display): the cat moves to its corner at the new size.
- [ ] The keycap labels sit at the right height in Segoe UI (Noto Sans and Segoe sit 0.3–0.7
  canvas units lower than SF on the Mac; compensate in `DesktopFaces` if it looks off).

**Keys**
- [ ] Typing in any app moves the paws onto the right keys; the cat counts it as typing.
- [ ] A German, Polish or Ukrainian layout: AltGr+Q ("@") counts as typing and shows no Ctrl paw
  (Windows' synthetic left Ctrl dropped). On US, Ctrl+right Alt still shows both keys.
- [ ] An ISO keyboard: the key left of Z redraws the cat's keyboard as ISO.
- [ ] Caps Lock: the cat's Caps Lock light follows it, and stays right after typing in other apps.
- [ ] Hold Ctrl, press Win+L, unlock: no paw stays down. The same with Ctrl+Alt+Del and with a UAC
  prompt in between. (The key-ups are lost there; the app asks `GetAsyncKeyState` before the next
  key-down and lets go on `WTS_SESSION_LOCK`, which a background app must be able to do.)
- [ ] Keys typed into an elevated window (an admin prompt) don't reach the cat (expected), and
  don't leave a paw stuck.

**Password fields and the lock**
- [ ] An Edge or Chrome login field: the cat covers its eyes, and typed keys don't move its paws
  or count. Leaving the field uncovers them.
- [ ] A classic Win32 password box (KeePass, a `runas` dialog): the same, with no first key
  slipping through (the synchronous `ES_PASSWORD` check).
- [ ] A password manager's auto-type into a field followed by Tab (KeePass `{PASSWORD}{TAB}`):
  nothing counted in `%APPDATA%\Catav\stats.json`, no pop-up, no paw moving (the field's last keys
  as the focus leaves: `2026-12-04-password-fields.md`).
- [ ] Type a password with Chromium's autofill dropdown open (Chrome or Edge): the eyes stay
  covered (the dropdown might take UI Automation's focus while the keys still go to the field).
- [ ] Edge's memory and CPU in Task Manager, with and without the cat running (UI Automation turns
  Chromium's accessibility on). If it's visible, it needs a ruling.
- [ ] Win+L, type the password, unlock: today's keys in `%APPDATA%\Catav\stats.json` didn't grow,
  and no paw moved.

**Tray, instance, files**
- [ ] The icon is in the notification area (maybe in the overflow). Left and right clicks open the
  menu; the status line follows the cat. Show Cat hides and shows it; Pause Typing Along stops the
  paws.
- [ ] Quit Catav exits within a second or two (the UI Automation watcher is left to the process
  exit), and `%APPDATA%\Catav\stats.json` is written. Log off with the cat running: stats saved,
  no "app is preventing sign-out" wait.
- [ ] Launch it again: no second cat; with the cat hidden, it comes back. Also start the first one
  from an elevated prompt, then a normal second launch: still one cat.
- [ ] Alt-drag to another corner, quit, relaunch: same place. Unplug the monitor holding it: it
  goes to the same corner of the main one, and back when replugged. Move or auto-hide the taskbar:
  placed again within about 2 s.

**Time and sleep**
- [ ] The probe says `zone city known` (in, say, FLE Standard Time); night eyes come at the local
  sunset.
- [ ] Sleep the PC for over a minute: on wake the cat greets you (Welcome back).

**The probe** (from cmd: `start /wait catav-desktop.exe --probe idle`; PowerShell: `… | Out-Default`)
- [ ] The text arrives in the console (`AttachConsole`).
- [ ] `PROBE idle frames …` at 20.0 fps, `present failures 0`, `loop wake-ups` about once a frame
  (thousands means the loop spins: see `2026-12-04-wine-wakeups.md`).
- [ ] `ENERGY` for idle, asleep and typing against 3 %, 1.5 % and 10 % (CPU section above); the
  `cycles` figure beside `GetProcessTimes`'.
- [ ] `keys: keyboards read`, `password fields: watched`, `senses: … idle from GetLastInputInfo`,
  `tray: up`, and the first line says `fonts system` (Segoe UI found), not `bundled`.

## The final review and its fix wave

The final whole-branch review (`.superpowers/sdd/2026-12-04-desktop-cat/final-review.md`, not in
the repo) found the branch **ready to merge with fixes**: the Mac unaffected, the privacy design
careful, no critical issue. One fix wave closed its findings 1–3:

1. **Windows: a password field's last keys could pass the gate as the focus left** (Important).
   The watcher's message is a posted message, which Windows hands the loop before pending input,
   and the loop took the turn's Raw Input records after applying it. Now the records waiting when
   a watcher's message comes are taken with the gate shut whenever it is shut on either side of
   the message, and the gate opens 150 ms after a field loses the focus (`EXIT_HOLD`). Windows'
   lock notification comes in the same queue, in order: the keys before it reach the gate first
   (the review's M4). The password-fields note has the details.
2. **The app's key routes were untested** (Important). The key flow (taking queued records,
   applying the password and lock messages, the hold, the route through `KeyRoute`) moved from
   `app.rs` into `KeyFlow` (`rust/catav-desktop/src/flow.rs`), which the app and the probe both
   use. `tests/flow.rs` drives it with faked OS input.
3. **Key text was made inside password fields and at the lock screen** before the gate dropped it
   (the review's M2, re-graded Important). Now `ToUnicodeEx` and xkbcommon's UTF-8 aren't asked
   while the gate is shut; xkbcommon still sees every key.

The README's `udevadm trigger` now has `--subsystem-match=input`, as the rule file does. The
review's other minors are deferred (below). Its recommendation stands: **push the branch (not
main) once before merging**, so CI runs at least once; every CI claim above is unverified until
then.

## Carries into phase 4b

- **The plan's list:** Settings and the statistics in egui (with "not available on this system" for
  the Mac-only modules); battery and headphones; keycap labels in the person's layout
  (`ToUnicodeEx`, xkbcommon: Task 8's translators); the hide shortcut; launch at login; the
  first-run window (Linux keyboard access and the udev rule, password fields).
- **Size:** egui doesn't fit beside the cat on Linux x86-64 (Size above). Decide first.
- **CPU:** measure on the user's PC (the try checklist); d-CPU only with the user's OK.
- **A pop-ups switch** in Settings (the preview has none; `catav.showKeyPopups` in `prefs.json`).
- **The keyboard layout group** isn't followed when a Linux desktop switches layouts itself: the
  labels and pop-ups need a sync (Task 8).
- **ISO** is learned at the first press of the key left of Z, each launch: remember it in the prefs
  (learned only outside password fields, so saving it is privacy-safe). The plan's Windows route
  through the layout's KBD type was dropped for the 0x56 key alone, which the plan's "or" allows.
- **GNOME without a tray:** the spec's "a second launch opens Settings" is the way in there.
- **CI:** drop `continue-on-error` from the Windows smoke step after its first green run; a Linux
  arm64 artifact if wanted (`ubuntu-24.04-arm`); the deferred CI minors below.
- **Third-party notices for the Mac:** the Mac app on Rust (phase 3, not yet released) links
  catav-ffi's crates (tiny-skia, ttf-parser, memmap2, serde …). Its DMG needs the same file:
  `scripts/third-party-notices.py --package catav-ffi --target aarch64-apple-darwin`.
- **Labels:** the baseline in Noto Sans and Segoe UI (try checklist); MacFonts' missing JP fallback
  (deferred).
- **Dependencies:** ttf-parser is unmaintained (RUSTSEC-2026-0192, skrifa its successor); zbus 5's
  helper crates likewise, until atspi and ksni move to zbus 6; egui 0.35 until Rust 1.95.

## Rulings

Copied verbatim from the execution ledger (which is gitignored). Each says what was decided, why,
and what it costs if wrong.

- Ruling: phase 4 split into 4a (this plan: the cat, keys, password fields, tray, placement, instance, idle/time, CI) and 4b (egui Settings/stats, battery/headphones, labels, hide shortcut, autostart, first-run) — a try point in the middle and a reviewable size — cost: one more plan.
- Ruling: password-field protection is in 4a, not 4b — the user runs the 4a build on their real PC; without it the paws would show password keys on screen — cost: a heavier 4a.
- Ruling: own presenters instead of softbuffer for the cat window (Win32 layered window; X11 ARGB + SHAPE, softbuffer on X11 only if alpha survives) — softbuffer has no alpha on Windows/X11 and winit drops WS_EX_LAYERED (ecosystem §1) — cost: two small platform presenters.
- Ruling: Raw Input (keyboard only) instead of WH_KEYBOARD_LL on Windows — Microsoft's recommendation; hooks are silently removed when slow — cost: none (spec named the hook).
- Ruling: ksni (Unlicense) allowed by name; the bundled Noto Sans subset is OFL-1.1 data with its license file — both permissive; spec §6's list names MIT/Apache/BSD/zlib — cost: a license-policy footnote.
- Ruling: push CI is added in phase 4 (spec put CI in phase 5) — the user chose "CI from the start" — cost: none.
- Ruling: egui stays at 0.35 on the pinned Rust 1.92 (4b) — 0.36+ needs Rust 1.95 — cost: a later bump.
- Task 1: Ruling: re-grade "apt-get install without apt-get update" (ci.yml ~96, ~189) to Important — the user's first push would go red on a stale runner index — fix round 1 via resume; bench job drops the unneeded libxkbcommon install — cost: one line.
- Task 1: Ruling: the fix round's re-review is the first real CI run (the fix is 6 YAML lines, read in full by the controller) instead of a reviewer dispatch — a reviewer can't verify runner behavior; CI can — cost: none if CI is green; a red run reopens the task.
- Task 3: Ruling (Important 1, risk b): three separate desktop switches (Desktop catalog, BrainConfig::for_platform, StatsTracker::set_platform; settings availability only on the JSON path) can leave the desktop half-configured (reviewer reproduced Win+C copy chip; AltGr missing from stats; senses_wanted asking for unavailable modules) — Ruling: carried as the FIRST step of Task 6: one catalog-driven entry point in catav-shell (AppPrefs::brain_config(modules, catalog), load_settings(storage, catalog) applying availability, StatsTracker::for_platform or from the catalog) + a desktop wiring test (Ctrl+C reacts, AltGr counts in stats, unavailable module off in senses_wanted) — nothing uses it yet; reviewer recommended not holding Task 3 — cost: none if Task 6 does it first.
- Ruling: Task 7 (early probes on the user's Windows PC) is skipped; CPU stays at Task 5's estimate (M4 × 2–4) plus the CI runners' bench numbers if the user pushes later — the user can't test now — cost: Windows runtime behaviour (presenter, Raw Input, UIA) unverified on real hardware until the user tries it.
- Ruling: "as is" = keep the exact raster; the inexact bitmap reuse (d-CPU) is NOT built (the user's approval was conditional on a measured miss; there is no measurement) — the CPU estimate (idle 3.0–7.6 %, asleep 1.5–3.9 % on a typical laptop vs the 3 / 1.5 % target) is carried as a known risk in the handoff — cost: a slower laptop may exceed the target until measured.
- Ruling: verification without pushes: Linux via local Docker (incl. Xvfb smoke runs); Windows via cross-compiling in Docker (x86_64-pc-windows-gnu + mingw) and the CI workflow when the user pushes; stop asking for pushes; Task 11's "push + try" becomes the user's optional next step — cost: Windows CI unverified until a push.
- Task 6: Ruling (console): go to the final form now — windows_subsystem="windows" + AttachConsole(ATTACH_PARENT_PROCESS) for --probe/--help, pipes written directly; document `start /wait` / `| Out-Default` — the user isn't running probes soon, so no interim FreeConsole step — cost: probe users need the documented invocation.
- Task 6: Ruling: include four cheap minors in fix round 1 (x11 conn.sync before map; smoke script keeps its log on failure; screenshot upload if: always(); Desktop::session can't take an arbitrary BrainConfig) — CI reliability and the half-configured-desktop guarantee — cost: a slightly larger round.
- Task 8: Ruling: Task 8 also supplies each key's characters (needed for produces_character → typing metrics/stats/behaviour, and pop-ups when on): Windows ToUnicodeEx with the foreground thread's layout, a key-state array kept from raw input + GetKeyState toggles, flag 0x4 (no dead-key side effect); Linux xkbcommon state fed by evdev (keymap from the X server via xkbcommon x11, else RMLVO defaults); characters live only within the call — the plan's Task 8 named keys/scancodes but not characters, and without them every key reads as non-typing — cost: a larger Task 8 (4b's keycap labels reuse the same translators).
- Task 8: Ruling: fix round 1 includes (a) push-then-flush order for the held synthetic Ctrl (confirmed misorder), (b) AltGr rule only for AltGr layouts or document edge cases, (c) udev comment states rw/injection, (d) sysfs capability check before open (accurate NoDevices/Denied, never open non-keyboards), (e) poll error backoff — cheap, real — cost: a larger round.
- Task 9: Ruling: accept keyboard-in-use ActivityReport (≤ every 0.5 s) for keys dropped in a password field — mirrors the Mac's idle poll; otherwise the eyes uncover after 3 s mid-typing — cost: none (no characters).
- Task 9: Ruling: accept deny.toml ignores RUSTSEC-2026-0370/0371/0372 (zbus 5 helper crates unmaintained after zbus 6; no vuln; atspi + ksni need zbus 5) — cost: revisit when atspi/ksni move to zbus 6.
- Task 9: Ruling (privacy, carry to Task 10): Linux evdev reads keys typed at a same-session lock screen (GNOME Shell/KDE) → Task 10 gates every key on logind `LockedHint` (org.freedesktop.login1 Session, PropertiesChanged) / ScreenSaver ActiveChanged — no key reaches brain/stats/pop-ups while locked — cost: one more D-Bus watch.
- Task 9: Ruling: fix round 1 includes (a) Windows synchronous ES_PASSWORD check via GetGUIThreadInfo on key-down (narrows auto-type race), (b) document the race (latency, GetRole timeout, auto-type, paw position), (c) re-register on registry restart, (d) 1–2 s retry then 60 s, (e) Windows handler-at-exit doc + checklist item, (f) spawn-failure stderr line — privacy-adjacent, cheap — cost: a larger round.
- Task 10: concerns: (1) ~2 MB left under 8 MB on Linux for 4b's egui (~3.5 MB) → 4b must plan (separate settings binary or trim ksni/atspi); (2) under Wine the Windows loop wakes ~8,000/s (35 % CPU) since 9eb0128 (predates Task 10) — real Windows unverified → investigation dispatched in parallel; (3) README desktop section → Task 11; (4) Linux lock gate ms race; no gate without logind/screensaver; (5) anchor follows the Mac model (one anchor naming its display) — Ruling: accept (matches the Mac's CornerAnchor semantics; "per display" = the corner is relative to its display) — cost: moving between displays doesn't remember both corners; X screensaver ext added to idle chain — accept; (6) stats lost up to 30 s on SIGTERM/log-off.
- Task 10: Ruling: fix round 1 includes (a) save on WM_QUERYENDSESSION / SIGTERM-SIGHUP-SIGINT / before run_app error, (b) CreateMutexW ACCESS_DENIED = exists, (c) clear a saver's active flag on NameOwnerChanged, (d) instance listener before Cat::new + pending show, (e) deny.toml stale reason, (f) aligned TOKEN_USER buffer — each cheap; (a) data loss, (b) duplicate cat, (c) a permanently blind cat — cost: a larger round.
- Ruling: do NOT ship the Wine-only workaround — Wine isn't a target and KISS/small package; real Windows clears the internal paint per Microsoft docs — cost if wrong: Wine-run CPU numbers stay junk; if real Windows also spins, the CI gate catches it.
- Ruling (carry to Task 11): the Windows CI smoke gates on loop wake-ups (idle 3 s: fail above a few hundred; expected ~60–75) as its own step that fails; copy the investigation (trimmed) to docs/superpowers/notes/2026-12-04-wine-wakeups.md and say in desktop-cpu.md that Wine CPU/wake numbers are not valid without the workaround (patch kept in the note). [cost: none stated; done in Task 11: the gate, the Wine note and the CPU note's warning]
- Task 11: Ruling: third-party notices for the Mac DMG (now carrying Rust crates via catav-ffi) carried to phase 4b/5 rather than done here — keeps the Mac untouched in phase 4a — cost: the published Mac DMG lacks Rust crates' notices until then (no new Mac release is planned before it).
- Task 11: Ruling: accept notices with both texts of dual-licensed crates (176/310 KB) — simplest correct — cost: a larger text file.
- Final: Ruling: declined-to-judge lines accepted as set aside — CPU above target (user's "build as is"; recorded risk), real-hardware behaviours (try checklist), Linux best-effort gaps (spec), Raw Input / 30 fps / CI-in-4 (rulings/user), packages (phase 5), 4b scope (ruling), Mac DMG notices (ruling), Wine (ruling + gate), font loaders in catav-draw (plan Task 4; std + memmap2 only), Presenter shape (inconsequential), Windows Instant/sleep (clamped; WakeGap uses wall clock), single anchor (ruling) — cost if wrong: each resurfaces in 4b/5 or on the user's try run.
- Final: Ruling: AppPrefs::to_json dropping unknown keys (an older build can erase a newer build's prefs) → carried to 4b, which adds prefs — cost: a downgrade loses newer prefs until then.
- Final: Ruling: accept the fixer's deviation — keys already queued when a message SHUTS the gate are taken after it shuts (dropped); drained first only before a message that OPENS it — the literal drain-first would let them through, less private — cost: a key typed in the instant before focus enters a field is dropped (not counted).
- Final: Ruling: accept the 150 ms Windows hold after focus leaves a field (a key typed within 150 ms of leaving is dropped; eyes uncover 150 ms later) — closes the exit race regardless of message order — cost: rests on Windows message order verified only under Wine; on the try checklist.
- Final: Ruling: accept M4's new order — keys typed in the same turn just before Windows' lock notification are counted (typed in the normal session before the lock) — cost: none for privacy (the secure desktop's keys never reach Raw Input).

The user's decisions the rulings rest on (ledger, verbatim):

- User decisions (2026-12-03/04): CI from the start (user pushes when asked); early probes on the user's Windows PC; no Linux machine — target GNOME (XWayland), KDE Plasma 6, Cinnamon, Xfce via CI/Docker; frame rates idle 20 / typing 30 / asleep 10; CPU target ≤3 % idle, ≤1.5 % asleep, ≤10 % typing; inexact bitmap reuse only with the user's OK. Standing: "Merge to main and continue with other phases".
- User decision (2026-12-04): build the inexact bitmap reuse (d-CPU) ONLY if Task 7 measurements on the user's Windows PC miss 3 % idle / 1.5 % asleep (user can still reject it at the try).
- User (2026-12-04): "oh, i don't have an ability to test now, so let's build as is".

Task 11's own choices, for the final review: the wake-up gate runs after the artifacts are
uploaded (a build that fails it can still be tried) and fails when the probe printed no count;
`THIRD-PARTY-NOTICES.txt` carries every license file each crate ships (both texts of an "A OR B"
crate, identical texts given once) rather than picking one license per crate; the CLDR notice is in
the Windows notices only (the Linux binaries don't keep the table); no Linux arm64 artifact.

## Deferred minor findings

Every task review's minor findings that were not fixed, and the final review's, verbatim from the
ledger ("minor (deferred)" lines, and the re-reviews' "Minor:" notes).

- Task 1: minor (deferred): a branch with an open PR runs twice (push + PR merge ref); rust-cache/install-action pinned by tag; cargo-deny tool/advisory DB unpinned (new advisories can turn it red); checkout block copy-pasted three times (composite action).
- Task 2: minor (deferred): FileStorage set_number accepts NaN/∞/huge → saved as null / dropped on open (callers bound first today); write_atomic fixed temp name, no parent fsync; SenseLoop closures not Send.
- Task 3: minor (deferred): Linux Ctrl+Alt+digit producing a digit counts as typing (rare); settings_on/previews_on override trap (test covers standard modules).
- Task 4: minor (deferred): MacFonts has no Japanese fallback (byte-identical rule) — catav-snap JIS frames and Mac bubble widths for kana use .notdef (the Mac app draws text with CATextLayer, so labels are fine on screen); one-line fix later.
- Task 4: minor (deferred): fonts/linux.rs parse doesn't trim the fc-match path (harmless with the format used); Windows Segoe paths unverified until Windows CI.
- Task 5: minor (deferred): desktop_fps/viewport math duplicated in tests/damage.rs and benches/render.rs (drift); multi-rect render_region only hit by New Year frames (add a 2-rect test); skip() doesn't mirror node()'s early returns (cache efficiency only); CPU note ignores hybrid E-cores/EcoQoS (×2–4 may be optimistic); render_region silent on take_dirty alloc failure; Step not #[must_use]; damage > ~85 % → Full switch.
- Task 8: minor (deferred): ISO switch while the top-left key is held (GRAVE stuck until re-pressed); xkbcommon x11 could dlopen via xkbcommon-dl.
- Task 9: minor (deferred): Linux role-with-event registration (drops GetRole round trip); CurrentIsPassword fallback cross-process on UIA's thread.
- Task 10: minor (deferred): single-instance scope differs (Linux per uid, Windows per session); net_workarea atoms not cached; one save_failed flag for prefs and stats; report's crate list incomplete.
- Task 6 (re-review): Minor: smoke script's xwininfo/xprop FAIL paths exit without printing $LOG (probe left running); cycles figure assumes invariant TSC (approximation beside GetProcessTimes); windows-crate API use only cross-compiled, not run.
- Task 8 (re-review): Minor: sysfs-unknown non-keyboard may read Denied; lost-key check only before a key-down; AltGr flag set at processing time; rare dead-key false positive.
- Task 9 (re-review): Minor: retry stays ~2 s if connect succeeds but follow breaks immediately (not busy); one key-down turn can drop after leaving a field when UIA is unavailable (pinned by test).
- Task 10 (re-review): Minor: Id→GetSession failure falls back to the alias silently (untested); a WM rescue within 0.5 s of a grip release could be stored; signal handler doesn't save errno; fast Windows shutdown can still lose ≤30 s stats; Keeper may re-place from stale displays for ≤2 s.
- Task 11: minor (deferred): wake gate's failure message doesn't mention the smoke step failing first; handoff checklist says "Settings" for scale (should be Windows display settings); README's udevadm trigger is broader than the rule file's --subsystem-match=input. [the last two fixed in the final review's fix wave]
- Final: minor (deferred): M1 ISO learned per launch, not saved (Windows uses the 0x56 rule only, which the plan's "or" allows) → 4b saves it; M3 showing the cat doesn't re-check the scale (low confidence); M4 Windows pre-lock events delivered after the gate change (harmless; make order explicit); M5 unused/staged code (SenseLoop, labels_for, Senses::has_city, KeyRoute::is_locked); M7 CI: upload-artifact@v7 `archive: false` acceptance and the "non-gating" Windows smoke effectively gating — confirm on first run; smoke script should print $LOG on FAIL; signal handler doesn't save errno. [M4 fixed in the final review's fix wave]
- Final: minor (deferred): tests/flow.rs rebuilds app.rs's KeyFlow construction by hand — a wiring change in app.rs wouldn't be caught. (Fix wave re-review: all five findings addressed; the sync ES_PASSWORD check starting the 150 ms hold drops that turn's first key — accepted cost.)
