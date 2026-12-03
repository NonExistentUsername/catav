# The Windows and Linux ecosystem for `catav-desktop` (study, 2026-12-03)

Phase 4's technology study: which crates and OS services build the desktop app the spec describes
(`docs/superpowers/specs/2026-12-02-rust-core-multiplatform-design.md` §2, §4 "The desktop app",
"Packages and CI", §6), and how to keep the raster's CPU in check
(`2026-12-03-phase3b-handoff.md` "Carries into phase 4" → CPU; `2026-12-02-render-cost.md` "What's left").
The repo map for the same phase is `2026-12-03-desktop-map.md`; this note covers what lies outside the repo.

**Tags:** **V** = verified at the linked primary source (read 2026-12-03/04; crate versions, licenses and
dependency lists from the crates.io API). **M** = measured by a throwaway probe here. **E** = estimated, with
the reasoning given.

**Probes (M).** All in `/tmp`, deleted afterwards. Docker `rust:1.92-slim-bookworm`, linux/arm64 on the M4 Pro
(4 CPUs), with the workspace's release profile (`opt-level="s"`, LTO, `codegen-units=1`, `strip`,
`panic="abort"`; catav-draw and tiny-skia at 3). Windows sizes come from cross-builds to
`x86_64-pc-windows-gnu` (mingw); MSVC builds can differ by about ±10 % (E). Sizes are stripped binaries.

## Verdict

- **Stack:** `winit` 0.30 for the loop and the settings window; **our own presenters** for the cat window
  (a Win32 layered window with `UpdateLayeredWindowIndirect`; an X11 ARGB window with an x11rb SHAPE
  input region); `tray-icon` with its **`ksni`** backend on Linux (no GTK); `eframe`/egui on **glow** for
  Settings; `windows` for every Windows service; `evdev` + `xkbcommon` + `atspi`/`zbus` 5 on Linux; no
  time, battery, single-instance or autostart crates (OS calls and `std` do it).
- **Size fits, barely on Linux x86-64:** the whole stack with the real cat measured 7.58 MB on Linux x86-64,
  6.08 MB on Linux arm64 and 5.20 MB on Windows (M, §9); budget 8 MB. Packages compress to 1.8–2.5 MB (xz).
- **CPU is the design risk:** a mid-range x86 laptop core would spend about 5–11 % of a core on an idle
  cat at 30 fps and 15–30 % while typing at 60 fps with today's raster (E, §7). Ship the software raster
  with dirty rects and a Windows/Linux frame-rate policy first, measure on real hardware in the first
  task, and keep a cached-part compositor (§7 "d") as the planned next lever. No platform compositor
  backend and no GPU rasterizer.

## 1. Window and presentation

| Crate | Version today | License | Maintenance | Size (M) | Source |
|---|---|---|---|---|---|
| `winit` | 0.30.13 (2026-03-02); 0.31.0-beta.4 (2026-10-24) | Apache-2.0 | rust-windowing; 0.31 is a new API in beta, 0.30 gets fixes | winit + softbuffer + tiny-skia window probe: 1.01 MB linux-arm64, 0.79 MB Windows | [crates.io](https://crates.io/crates/winit) V |
| `softbuffer` | 0.4.8 (2025-12-13); alpha modes only on unreleased master | MIT OR Apache-2.0 | active, v0.5 milestone open | in the line above | [CHANGELOG](https://github.com/rust-windowing/softbuffer/blob/master/CHANGELOG.md) V |
| `x11rb` | 0.13.2 (winit's); 0.14.0 newest | MIT OR Apache-2.0 | active | already in winit's tree; the `shape` feature is small (E; inside the measured stack, §9) | [crates.io](https://crates.io/crates/x11rb) V |
| `windows` | 0.101.0 (2026-11-30; all windows-rs crates now share one version) | MIT OR Apache-2.0 | Microsoft, monthly-ish | hook + UIA + power + MMDevice probe: 0.24 MB | [releases](https://github.com/microsoft/windows-rs/releases) V |
| `raw-window-handle` | 0.6.2 | MIT OR Apache-2.0 OR Zlib | stable | ~0 | [crates.io](https://crates.io/crates/raw-window-handle) V |

**What each platform gives a transparent, undecorated, always-on-top corner window:**

| Need | Windows 10/11 | X11 session (Xfce, KDE X11, …) | XWayland in GNOME 50 / Plasma 6 Wayland | Native Wayland |
|---|---|---|---|---|
| Per-pixel alpha | winit `with_transparent` = `DwmEnableBlurBehindWindow` with an empty region ([source](https://docs.rs/crate/winit/0.30.13/source/src/platform_impl/windows/window.rs) V). softbuffer `BitBlt`s a 32-bpp DIB and documents alpha as unsupported on Windows ([lib.rs](https://github.com/rust-windowing/softbuffer/blob/master/src/lib.rs) V). The documented path is a `WS_EX_LAYERED` window updated by `UpdateLayeredWindowIndirect` from a premultiplied BGRA DIB, with `prcDirty` for dirty rects ([docs](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-updatelayeredwindowinfo) V) | winit picks a 32-bit ARGB visual when transparent (source V). softbuffer's X11 backend `PutImage`s (SHM) at the window's depth and accepts depth 32 as a "HACK" ([source](https://docs.rs/crate/softbuffer/0.4.8/source/src/backends/x11.rs) V); its docs call premultiplied unsupported on X11 (V), yet the top byte reaches the server, so it should work (E, spike) | as X11 | softbuffer master: premultiplied supported (V); not used |
| Always on top | `WS_EX_TOPMOST` (source V) | `_NET_WM_STATE_ABOVE` (source V) | honored for X11 clients: Firefox PiP stays on top under XWayland, not native ([mutter#1258](https://gitlab.gnome.org/GNOME/mutter/-/issues/1258) V) | `set_window_level` is a no-op (source V) |
| Corner position | yes | yes | X11 clients place themselves (E, spike) | `set_outer_position` unsupported ([docs](https://docs.rs/winit/0.30.13/winit/window/struct.Window.html) V) |
| Click-through except head and back | winit's `set_cursor_hittest` is whole-window (`WS_EX_TRANSPARENT \| WS_EX_LAYERED`, V). Layered windows pass clicks through alpha-0 pixels ([SetLayeredWindowAttributes](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setlayeredwindowattributes) V), but the keyboard and paws are opaque, so toggle `WS_EX_TRANSPARENT` from a `GetCursorPos` poll while the pointer is near (E). `HTTRANSPARENT` only passes clicks within one thread (E) | winit sets a full or empty SHAPE input region (source V); call x11rb `shape_rectangles(SO::SET, SK::INPUT, …)` with the head and back rects ourselves (M: compiles) | as X11 (input shapes work under XWayland, E) | empty input region only (source V) |
| Skip taskbar, all workspaces | winit `with_skip_taskbar` ([docs](https://docs.rs/winit/0.30.13/winit/platform/windows/trait.WindowAttributesExtWindows.html) V), `WS_EX_TOOLWINDOW` | `with_x11_window_type` ([docs](https://docs.rs/winit/0.30.13/winit/platform/x11/trait.WindowAttributesExtX11.html) V) + `_NET_WM_STATE_SKIP_TASKBAR/STICKY` via x11rb (E) | as X11 (E) | — |
| Session | — | — | GNOME 50 removed the X11 session, XWayland stays ([The Register](https://www.theregister.com/2026/03/19/gnome_50/) V); force X11 with `EventLoopBuilderExtX11::with_x11` (source V) | — |

**Two traps found in winit's source (V):**
- winit recomputes a window's extended styles from its own flags (`window_state.rs`), so a
  `WS_EX_LAYERED` added behind its back is dropped at the next style change, and `SetLayeredWindowAttributes`
  makes later `UpdateLayeredWindow` calls fail (V, SetLayeredWindowAttributes docs). **Create the cat window
  with `CreateWindowExW` ourselves** (`WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`) on
  winit's thread; winit's message loop dispatches it (E). winit keeps the event loop, the tray and the
  settings window.
- XWayland under GNOME fractional scaling is blurry unless the `xwayland-native-scaling` experiment is
  on, and then the client must scale itself ([GNOME discourse](https://discourse.gnome.org/t/any-news-on-fixing-xwaylands-blurry-fractional-scaling/18163) V, reports only). The cat
  must read the X11 scale (winit's `scale_factor`, from `Xft.dpi`) and be tested at 125 % and 150 %.

## 2. Tray and menus

| Crate | Version today | License | Maintenance | Size (M) | Source |
|---|---|---|---|---|---|
| `tray-icon` | 0.28.0 (2026-12-03), MSRV 1.92 | MIT OR Apache-2.0 | tauri-apps, releases every few weeks | Linux default (GTK 3 + libappindicator): 0.50 MB but **71 shared libraries** at run time; `ksni` feature: 1.57 MB, only libc (zbus inside); Windows 0.38 MB | [README](https://github.com/tauri-apps/tray-icon) V |
| `muda` (menus) | 0.22.1 (2026-12-03) | Apache-2.0 OR MIT | same team | `gtk3` default; `snapshot` for ksni | [crates.io](https://crates.io/crates/muda) V |
| `ksni` | 0.3.8 (2026-11-26) | **Unlicense** | active | on zbus 5 | [crates.io](https://crates.io/crates/ksni) V |
| `libappindicator` | 0.10.0 | Apache-2.0 OR MIT | tauri-apps | needs `libgtk-3` + `libayatana-appindicator3` installed | [crates.io](https://crates.io/crates/libappindicator) V |

- The README: the default Linux backend "uses GTK 3 and `libappindicator` or `libayatana-appindicator`" and
  needs an event loop on its thread; the `ksni` backend "does not require these system libraries" and
  "manages its own worker thread" (V). **Use `tray-icon` with `default-features = false, features = ["ksni"]`
  on Linux** (StatusNotifierItem over D-Bus) and the default on Windows. No GTK in the packages.
- GNOME has no StatusNotifierItem host. Ubuntu ships the AppIndicator extension ([extension](https://extensions.gnome.org/extension/615/appindicator-support/) V);
  GNOME's own Status Icons extension covers only XEmbed icons and isn't default ([OMG! Ubuntu](https://www.omgubuntu.co.uk/2024/08/gnome-official-status-icons-extension) V);
  Fedora Workstation shows no tray (E). The spec's relaunch-opens-Settings is the way in there.
- `ksni`'s Unlicense is permissive but not in the spec's MIT/Apache/BSD/zlib list: `deny.toml` must allow
  it by name, or drop `ksni` and speak SNI over `zbus` directly (~300 lines, E).

## 3. Settings UI

| Option | Version today | License | Size (M) | Verdict |
|---|---|---|---|---|
| [`eframe`](https://crates.io/crates/eframe)/[`egui`](https://crates.io/crates/egui) on glow | 0.38.0 (2026-12-01) needs **Rust 1.95**; 0.35.0 (2026-06) is the newest on the pinned 1.92; a release every ~2 months | MIT OR Apache-2.0 | 0.35: 3.52 MB linux-arm64 without egui's default fonts, 4.89 MB with; 0.38: 3.26 / 3.95 MB; Windows 0.35: 3.62 MB. Links only libc/libm (GL is dlopened) | **Recommended** |
| `eframe` on [wgpu](https://crates.io/crates/wgpu) 30.0.2 | same | same | 6.13 MB linux-arm64, 6.75 MB Windows | no: +2.6 MB, a GPU stack for a form |
| [`egui_software_backend`](https://crates.io/crates/egui_software_backend) | 0.0.3 (2026-03-29), on egui 0.34 + softbuffer; one author, quiet since March | MIT OR Apache-2.0 | not measured | fallback if GL is missing (§11); young |
| [`iced`](https://crates.io/crates/iced) | 0.14.0 (2025-12-07); about one release a year | MIT | not measured | owns its runtime and loop; more than a settings form needs (E) |
| [`slint`](https://crates.io/crates/slint) | 1.19.1 (2026-11-24), MSRV 1.95; company-backed, frequent releases | GPL-3.0-only OR Slint Royalty-free 2.0 OR Slint Software 3.0 | not measured | **fails §6**: royalty-free requires an AboutSlint screen or a web badge and bars exposing its APIs ([terms](https://slint.dev/terms-and-conditions) V) |
| Native Win32 dialogs + GTK | — | — | GTK = a run-time dependency | no: two UIs to write, specs-driven generation twice |

- **One event loop:** `eframe::create_native` returns an `ApplicationHandler` "to run on your own event loop"
  ([docs](https://docs.rs/eframe/0.38.0/eframe/fn.create_native.html) V), so the app's winit loop can own the
  cat and forward the settings window's events. winit allows one event loop per process (E).
  **Simpler alternative:** Settings as a second process of the same binary (`catav --settings`): GL is
  loaded only while it is open, and it talks to the cat over the single-instance socket (E).
- The App trait is `fn ui(&mut self, ui: &mut Ui, frame: &mut Frame)` in 0.35 and 0.38 (V, M).
- Bring our own font to egui (the bundled fallback or the system UI font) instead of `default_fonts`: −0.7 to
  −1.4 MB (M).

## 4. Keyboard input

**Windows:**

| Way | What it is | Verdict |
|---|---|---|
| Raw Input, keyboard only | `RegisterRawInputDevices` (usage page 1, usage 6) with `RIDEV_INPUTSINK`, `WM_INPUT` to our window | **Recommended.** Microsoft: "in most cases … it should monitor raw input instead" of low-level hooks ([LowLevelKeyboardProc](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc) V) |
| winit `listen_device_events(Always)` | the same Raw Input, but it registers **mice and keyboards** together (`raw_input.rs`, V) | no: a 1000 Hz mouse wakes the app 1000 times a second (E) |
| `WH_KEYBOARD_LL` | `SetWindowsHookExW` | works, but the hook needs a message loop on its thread, and on Windows 7+ a slow callback is "silently removed"; timeout capped at 1 s (V, same page) |

- Labels: `ToUnicodeEx` (spec). Hide shortcut: `RegisterHotKey`. Keys typed into elevated windows and the
  secure desktop don't reach a normal-integrity app (E): a privacy plus; document it.
- **Password fields:** UI Automation `AddFocusChangedEventHandler`, then `UIA_IsPasswordPropertyId` (30019):
  "When the IsPassword property is TRUE and the element has the keyboard focus, a client application should
  disable keyboard echoing" ([docs](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-automation-element-propids) V).
  **Side effect:** Chromium/Edge turn their accessibility tree on when they detect "interactions from a UI
  Automation tool" ([Eric Lawrence](https://textslashplain.com/2021/10/12/accessibility-uia-troubleshooting/) V);
  that costs browser memory and CPU (§11).

**Linux:**

| Crate | Version today | License | Maintenance | Size | Source |
|---|---|---|---|---|---|
| `evdev` | 0.13.2 (2025-09-15) | Apache-2.0 OR MIT | slow (14 months since a release) but small and stable; `nix` 0.29 | evdev + xkbcommon + atspi + zbus probe: 1.32 MB (M) | [crates.io](https://crates.io/crates/evdev) V |
| `xkbcommon` | 0.9.0 (2025-08-09) | MIT | rust-x-bindings, slow | links `libxkbcommon.so.0` (present on every desktop, M: `ldd`) | [crates.io](https://crates.io/crates/xkbcommon) V |
| `atspi` | 0.30.0 (2026-05-06) | Apache-2.0 OR MIT | odilia-app (Odilia screen reader); pre-1.0 API churn (E) | in the probe above | [crates.io](https://crates.io/crates/atspi) V |
| `zbus` | **5.19.0** (2026-08-09); 6.6.0 newest | MIT | z-galaxy, very active | ~0.8 MB of the probes (E) | [crates.io](https://crates.io/crates/zbus) V |

- `ksni` and `atspi` both depend on zbus 5 (V), so pin **zbus 5**: one copy for tray, AT-SPI, idle and UPower.
- **The udev rule** (package file `/usr/lib/udev/rules.d/70-catav.rules`):
  `SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_KEYBOARD}=="1", TAG+="uaccess"`.
  It must sort before `73-seat-late.rules`, which runs the `uaccess` builtin on devices tagged `uaccess`
  ([rule file](https://third-party-mirror.googlesource.com/systemd/+/refs/heads/master/rules.d/73-seat-late.rules.in) V);
  logind then grants ACLs on those nodes to the user while their session on that seat is the active one
  ([sd-login(3)](https://www.freedesktop.org/software/systemd/man/latest/sd-login.html) V). It also grants every
  other process of that user read access to all keyboards: the README must say so (spec "A").
- **Keycap labels:** keycodes from evdev + a keymap. Under XWayland, `xkbcommon`'s `x11` feature
  (`keymap_new_from_device`, links `libxkbcommon-x11`) reads the compositor's keymap (E). The active layout
  is the weak spot: GNOME has no API for it, and its input-source settings update only on manual switches
  and can be empty ([gnome-shell#1258](https://gitlab.gnome.org/GNOME/gnome-shell/issues/1258), [rhbz#2231085](https://bugzilla.redhat.com/show_bug.cgi?id=2231085) V). KDE has `org.kde.keyboard` on D-Bus (E).
- **Password fields over AT-SPI:** focus events, role `PASSWORD_TEXT` (E). GTK and Qt apps report it (E);
  Chromium reads `org.a11y.Status` `IsEnabled` at start-up and otherwise exposes only a skeleton
  ([source](https://sources.debian.org/src/chromium/138.0.7204.183-1/ui/accessibility/platform/atk_util_auralinux.cc) V).
  Setting `IsEnabled` for the whole session to see browser fields is invasive: don't (E). Pop-ups stay off by default (spec).

## 5. Sensors and services

| Sense | Windows | Linux (GNOME / KDE, Wayland or X11) | New crate? |
|---|---|---|---|
| Idle time | `GetLastInputInfo` (all input) | GNOME: `org.gnome.Mutter.IdleMonitor.GetIdletime` (M: compiles with zbus). KDE Wayland: `GetSessionIdleTime` returns 0 or an error ([KDE 449488](https://bugs.kde.org/show_bug.cgi?id=449488) V) → `ext-idle-notify-v1` thresholds on a side Wayland connection ([protocol](https://wayland.app/protocols/ext-idle-notify-v1) V; `wayland-client` 0.31.15, MIT) or keyboard-only idle from evdev. X11 session: XScreenSaver via x11rb | none (+ `wayland-client` for KDE, optional) |
| Battery | `GetSystemPowerStatus` (M: compiles) | `/sys/class/power_supply/BAT*/{capacity,status}` polled once a minute; UPower `DisplayDevice` over zbus as the event-driven option (M: compiles) | none |
| Headphones | default render endpoint → `PKEY_AudioEndpoint_FormFactor` = Headphones (3) or Headset (5) ([docs](https://learn.microsoft.com/en-us/windows/win32/api/mmdeviceapi/ne-mmdeviceapi-endpointformfactor) V), `IMMNotificationClient` for changes | best effort: `pactl --format=json list sinks` (active port type "Headphones"; Bluetooth `device.form_factor`) ([example](https://community.mnt.re/t/should-headphones-be-detected-automatically/828/7) V), re-read on `pactl subscribe` events; or `libpulse-binding` 2.30.1 (MIT OR Apache-2.0, links libpulse) | none |
| Date, time zone, zone city | `GetLocalTime`, `GetDynamicTimeZoneInformation`; the IANA id from `Windows.Globalization.Calendar.GetTimeZone` ([docs](https://learn.microsoft.com/en-us/uwp/api/windows.globalization.calendar.gettimezone) V); city coordinates from a bundled `zone1970.tab` (~20 KB, E) | `localtime_r` (`tm_gmtoff`, `tm_isdst`); IANA name from the `/etc/localtime` link; coordinates from `/usr/share/zoneinfo/zone1970.tab` (M: present in Debian's tzdata, `UA +5026+03031 Europe/Kyiv`) | none (`jiff` 1.1.0 Unlicense OR MIT and `chrono-tz` 0.10.4 would carry a tz database) |
| Single instance | named mutex + `FindWindowW` / `WM_COPYDATA` to the running copy | abstract Unix socket (`std::os::linux::net::SocketAddrExt`, E) | none (`single-instance` 0.3.3 is from 2021; `interprocess` 2.4.11 is more than needed) |
| Launch at login | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` ([docs](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys) V) | `~/.config/autostart/catav.desktop` (XDG autostart, E) | none (`auto-launch` 0.6.0 not needed) |

**Crates considered and not needed** (versions, licenses and dates V from crates.io; sizes E):

| Crate | Version (date) | License | Maintenance | Size | Use only if |
|---|---|---|---|---|---|
| [`wayland-client`](https://crates.io/crates/wayland-client) | 0.31.15 (2026-07-22) | MIT | Smithay, active | ~0.2 MB | KDE idle via `ext-idle-notify-v1` |
| [`libpulse-binding`](https://crates.io/crates/libpulse-binding) | 2.30.1 (2025-04-19) | MIT OR Apache-2.0 | slow | small, links libpulse | `pactl` parsing proves brittle |
| [`starship-battery`](https://crates.io/crates/starship-battery) | 0.12.0 (2026-09-27) | ISC | active | small | never: sysfs and `GetSystemPowerStatus` suffice (`battery` 0.7.8 is from 2020, `upower_dbus` 0.3.2 from 2023) |
| [`jiff`](https://crates.io/crates/jiff) / [`chrono-tz`](https://crates.io/crates/chrono-tz) | 1.1.0 (2026-12-02) / 0.10.4 (2025-07-11) | Unlicense OR MIT / MIT OR Apache-2.0 | very active / active | 0.3–1 MB with a tz database | never: the OS calls above give `LocalTime` |
| [`interprocess`](https://crates.io/crates/interprocess) / [`single-instance`](https://crates.io/crates/single-instance) | 2.4.11 (2026-11-30) / 0.3.3 (2021-12-16) | 0BSD OR Apache-2.0 / MIT | active / stale | 0.1–0.2 MB / small | never: `std` socket + Win32 mutex |
| [`auto-launch`](https://crates.io/crates/auto-launch) | 0.6.0 (2026-01-10) | MIT | active | small | never: one registry value, one file |
| [`fontconfig`](https://crates.io/crates/fontconfig) / [`fontdb`](https://crates.io/crates/fontdb) | 0.11.0 (2026-06-17) / 0.24.0 (2026-07-29) | MIT / MIT | active / active | small + libfontconfig / ~0.2 MB | spawning `fc-match` is too slow or missing |
| [`lyon`](https://crates.io/crates/lyon) / [`vello`](https://crates.io/crates/vello) | 1.0.19 (2026-03-08) / 0.12.0 (2026-11-11) | MIT OR Apache-2.0 / Apache-2.0 OR MIT | stable / active | ~0.3 MB / wgpu, > 2.6 MB | only for §7 (c) |

The `LocalTime` stimulus the core takes (`catav-core/src/behavior/senses/local_time.rs:9-22`) needs month,
day, seconds into the day, southern, UTC offset, DST and the zone city: all of it comes from the calls above.

## 6. Fonts

| Platform | Where the UI font is | How to find it |
|---|---|---|
| Windows | Segoe UI (`%WINDIR%\Fonts\segoeui.ttf`); Windows 11's Segoe UI Variable (`SegUIVar.ttf`, wght + opsz axes like SF) (E) | `SHGetKnownFolderPath(FOLDERID_Fonts)` + `memmap2`, as `MacFonts` maps SF; DirectWrite's system collection is the robust lookup (windows crate, E) |
| Linux | GNOME 48+: Adwaita Sans (an Inter derivative), aliased to `system-ui` in fontconfig ([Adwaita fonts](https://blogs.gnome.org/monster/?p=33), [BLFS](https://wiki.linuxfromscratch.org/blfs/ticket/21304) V); KDE: Noto Sans (E) | `fc-match -f '%{file}' system-ui`, then `sans-serif`, via `std::process` (no crate, E). `fontconfig` 0.11.0 (MIT) links libfontconfig; `fontdb` 0.24.0 + `fontconfig-parser` 0.5.8 (MIT) scan every font at start-up (E) |

**Bundled fallback: Noto Sans** (OFL-1.1 with no Reserved Font Name, so a subset may keep the name;
[OFL.txt](https://github.com/notofonts/latin-greek-cyrillic/blob/main/OFL.txt) V). OFL fonts may ship
inside MIT software if the font keeps its license file (E). Subsets made with `pyftsubset` (M):

| Subset (Basic Latin, Latin-1, Latin Ext-A, Cyrillic + Ukrainian Ґ, punctuation, €) | Size |
|---|---|
| Noto Sans Regular, static, no hinting | 39.7 KB |
| Noto Sans variable, wdth pinned, wght 400–700 | 72.5 KB |
| Noto Sans variable, wdth pinned, full wght axis | 104 KB |
| JIS "英数", "かな", "カナ" from Noto Sans JP at 500 (closes the 3b carry: `.notdef` on JIS) | 4.1 KB |

Noto Sans lacks ⇧ ⌘ ⌫ ⏎ (M); the PC keycaps use words, so that's fine.

## 7. CPU strategy for the raster path

**Inputs.** M4 Pro P-core, 240 pt at 2× (480 × 412 = 198 K px): idle 1.41 ms, typing 1.83 ms, asleep 1.44 ms,
Christmas 2.47 ms per frame, raster > 99 % (3b handoff, M there). Phase 2's 240 pt vs 140 pt rows
(`render-cost.md` 5d: idle 1639 / 968 µs, typing 1816 / 1191 µs) give a fixed part plus a per-pixel part
(E): idle ≈ 0.54 ms + 4.4 µs per 1000 px, typing ≈ 0.87 ms + 4.8 µs per 1000 px at today's level.

**Pixels on Windows/Linux (E).** "Large" at 100 % scaling is 240 × 206 px (49 K), at 125 % 300 × 258 (77 K),
at 150 % 111 K, at 200 % the Mac's 198 K. The common laptop is 125 %: idle ≈ 0.88 ms, typing ≈ 1.24 ms on
the M4 Pro. A mid-range x86 laptop core is taken as 2–4× slower (the brief's assumption; Geekbench-class gaps
of 1.7–3.3× plus SSE2 vs NEON, E). tiny-skia picks SIMD at compile time only: x86-64 builds get SSE2, AVX2 needs
`-C target-cpu=haswell` and the binary is "non-portable" ([README](https://github.com/linebender/tiny-skia) V).

Every figure below is E, built from the M figures named in it.

| Strategy | Idle (% of one core) | Typing | Size | Effort | Fidelity | Platforms |
|---|---|---|---|---|---|---|
| **(a)** today's raster, every frame, full present | 30 fps: 1.75–3.5 ms → **5.3–10.5 %** + present 0.3–0.9 % (ULW of 310 KB/frame, E) | 60 fps: 2.5–5.0 ms → **15–30 %** | 0 | done | exact (the parity raster) | both |
| **(a+)** (a) + dirty rects (skip the clear and the static composites, about −0.25 ms of 1.45 at 2×, so ≈ −17 %) + idle 20 fps, typing 30 fps, asleep 10 fps | 20 fps: 0.73 ms × 2–4 → **2.9–5.8 %** | 30 fps: **6.7–13 %** | 0 | small (render-cost levers 1 and 4) | exact | both |
| **(d-CPU)** (a+) + cached bitmaps for leaves whose only change is their transform (34 a frame in idle, the breathing body and head), composited bilinear; re-raster only the 9.5 leaves that change (11 % of pixels, backend study M) | re-raster 0.15–0.3 ms + composite 0.1–0.4 ms at 2× on the M4 → at 125 % ≈ 0.2–0.45 ms × 2–4 → 30 fps **1.2–5.4 %**, 20 fps **0.8–3.6 %** | ≈ +0.1–0.2 ms per frame for keys and bubbles | 0 | medium (a layer cache keyed like the op stream's identity) | inexact on screen (sub-pixel resampling softens edges); parity path unchanged | both |
| **(d-GPU)** the same leaves as GPU layers: DirectComposition visuals on Windows, GL quads on Linux | re-raster only: 0.2–0.8 ms + submit 0.05–0.2 ms → 30 fps **0.8–3 %** | like d-CPU minus the composite | Linux ≈ 0 (glow + glutin already come with egui); Windows: `windows` features | large (two presenters) | as d-CPU | both, two codepaths |
| **(b)** platform compositor fed by the display list (the Mac's Core Animation analogue): `Windows.UI.Composition` shape visuals via `ICompositorDesktopInterop::CreateDesktopWindowTarget` and `CompositionPath` from Direct2D geometry ([Visual layer](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/using-the-visual-layer-with-win32), [IGeometrySource2D](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.igeometrysource2d) V) | step + build + diff 45–90 µs on the M4 → 0.1–0.36 ms, + commit (Core Animation's 0.33–0.43 ms a frame on the M4, taken ×1–4) → **1.3–6 %** (E, wide) | ≈ 2× idle (E) | small | very large: masks, shadows, blur effects and text all need Composition-specific work | a third rasterizer (DWM/D2D), new parity rulings | **Windows only**: Linux has no client compositor API (XRender lacks the needed masks and AA paths, E) |
| **(c)** GPU rasterizer for the whole list: glow + `lyon` 1.0.19 (MIT OR Apache-2.0) tessellation, shader gradients, stencil masks, shader blur; or `vello` 0.12.0 on wgpu | 0.3–0.8 ms a frame → **1–2.5 %** + GPU wake-ups | ~2–5 % | glow: +~0.3 MB lyon; vello: wgpu's +2.6 MB and more → over budget | very large: a second renderer, 3–5 k lines | new pixels everywhere | both |

**Reading it.** (a) misses any reasonable budget for an always-on companion. (a+) is cheap and roughly halves
it. The cached-part compositor (d) is where most of a platform compositor's gain comes from, and on the CPU
it needs no new stack; a GPU adds little in idle because the re-raster of changing leaves dominates. (b) gives
Windows what the Mac has, at a cost Linux can't share. (c) rewrites the art's pixels.

## 8. CI and local Linux builds

| Fact | Value |
|---|---|
| Runner labels | `ubuntu-latest` = Ubuntu 26.04 x64, `windows-latest` = Windows Server 2025, `macos-latest` = macOS 26 arm64; also `ubuntu-24.04-arm`, `windows-11-arm` ([runner-images](https://github.com/actions/runner-images) V) |
| Ubuntu packages | with the ksni stack: `pkg-config libxkbcommon-dev` only (M: every probe built with just these), plus `libxkbcommon-x11-dev` if `xkbcommon`'s `x11` feature is used (E). The GTK tray would add `libgtk-3-dev libayatana-appindicator3-dev` (16 s of apt, M) |
| Actions | `actions/checkout` v7.0.1, `Swatinem/rust-cache` v2.9.3, `EmbarkStudios/cargo-deny-action` v2.1.5 (GitHub API, V). rustup on the runners installs the toolchain and components from `rust/rust-toolchain.toml` by itself (E) |
| Times | cold `cargo test -p catav-core` 37 s, `-p catav-draw` 33 s in Docker on 4 cores (M). GitHub's 4-vCPU Linux: a cold workspace build + test ≈ 3–5 min, cached ≈ 1–2 min; Windows ≈ 1.5–2× that (E) |
| Gaps on Linux | `catav-draw/tests/layer_ops.rs` `replaying_ops_reproduces_every_frame` fails on Linux (M): it loads `MacFonts` (`/System/Library/Fonts`), like `tests/text.rs` and `tests/shadows.rs` (3b handoff). Gate them on macOS or give them a font fixture before the Linux job is required |

A sketch of the test job (E: the deny action's inputs untested):

```yaml
jobs:
  test:
    strategy: { fail-fast: false, matrix: { os: [ubuntu-latest, windows-latest, macos-latest] } }
    runs-on: ${{ matrix.os }}
    defaults: { run: { working-directory: rust } }
    steps:
      - uses: actions/checkout@v7
      - if: runner.os == 'Linux'
        run: sudo apt-get update && sudo apt-get install -y --no-install-recommends pkg-config libxkbcommon-dev
      - uses: Swatinem/rust-cache@v2
        with: { workspaces: rust }
      - run: cargo test --workspace --locked
      - if: runner.os == 'Linux'
        uses: EmbarkStudios/cargo-deny-action@v2
        with: { manifest-path: rust/Cargo.toml }
```

**Local Linux tests on the arm64 Mac (M):**

```sh
docker run --rm -v "$PWD/rust:/src:ro" -v catav-registry:/usr/local/cargo/registry -v catav-target:/target \
  -e CARGO_TARGET_DIR=/target rust:1.92-slim-bookworm sh -c 'apt-get update -qq &&
  apt-get install -y -qq pkg-config libxkbcommon-dev && mkdir /w &&
  tar -C /src --exclude=./target -cf - . | tar -C /w -xf - && cd /w && cargo test'
```

Copying out of the read-only mount keeps `Cargo.lock` writes, the macOS `target/` and the build off the shared
folder; the named volumes keep the registry and the Linux target warm. apt takes about 2 s. Windows cross-builds
work in the same container (`x86_64-pc-windows-gnu` + `gcc-mingw-w64-x86-64`, M), for size checks only. **Caveat seen here:** a source file overwritten in place on the
host was once compiled truncated in the container (Docker Desktop's file sharing served the old length); a
re-copy fixed it.

## 9. Recommended stack

| Role | Windows | Linux |
|---|---|---|
| Event loop, settings window | winit 0.30.13 | winit 0.30.13 (`x11` only, `with_x11()`) |
| Cat window and presenter | own `CreateWindowExW` layered window, `UpdateLayeredWindowIndirect` (premultiplied BGRA DIB, `prcDirty`) | winit window (ARGB visual) + softbuffer 0.4.8 X11 (spike: alpha) or an own x11rb SHM `PutImage`; x11rb SHAPE input region |
| Click-through | `WS_EX_TRANSPARENT` toggled from a `GetCursorPos` poll near the window | SHAPE input rects for head and back |
| Tray, menus | tray-icon 0.28 + muda 0.22 (default) | tray-icon 0.28 `ksni` + muda `snapshot` |
| Settings, stats | eframe/egui 0.35 glow without `default_fonts` (0.38 if the toolchain moves to ≥ 1.95) | same |
| Keys | Raw Input (keyboard only), `ToUnicodeEx`, `RegisterHotKey` | evdev 0.13 + udev `uaccess` rule, xkbcommon 0.9 |
| Password fields | UIA focus events + `IsPassword` (windows crate) | atspi 0.30 on zbus 5 |
| Idle, battery, headphones, time, single instance, autostart | windows crate calls (§5) | zbus calls, sysfs, `pactl`, libc, `zone1970.tab`, `std` sockets and files (§5) |
| Fonts | Segoe UI from the Fonts folder | `fc-match system-ui` |
| Fallback font | Noto Sans subset (≈ 40–105 KB) + 4 KB JIS glyphs | same |

**Measured size of that stack (M).** One binary that links all of the row's crates for its OS and runs the
real cat (`CatSession` → `Renderer` → `raster::render`), so LTO keeps what the app will keep; egui without
`default_fonts`, no bundled font yet:

| Target | Binary | gzip -9 | xz -9e | Headroom to 8 MB |
|---|---|---|---|---|
| Linux x86-64 (cross gcc) | **7.58 MB** | 3.32 MB | 2.49 MB | **0.42 MB** |
| Linux arm64 | 6.08 MB | 2.90 MB | 2.03 MB | 1.92 MB |
| Windows x86-64 (mingw) | 5.20 MB | 2.42 MB | 1.83 MB | 2.80 MB |

Pieces (linux-arm64, M): core + draw ≈ 0.94 MB (the full binary minus the same stack without the cat),
eframe/egui glow 3.52 MB alone, window 1.01 MB, ksni tray 1.57 MB, evdev + xkbcommon + atspi + zbus 1.32 MB
(zbus shared). x86-64 code is about 1.33× arm64's (`.text` 6.2 vs 4.7 MB, M). `opt-level="z"` made the x86-64
binary *bigger* (8.21 MB, M) and `-C force-unwind-tables=no` saved nothing (std keeps its tables, M).
Levers if it grows: egui 0.38 (−0.26 MB, M, needs Rust 1.95), plain zbus calls instead of `atspi` (E −0.2–0.4 MB).

**New dependencies and licenses** (all V from crates.io unless marked):

| Crate | License | Where |
|---|---|---|
| winit 0.30.13 | Apache-2.0 | both |
| softbuffer 0.4.8 | MIT OR Apache-2.0 | Linux |
| x11rb 0.13 | MIT OR Apache-2.0 | Linux |
| raw-window-handle 0.6.2 | MIT OR Apache-2.0 OR Zlib | both |
| tray-icon 0.28.0, muda 0.22.1 | MIT OR Apache-2.0 | both |
| ksni 0.3.8 | Unlicense (allow by name in `deny.toml`) | Linux |
| eframe/egui 0.35.0 (glow, glutin 0.32.3, glow 0.17) | MIT OR Apache-2.0; glutin Apache-2.0; glow MIT OR Apache-2.0 OR Zlib | both |
| windows 0.101.0 | MIT OR Apache-2.0 | Windows |
| evdev 0.13.2 | Apache-2.0 OR MIT | Linux |
| xkbcommon 0.9.0 | MIT | Linux |
| atspi 0.30.0, zbus 5.19 | Apache-2.0 OR MIT; MIT | Linux |
| Noto Sans subset (data) | OFL-1.1 (license file shipped) | both |

**Duplicates `cargo deny` will report (V from dependency lists):** winit 0.30 uses `windows-sys` 0.52 while
tray-icon, muda and softbuffer use 0.60–0.61 and the app uses `windows` 0.101. Bindings-only crates cost little
at link time (E); list them in `deny.toml`'s skip. Pin x11rb 0.13 (winit's and softbuffer's), not the newest 0.14.

## 10. CPU recommendation

1. **Build (a+) first**, behind the `Presenter` trait: full-frame tiny-skia raster, dirty-rect present
   (`prcDirty`; X11 sub-image `PutImage`), skip unchanged frames, and a Windows/Linux frame-rate policy
   (idle 20, typing 30, asleep 10 fps). The frame rates are a product call for the user (render-cost lever 4).
2. **Measure before building more (first task of phase 4):** `make draw-bench`'s scenes on two x86 laptops
   (one Windows 11, one Ubuntu 26.04; e.g. an Intel i5 U-series and a Ryzen 5 U-series) at 100/125/150 %,
   SSE2 vs `target-cpu=x86-64-v3`, plus app CPU over 30 s in a real window as `make energy` does.
3. **Gate (proposal, not in the spec):** app CPU on the reference laptop ≤ 3 % idle, ≤ 1.5 % asleep,
   ≤ 10 % typing, of one core.
4. **If (a+) misses:** build (d-CPU), on screen only, with a ruling on its inexactness (parity, previews and
   catav-snap keep the exact raster). Only if that still misses, move the cached leaves to the GPU (d-GPU).
5. **Don't build (b) or (c):** (b) is Windows-only and a third rasterizer; (c) is a second art renderer.
6. Don't ship `x86-64-v3` blindly: Windows 11's supported-CPU list includes Celeron/Pentium parts without AVX2 (E);
   decide from step 2's gain.

## 11. Top risks and how the plan de-risks them early

| # | Risk | Spike (early task) | Done when |
|---|---|---|---|
| 1 | **CPU on x86** (§7): an idle cat at 5–11 % of a core | Task 1: the bench and an app-CPU probe on two x86 laptops (§10 step 2) | numbers recorded; (a+) or (d-CPU) chosen against the gate |
| 2 | **The window on each desktop:** per-pixel alpha through softbuffer on X11, the Win32 layered window beside winit, on-top/corner/sticky/input shape under XWayland, fractional scaling blur | Task 2: a ~300-line presenter probe (transparent cat bitmap, head-and-back click region, Alt-drag) on Windows 10, Windows 11, Ubuntu 26.04 (GNOME 50, Wayland), Fedora (GNOME), Plasma 6 Wayland, at 100/125/150 % | a screenshot matrix and a pass/fail table |
| 3 | **Password detection's reach and side effects:** UIA focus listening switching Chromium/Edge accessibility on; AT-SPI missing browsers and terminals | Task 3: list which apps report `IsPassword` / `PASSWORD_TEXT` (browser login forms, Windows Hello/credential prompts, GTK/Qt dialogs, `sudo` in terminals) and measure Edge's memory and CPU with and without the UIA handler | a coverage table for the README; a ruling if Edge's cost is visible |
| 4 | **Linux keyboard and layout:** the `uaccess` rule's reach (any process of the user reads keyboards), the active layout on GNOME | Task 4: install the rule from a `.deb` on Ubuntu, read keys under Wayland, switch layouts and check the labels | rule text final; label behavior on layout switch documented |
| 5 | **Toolchain and GL:** egui ≥ 0.36 needs Rust 1.95 (pinned 1.92); glow needs OpenGL, absent on some VMs/RDP sessions (E) | in Task 2: run the settings window in a Windows VM with the basic display adapter | toolchain bump decided; `egui_software_backend` fallback needed or not |
| 6 | **No tray on stock GNOME** (Fedora) | covered by the spec's relaunch-opens-Settings; test it in Task 2 | the first-run window says how to open Settings |
| 7 | **Size creep:** the measured stack leaves 0.42 MB of the 8 MB budget on Linux x86-64 (§9) | the release workflow's size check (phase 5), and a size line in each task's review | under 8 MB binary, 6 MB package |
