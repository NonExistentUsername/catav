# Settings, Stats and the Rest on Windows and Linux (Phase 4b) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** finish the first Windows/Linux release of `catav-desktop`:
- Settings and the stats popover in egui, generated from the core's specs as on the Mac;
- battery and headphones;
- keycap labels in the active layout;
- the hide shortcut and launch at login;
- the first-run window;
- a second launch opens Settings;
- settings that are actually saved.

**Architecture:**
1. **One program.** Settings, the stats popover and the first-run window are plain winit windows on the app's one event loop. Each is created when opened and dropped when closed, and events are routed by `WindowId`.
2. **egui on the CPU.** `egui` + `egui-winit` lay out the UI. A small CPU raster of egui's meshes paints them into a `softbuffer` surface. There is no GL, no eframe and no GPU stack.
3. **Logic in the shell, OS in the desktop.** A view model and a pure `apply(change)` live in `catav-shell` and are tested everywhere. The desktop turns the resulting effects into driver, presenter, OS and file actions.

**Tech Stack:**
- Rust 1.92.0;
- `egui` 0.35 and `egui-winit` 0.35 (no default features), `softbuffer` 0.4 (now on Windows too);
- winit 0.30.13, `windows` 0.101, `zbus` 5 (all already in);
- dev-only: `egui_kittest` 0.35, for interaction tests.

**Spec:** `docs/superpowers/specs/2026-12-02-rust-core-multiplatform-design.md` (§4 "The desktop app", "Settings and the stats popover", "Sensors in the first Windows/Linux release", "Also in the first Windows/Linux release"; §5 phase 4; §6).

**Inputs every implementer reads for their task:**
- `docs/superpowers/notes/2026-12-04-phase4b-map.md`: what to mirror from the Mac, the exact Rust APIs, and gaps G1–G23 (cited below as "map G<n>");
- `docs/superpowers/notes/2026-12-04-egui-spike.md`: the host design, the CPU raster, measured costs and the gotchas (cited as "spike §<n>"); the spike's code is in `/tmp/egui-spike/spike.patch` while it lasts;
- `docs/superpowers/notes/2026-12-04-phase4a-handoff.md`: "Carries into phase 4b", the Windows try checklist, the rulings.

## Global Constraints

- **The user's decisions:**
  - Settings ships **inside the one desktop program**, with the budget raised (2026-12-04, "One program, raise budget").
  - Unchanged from phase 4a:
    - frame rates idle 20 / typing 30 / asleep 10 fps;
    - CPU target ≤ 3 % idle, ≤ 1.5 % asleep, ≤ 10 % typing (one core, typical laptop);
    - the inexact bitmap reuse needs the user's OK;
    - "build as is": no Windows PC or Linux machine is available now, so verify Linux in Docker (Xvfb, openbox) and Windows by cross-compiling plus test runs under Wine.
- **Size:** release binary **≤ 10 MB on Linux x86-64** and **≤ 8 MB on Windows** (expected about 9.3 and 6.0 MB; spike §4). Measure and record in `docs/superpowers/notes/2026-12-04-desktop-cpu.md` in every task that adds code or dependencies.
- **No GL and no GPU stack:** egui is painted by the app's CPU raster into softbuffer (spike verdict). No eframe, no glutin, no wgpu. No AccessKit in 4b (ruling, see the plan's end). egui's built-in fonts stay off: egui gets the bundled Noto subsets and the system UI font.
- **CPU:**
  - **Settings closed:** the cat's loop wake-ups and CPU are the same as in phase 4a (`--probe idle` and `--probe typing`, compared in one Docker session).
  - **Settings open and untouched:** no periodic repaint beyond what egui asks for, and nothing faster than 1 Hz for live text.
  - **A ▶ preview playing:** only the preview's rectangle is redrawn and presented.
- **The Mac is unaffected:**
  - `make test` stays green, and `snap_hashes.txt`, the golden traces and `make ca-parity` are unchanged;
  - the C ABI is unchanged;
  - shell additions are new functions, used by `catav-ffi` only if it already had the same logic in Swift (it doesn't need to).
- **Privacy (spec §2, §4), unchanged:**
  - Key pop-ups are off by default.
  - Nothing typed in a password field or at the lock screen reaches the brain, stats or pop-ups.
  - No typed text is stored, logged or sent, and the app does no networking.
  - Keys typed into Catav's own windows reach the cat like any typing, as on the Mac (the key reader is global).
  - The hide shortcut is matched on key codes only.
- **Dependencies:**
  - MIT/Apache/BSD/zlib-compatible, with `cargo deny check` green.
  - A crate beyond the Tech Stack needs a reason in its task report.
  - No GTK, and no clipboard crate unless Task 8 measures it at ≤ 0.3 MB.
- **Wording:**
  - English, the desktop's words: "this computer", "Alt", "Ctrl", "Win" on Windows and "Super" on Linux.
  - The unavailable text is exactly **"Not available on this system"**.
- **Workspace rules (phase 4a):**
  - cargo runs from `rust/`;
  - `opt-level = 3` for `catav-shell` and `catav-desktop`;
  - OS code only in `catav-desktop`; `catav-shell` has no OS crates and no threads.
- **Docker hazard:** Docker Desktop can serve stale file contents. Checksum the sources and force a rebuild of edited crates before trusting a Docker run.
- **Commits:**
  - every message ends with `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`;
  - run `cd rust && cargo fmt` first;
  - CI-equivalent checks and `make test` stay green after every task;
  - never push.

## Review Focus

1. **Closing any Catav window** (Settings, stats, first-run) with its close button, Alt+F4 or the window manager.
   - Expected: only that window goes; the cat keeps running. A closed window's late `Destroyed` event must not reach the cat's presenter (spike §7: on Linux it would quit the app).
   - Task 1: `closing_a_window_keeps_the_cat`.
2. **Opening Settings or the stats window on Windows.**
   - Expected: no key reaches the cat or the stats. winit's `focus_window()` injects an Alt press that Raw Input reads (spike §7).
   - Task 1: `opening_a_window_sends_no_key`.
3. **Settings files from another or newer version:** unknown keys, a wrong type, or an unavailable module stored as on.
   - Expected: unknown keys survive a save; a bad value falls back to its default; an unavailable module shows "Not available on this system" with its stored switch kept.
   - Task 2: `unknown_prefs_keys_survive_a_save` and `an_unavailable_module_keeps_its_stored_switch`.
4. **The hide shortcut pressed in a password field or at the lock screen.**
   - Expected: the cat hides or shows, and no key reaches the brain, stats or pop-ups.
   - Task 7: `the_hide_shortcut_works_behind_the_gate`.
5. **Settings left open, or closed in the middle of a ▶ preview.**
   - Expected: while open and untouched, nothing repaints. A playing preview redraws only its rectangle. After closing, no repaint or wake-up is left behind.
   - Task 3: `closed_settings_stop_repainting` and `a_preview_redraws_only_its_rect`.

---

### Task 1: The window host — egui on the CPU, Settings opens and closes

**Files:**
- Create:
  - `rust/catav-desktop/src/ui/{mod.rs, host.rs, raster.rs, fonts.rs}`;
  - `rust/catav-desktop/tests/ui_host.rs`, `tests/ui_raster.rs`, `tests/golden/ui/` (PNGs).
- Modify:
  - `rust/catav-desktop/src/{app.rs, tray.rs, instance.rs, present/x11.rs, present/windows.rs}`;
  - `rust/catav-desktop/Cargo.toml`, `rust/deny.toml`;
  - `docs/superpowers/notes/2026-12-04-desktop-cpu.md`.

**Interfaces:**
- **Produces, in `ui/mod.rs`:**
  - `pub enum Surface { Settings, Stats, Welcome }`.
  - `pub trait View { fn title(&self) -> &str; fn size(&self) -> (f32, f32); fn ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Vec<Action>; fn wants_repaint(&self, now: Instant) -> Option<Instant> { None } }`.
  - `Model` is a read-only snapshot the app builds; `Action` is what a view asks for. Task 1 defines both with what it needs (`Action::Close`). Tasks 2–8 add variants.
- **Produces, in `ui/host.rs`:**
  - `pub struct UiWindow` (one open window): `open(event_loop, surface, view: Box<dyn View>, near: Option<Display>) -> Result<UiWindow, UiError>`, `id() -> WindowId`, `window_event(&mut self, &WindowEvent, &Model) -> (Vec<Action>, Outcome)`, `due() -> Option<Instant>`, `paint_if_due(now, &Model)`.
  - `Outcome::{Keep, Close}`.
  - `pub struct Windows` holds at most one `UiWindow` per `Surface`: `open_or_raise(surface, …)`, `route(id, event) -> Option<…>` (None = not ours), `close(surface)`, `due() -> Option<Instant>`.
- **Produces, in `ui/raster.rs`:** `pub fn paint(frame: &mut Frame, size: [u32; 2], ppp: f32, prims: &[egui::ClippedPrimitive], textures: &mut Textures, clear: egui::Color32)`.
  - `Frame` is u8 premultiplied RGBA, not the spike's f32 (spike §8).
  - `Textures` applies `TexturesDelta`.
  - `pub fn blit(frame: &mut Frame, at: Rect, pixels: &tiny_skia::Pixmap)` copies a cat pane's pixels straight into the frame (spike §8). Task 3 uses it.
- **Produces, in `ui/fonts.rs`:** `pub fn definitions(system_ui: Option<FontSource>) -> egui::FontDefinitions`. It uses the system UI font (Segoe UI / `fc-match system-ui`, as `catav-draw`'s loaders find it) with the bundled Noto Sans subset and the JIS glyphs as fallbacks; no egui default fonts.
- **Opening:**
  - Tray: a new item **Settings…** (`TrayCommand::OpenSettings`, id `catav.settings`).
  - Second launch: `instance::Request::Settings` ("settings") replaces `Show` as what a second launch sends. It opens Settings and shows the cat (map G18).
  - On first open, the window is centred on the cat's display.
- **Theme:** light or dark from the system. On Windows that is `event_loop.system_theme()`. On Linux it is the XDG portal's `org.freedesktop.appearance color-scheme` over zbus, falling back to light.

- [ ] **Step 1: Write the failing tests:**
  - `closing_a_window_keeps_the_cat` (Review Focus 1): routing a `Destroyed` or `CloseRequested` for a Settings id, before or after it closed, leaves the cat's presenter untouched. On Linux, `X11Presenter` handles only its own id (`present/x11.rs` gains `id()`).
  - `opening_a_window_sends_no_key` (Review Focus 2): the Windows open path never calls `Window::focus_window()`. Test it through a `Raise` trait seam with a fake that records calls. Real Windows raises via `SetForegroundWindow` from the tray command's context.
  - `raster_matches_golden` (`tests/ui_raster.rs`): a fixed egui scene (text in Latin, Cyrillic and Japanese; a checkbox, a combo, a slider, a rounded frame) is painted at 1×, 1.5× and 2×. It matches `tests/golden/ui/*.png` within 1/255 per channel on 99.9 % of pixels. Record the PNGs with `CATAV_RECORD_UI=1`.
  - `second_launch_opens_settings`: the Linux two-process test from phase 4a, now with `Request::Settings`. It yields `UserEvent::Instance(Request::Settings)`.
  - `settings_closed_costs_nothing`: with no window open, `Windows::due()` is `None` and no egui context exists.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement** the host, the raster (from the spike, u8 frame), fonts and routing in `App::window_event`.
  - Paint the first frame before `set_visible(true)` (spike §2: a hidden Windows window gets no `WM_PAINT`).
  - Fold egui's repaint delay into the loop's `WaitUntil` through `Windows::due()`.
  - Settings opens with an empty tab bar **General · Cat · Behavior · Privacy · About**. About is filled in: the name, `env!("CARGO_PKG_VERSION")`, "A little cat that types with you.", "Third-party notices: THIRD-PARTY-NOTICES.txt next to the program", and "© Catav contributors".
  - Linux: give Settings `WM_CLASS ("catav", "Catav")` and the tray glyph as its icon. Pass ksni's XDG activation token into `with_activation_token` when the tray opens it (best effort; spike §7).
- [ ] **Step 4: Run:**
  - the new tests;
  - `make test`;
  - the Docker suite, plus the Xvfb smoke, plus a new smoke step that opens Settings through `--probe` hooks, screenshots it into the CI artifact, closes it and checks the cat still paces at 20 fps;
  - the Windows cross-build (release, clippy, test compile) and its tests under Wine;
  - `cargo deny check`.

  Record:
  - the sizes;
  - idle and typing wake-ups with Settings never opened, against phase 4a in the same session;
  - the RSS before, during and after opening Settings.

  Expected: PASS; Linux x86-64 ≤ 10 MB.
- [ ] **Step 5: Commit:** "desktop: egui window host on the CPU; Settings opens from the tray and a second launch".

### Task 2: The Settings model and saving it (shell)

**Files:**
- Create:
  - `rust/catav-shell/src/form.rs`;
  - `rust/catav-shell/tests/form.rs`.
- Modify:
  - `rust/catav-shell/src/{prefs.rs, app.rs, lib.rs}`;
  - `rust/catav-core/src/modules/petting/petting_module.rs` (map G5);
  - `rust/catav-desktop/src/{store.rs, app.rs}`.

**Interfaces:**
- **Produces, in `catav_shell::form`:**
  - `pub const UNAVAILABLE: &str = "Not available on this system";`
  - `pub struct Section { pub id: ModuleID, pub title: &'static str, pub summary: &'static str, pub available: bool, pub on: bool, pub stored_on: Option<bool>, pub specs: Vec<SettingSpec>, pub previews: Vec<PreviewRef> }`, with `pub struct PreviewRef { pub id: &'static str, pub title: &'static str, pub when: &'static str }`.
  - `Desktop::sections(&self, modules: &ModuleSettings) -> Vec<Section>`: in `settings_order`, using `settings_on(Platform::Desktop)` and `previews_on(Platform::Desktop)`.
  - `pub enum Change { Size(CatSize), Theme(CatTheme), ShowPopups(bool), Module { id: ModuleID, on: bool }, Spec { module: ModuleID, name: &'static str, value: SettingValue }, ClearLocation { module: ModuleID }, Visible(bool), Paused(bool), IsoKeyboard, OnboardingDone }`. Task 7 adds `HideShortcut(Option<Shortcut>)`.
  - `pub struct Effects { pub config: bool, pub theme: bool, pub popups: bool, pub size: bool, pub bedtime: bool, pub layout: bool, pub visible: Option<bool>, pub save_prefs: bool, pub save_settings: bool, pub senses: bool }`. Task 7 adds `pub shortcut: bool`.
  - `pub fn apply(desktop: &Desktop, prefs: &mut AppPrefs, modules: &mut ModuleSettings, change: &Change) -> Effects`.
- **Produces, in `prefs.rs`:**
  - `#[serde(rename = "catav.isoKeyboard")] pub iso_keyboard: bool` (default false; map G13);
  - `AppPrefs::to_json_over(&self, existing: &str) -> String`: writes known keys over the file's map, so unknown keys are kept (map G14, the phase 4a ruling's carry).
- **Petting** has no purr options on `Platform::Desktop` until a sound exists (map G5; spec: the purr sound is "Later").
- **Produces, in the desktop:**
  - `Store::save_settings(&self, desktop: &Desktop, s: &ModuleSettings) -> io::Result<()>` (map G1);
  - `Cat::apply(&mut self, change: Change, now: Instant)`. It runs `form::apply`, then acts on the `Effects`:
    - `config` → `brain_config` + `set_config`;
    - `theme` → `set_theme` (map G20);
    - `popups` → `set_show_popups`;
    - `size` → `set_size`, which generalizes `relayout` (map G17);
    - `bedtime` → recompute now (map G23);
    - `layout` → `set_physical_layout`;
    - `visible` → `set_visible`;
    - `senses` → tick the senses;
    - then saves and updates the tray.

  TogglePause and Show Cat move onto it.

- [ ] **Step 1: Write the failing tests:**
  - `unknown_prefs_keys_survive_a_save` (Review Focus 3): `{"catav.future":1,"catav.size":"small"}` → change the size → the saved JSON still has `"catav.future":1`.
  - `a_bad_value_falls_back` (Review Focus 3): `"catav.size":42` loads as the desktop default `large`, and a module option with the wrong type loads as its default.
  - `an_unavailable_module_keeps_its_stored_switch` (Review Focus 3): `catav.music.on=true` on the desktop gives a `Section` with `available == false`, `on == false` and `stored_on == Some(true)`, and saving keeps it.
  - `every_change_has_its_effects`: one assertion per `Change` variant on the returned `Effects`. For example, `Spec` on Sleep's `bedtimeStart` sets `bedtime` and `save_settings`, and `Size` sets `size` and `save_prefs`.
  - `petting_has_no_purr_on_the_desktop`.
  - `sections_follow_the_catalog_order`.
  - `settings_round_trip_through_the_file`: the desktop store saves `settings.json` and loads the same `ModuleSettings`.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.** Swap the desktop's prefs save to `to_json_over`.
- [ ] **Step 4: Run** `make test` (Mac unchanged), the Docker suite and the Windows cross-build. Expected: PASS.
- [ ] **Step 5: Commit:** "shell: a Settings model with one apply path; the desktop saves its settings".

### Task 3: The Settings window — General, Cat, Behavior, Privacy

**Files:**
- Create:
  - `rust/catav-desktop/src/ui/settings/{mod.rs, general.rs, cat.rs, behavior.rs, privacy.rs, about.rs}`;
  - `rust/catav-desktop/src/ui/pane.rs`;
  - `rust/catav-desktop/tests/ui_settings.rs`, plus golden PNGs.
- Modify:
  - `rust/catav-desktop/src/{app.rs, ui/mod.rs}`, `rust/catav-desktop/Cargo.toml` (dev: `egui_kittest`).

**Interfaces:**
- **Consumes:**
  - Task 1's `View`, `Model` and `Action`;
  - Task 2's `Desktop::sections`, `Change`, `apply`, `UNAVAILABLE`;
  - `PreviewDriver`, `DemoTyper`, `CatDriver` (map §1.2).
- **Produces, in `senses/time.rs`:** `TimeSense::zone(&self) -> Option<&str>` on both OS structs, the IANA id the time sense already resolves (map G22).
- **Produces, in `ui/pane.rs`:** `pub struct CatPane`, a cat drawn into a rectangle of a window. It wraps a `CatDriver` over `Source::Preview` (a ▶ behaviour preview) or a demo typer ("hello there", as the Mac's Cat tab).
  - `step(now) -> Option<Rect>` returns the damage in window pixels.
  - Its pixels go into the frame by `raster::blit`, not through an egui texture.
  - `Windows::due()` includes the pane's next frame while it plays, and only then.
- **Tab contents** follow map §1.1–§1.2 in the Mac's order, with desktop wording:
  - **General:**
    - Size (segmented);
    - "Show typed characters above keys";
    - a footer: "Hold Alt and drag the cat to move it";
    - the hide shortcut and "Open at login" rows come in Task 7.
  - **Cat:** the live demo pane, Fur, Eyes and Keyboard swatches, and Accessory tiles. Each tile's portrait is drawn once per open: seed 42, 0.6 s at 30 fps, crop (56, 12, 88, 88) (map G8).
  - **Behavior:** one section per `Section`.
    - The ▶/■ preview and the switch; options only while on, shown per `shows`.
    - Controls by `SettingKind`:
      - Toggle → checkbox;
      - Choice → combo, plus "Custom (%g)" when the stored value isn't listed;
      - Slider → slider;
      - TimeOfDay → hour and minute;
      - Location → the estimate "Estimated from your time zone (City)" from `TimeSense::zone()` (map G22), and a Clear button. "Use My Location" is Mac-only.
    - Unavailable sections are greyed out with `UNAVAILABLE` and the switch disabled.
  - **Privacy:**
    - "Your typing stays on this computer…";
    - keyboard access: the `KeyboardAccess` state, and on Linux the udev rule text from the README;
    - password fields: the `Detection` state and the best-effort wording;
    - "Reset Statistics…" with a confirm step.
- Every control returns an `Action::Change(Change)`, or `Action::ResetStats`, which the app applies through `Cat::apply`.

- [ ] **Step 1: Write the failing tests** (`egui_kittest`, driven by labels):
  - `toggling_a_module_saves_it`;
  - `a_choice_writes_its_value`;
  - `an_option_shows_only_when_its_condition_holds`: Sleep's bedtime times appear only with Bedtime on;
  - `unavailable_sections_are_disabled`;
  - `size_change_resizes_the_cat`;
  - `reset_stats_asks_first`;
  - `closed_settings_stop_repainting` (Review Focus 5): open Settings, start a preview, close the window, and `Windows::due()` is `None` with no pane alive;
  - `a_preview_redraws_only_its_rect` (Review Focus 5): with the form unchanged and a preview frame due, the presented damage equals the pane's rectangle;
  - golden PNGs of each tab at 1× in light and dark, with a fixed `Model`.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement** the tabs and `CatPane`.
  - The previews' CPU cuts (spike §8) are required: redraw and present only the pane's damage, and blit pixels directly.
  - Measure in Docker in one session, at 1× and 2× and recorded: CPU with a preview playing, with Settings open and idle, and with the cat typing.
  - Expected: a playing preview ≤ 2× the cat's own typing CPU at the same scale, and Settings open and idle ≈ the cat's idle.
- [ ] **Step 4: Run** the tests, `make test`, the Docker suite and smoke (screenshots of every tab into the artifact), the Windows cross-build plus Wine, and `cargo deny`. Record the sizes.
- [ ] **Step 5: Commit:** "desktop: the Settings window — general, cat, behavior and privacy, generated from the catalog".

### Task 4: The stats popover and the tray

**Files:**
- Create:
  - `rust/catav-desktop/src/ui/stats.rs`;
  - `rust/catav-desktop/tests/ui_stats.rs`, plus golden PNGs.
- Modify:
  - `rust/catav-shell/src/stats.rs`, `rust/catav-shell/tests/stats_text.rs`;
  - `rust/catav-desktop/src/{tray.rs, app.rs}`.

**Interfaces:**
- **Produces, in `catav_shell::stats` (map G6, G7):**
  - `pub struct Bar { pub label: &'static str, pub keys: i64, pub today: bool }`;
  - `Report::bars(&self) -> [Bar; 7]`, oldest first, with keys floored at 0;
  - `pub fn weekday_short(day: &str) -> Option<&'static str>` ("2026-12-04" → "Fri");
  - `pub fn format_count(n: i64) -> String` (8020 → "8,020");
  - `pub fn format_wpm(wpm: Option<f64>) -> String` (None, or ≤ 0 → "—", else rounded);
  - `pub fn recap_line(r: &WeeklyRecap) -> String` ("N keys · +x% · N wpm", as the Mac's `RecapCard`).
- **The stats view** mirrors map §2's MenuBarView:
  - a header with the status line or "Hidden", and a Show Cat switch;
  - notices: keyboard access, and "Not looking — a password field has focus" while gated;
  - tiles: Keys Today, WPM ("avg N"), Day Streak;
  - "This Week" bars, with today in gold (#E0A800 light / #E9D85A dark) and the others in the text colour at 22 % / 28 %, plus a hover label "Tue · 1,234 keys";
  - the recap card on Mondays;
  - rows: Pause Typing Along, Nap Now (only while Sleep is on), Settings…, Quit Catav.
  - The figures refresh every 2 s while open.
- **Tray:**
  - A left click on the tray icon opens the stats window next to the icon, clamped to the work area. tray-icon gives the icon's rectangle on Windows; ksni's activate gives (x, y) on Linux.
  - The menu (right click) gains **Statistics…**, **Settings…** and **Nap Now** (`TrayCommand::{OpenStats, OpenSettings, NapNow}`).
  - Nap Now sends `NapRequested` (map §2).
  - The stats window closes when it loses focus, as a popover does.

- [ ] **Step 1: Write the failing tests:**
  - the formatter tests above, with exact strings;
  - `bars_mark_today_and_floor_negatives`;
  - `nap_now_only_with_sleep_on`;
  - `left_click_opens_stats`, through the tray's pure `command_for`;
  - `stats_popover_closes_on_focus_loss`;
  - golden PNGs of the stats window with a fixed `Report`, light and dark.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the tests, `make test`, Docker plus smoke (a stats screenshot) and the Windows cross-build plus Wine.
- [ ] **Step 5: Commit:** "desktop: the stats popover and the tray's Statistics, Settings and Nap Now".

### Task 5: Battery and headphones

**Files:**
- Create:
  - `rust/catav-desktop/src/senses/{battery.rs, headphones.rs}`;
  - `rust/catav-desktop/tests/senses_power_audio.rs`.
- Modify:
  - `rust/catav-shell/src/senses.rs`, `rust/catav-shell/tests/headphones_rule.rs`;
  - `rust/catav-desktop/src/{senses/mod.rs, app.rs}`.

**Interfaces:**
- **Produces, in `catav_shell::senses` (map G9):**
  - `pub enum Transport { BuiltIn, Bluetooth, Usb, Other }`;
  - `pub fn is_headphones(transport: Transport, data_source_is_headphones: bool, name: &str) -> bool`. It ports `MacShell/Senses/HeadphonesDetection.swift:4-26`, with the worn words `headset, headphone, earphone, earbud, airpods`.
- **Battery:**
  - Windows: `GetSystemPowerStatus`.
  - Linux: `/sys/class/power_supply/BAT*/{capacity,status}` (`status == "Charging" || "Full"` counts as on AC).
  - No battery → `BatteryReading { level: None, charging: false }`.
  - It goes through `catav_shell::senses::battery_sense()` in a `SenseLoop` that the desktop's `Senses` now owns (map G10). The loop ticks with `(&modules, cat_on_screen)` on the half-second tick and after every `Cat::apply` with `effects.senses`.
- **Headphones** send `HeadphonesChanged { on }` at start and on each change, not gated by the switch, as on the Mac (map §4).
  - **Windows:** a sensor thread (COM MTA) reads the default render endpoint's `PKEY_AudioEndpoint_FormFactor` every 2 s. Headphones (3) or Headset (5) → on. Bluetooth or USB endpoints also go through `is_headphones` with the endpoint's friendly name.
  - **Linux:** a `pactl subscribe` child process. On each `sink`/`server` event, it re-reads `pactl --format=json list sinks` and the default sink. The active port's type `headphones`, a Bluetooth `device.form_factor` of headphone/headset, or `is_headphones` on a USB sink's description → on.
  - If `pactl` is missing, the headphones module is unavailable for the run: `Desktop::with_availability` at start, so Settings shows "Not available on this system".
- Readings carry no names out of the sensor: only `bool` and `Option<f64>`.

- [ ] **Step 1: Write the failing tests:**
  - `headphones_rule_matches_the_mac`: each branch of the Swift rule, with names;
  - `battery_reads_sysfs`: a temp dir with `BAT0/capacity = 57` and `status = Discharging` gives `level == Some(0.57)` and `charging == false`;
  - `no_battery_reads_none`;
  - `pactl_json_finds_headphones`: fixtures of `pactl --format=json list sinks` for a jack port, a Bluetooth headset, USB "Headset" and HDMI;
  - `headphones_send_only_changes`;
  - `missing_pactl_makes_headphones_unavailable`.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Linux: run against a real `pactl` in Docker if PulseAudio or PipeWire can be started there; else the fixtures.
  - Windows: unit tests of the form-factor mapping, cross-built and run under Wine.
- [ ] **Step 4: Run** the tests, `make test`, Docker plus smoke and the Windows cross-build plus Wine. Check that idle wake-ups are unchanged: the sensor threads block or sleep 2 s, and the SenseLoop rides the existing tick.
- [ ] **Step 5: Commit:** "desktop: battery and headphones senses".

### Task 6: Keycap labels in the active layout, and a remembered ISO keyboard

**Files:**
- Modify:
  - `rust/catav-desktop/src/keys/{table.rs, windows.rs, linux.rs, mod.rs}`;
  - `rust/catav-desktop/src/{app.rs, secure/mod.rs}`;
  - `rust/catav-desktop/tests/labels.rs` (new).

**Interfaces:**
- **Produces, in `keys/table.rs` (map G11):**
  - `pub fn to_scancode(code: KeyCode, layout: PhysicalLayout) -> Option<(u16, bool /*E0*/)>`;
  - `pub fn to_evdev(code: KeyCode, layout: PhysicalLayout) -> Option<u16>`.

  Both are the inverse of `from_scancode` and `from_evdev` over the same `ROWS`.
- **Produces, in `keys/mod.rs` (map G12):** `pub trait LabelSource { fn label(&mut self, code: KeyCode, layout: PhysicalLayout) -> Option<String>; fn changed(&mut self) -> bool; }`.
  - **Windows:** the foreground window's HKL. The label is `MapVirtualKeyExW(VSC_TO_VK_EX)` + `ToUnicodeEx` with an empty key state and flag 0x4. `changed` is true when the foreground HKL differs from the last one, checked on the 2 s tick.
  - **Linux:** a separate xkb `State` (not the reader's live one), level 0 of the active group, from the X keymap. `changed` is true on an XKB `StateNotify` group change or a `NewKeyboardNotify`/`MapNotify`. This follows GNOME and KDE layout switches, which is the phase 4a handoff's carry.
- **Labels** = `catav_shell::labels::labels_for(&geometry, |code| source.label(code, layout))` → `CatDriver::set_labels`.
  - They are applied at start, on `changed()`, and on an ISO switch.
  - They also go to every `CatPane`, so previews show the person's layout.
  - No label is ever computed while the gate is shut. Labels use no key state, so there is no text leak.
- **ISO is remembered:** learning ISO sets `prefs.iso_keyboard` through `Cat::apply(Change::IsoKeyboard)`, and `Cat::new` starts in `PcIso` when it's set (map G13).

- [ ] **Step 1: Write the failing tests:**
  - `scancodes_round_trip`: for every `ROWS` entry and both layouts, `from_scancode(to_scancode(c)) == c`; the same for evdev;
  - `labels_follow_the_layout`: a fake `LabelSource` returning German letters puts "Z" on the key at the US "Y" position (KeyCode Y) and "Ö" on `SEMICOLON`;
  - `a_layout_change_relabels`;
  - `iso_is_remembered`: learn ISO, save the prefs, a new `Cat` starts in `PcIso`;
  - `no_labels_while_gated`.
  - Linux in Docker: `xkb_group_switch_changes_labels` against Xvfb with `setxkbmap us,de` and `xdotool key` group switching, if feasible; else a fake.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the tests, `make test`, Docker plus smoke (a screenshot with `setxkbmap de`) and the Windows cross-build plus Wine.
- [ ] **Step 5: Commit:** "desktop: keycap labels follow the active layout; the ISO keyboard is remembered".

### Task 7: The hide shortcut and launch at login

**Files:**
- Create:
  - `rust/catav-shell/src/shortcut.rs`, `rust/catav-shell/tests/shortcut.rs`;
  - `rust/catav-desktop/src/{hotkey.rs, autostart.rs}`;
  - `rust/catav-desktop/tests/{hotkey.rs, autostart.rs}`.
- Modify:
  - `rust/catav-shell/src/{prefs.rs, form.rs}`;
  - `rust/catav-desktop/src/{flow.rs, app.rs, ui/settings/general.rs}`.

**Interfaces:**
- **Produces, in `catav_shell::shortcut` (map G15):**
  - `pub struct Shortcut { pub modifiers: ModifierSet, pub code: KeyCode }`. `modifiers` uses `CONTROL`, `OPTION` (Alt), `COMMAND` (Win/Super) and `SHIFT` only.
  - `Shortcut::DEFAULT` = Ctrl+Alt+Win/Super + `KeyCode::C`, the Mac's ⌃⌥⌘C.
  - `matches(&self, held: ModifierSet, code: KeyCode) -> bool`, with exact modifiers and Caps Lock ignored.
  - `pub enum Os { Windows, Linux }` and `label(&self, os: Os) -> String`: "Ctrl+Alt+Win+C" or "Ctrl+Alt+Super+C".
  - `is_valid(&self) -> bool`: at least one of Ctrl, Alt or Win, and a non-modifier key.
- **In prefs:** `#[serde(rename = "catav.hideShortcut")] pub hide_shortcut: Option<Shortcut>`. Missing → `DEFAULT`; `null` → none.
- **In `form`:** `Change::HideShortcut(Option<Shortcut>)` sets `prefs.hide_shortcut` and returns `Effects { shortcut: true, save_prefs: true, .. }` (the new `Effects.shortcut` field). The desktop re-registers on `effects.shortcut`.
- **Matching:**
  - **Windows:** `RegisterHotKey` on a message-only window, with the VK of the physical key in the current layout (`to_scancode` → `MapVirtualKeyExW`). It is re-registered on a layout change and on a shortcut change. `WM_HOTKEY` → `UserEvent::Hotkey`.
  - **Linux:** `KeyFlow` checks each key-down's code and held modifiers **before** the gate, so it works in a password field and at the lock screen. It only toggles visibility. The keys themselves continue through the gate unchanged.
  - On both, a match calls `Cat::apply(Change::Visible(!visible))`.
- **The recorder** (General tab):
  - "Show or hide the cat: [Ctrl+Alt+Win+C] [Record] [Clear]".
  - While recording, the next valid chord from the cat's key stream (physical codes) is taken. Esc cancels. An invalid chord shows "Use Ctrl, Alt or Win with a key".
  - While recording, the hotkey is unregistered.
- **Produces, in `autostart.rs` (map G16):** `pub fn is_enabled() -> bool`, `pub fn set(on: bool) -> io::Result<()>`.
  - **Windows:** the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `Catav` = `"<current_exe>"` (quoted).
  - **Linux:** `$XDG_CONFIG_HOME/autostart/catav.desktop` (or `~/.config/autostart/`), with `Exec=<current_exe>` quoted per the Desktop Entry spec, `X-GNOME-Autostart-enabled=true` and `Name=Catav`.
  - Settings reads `is_enabled()` each time General opens. "Open at login" is a checkbox, and an error shows next to it.

- [ ] **Step 1: Write the failing tests:**
  - `default_shortcut_is_ctrl_alt_win_c`;
  - `matches_needs_exact_modifiers`: Ctrl+Alt+Win+Shift+C doesn't match; Caps Lock on does;
  - `shortcut_round_trips_in_prefs`: missing, `null`, a value;
  - `the_hide_shortcut_works_behind_the_gate` (Review Focus 4): with a password field focused, and again while locked, the chord toggles visibility, while the stats, brain and pop-ups receive nothing (the same assertions as phase 4a's `password_focus_drops_keys_and_covers_eyes`);
  - `recording_takes_the_next_valid_chord`;
  - `escape_cancels_recording`;
  - `autostart_desktop_entry`: a temp `XDG_CONFIG_HOME`, `set(true)` writes the exact file, `is_enabled` reads it, and `set(false)` removes it;
  - `autostart_exec_quotes_spaces`;
  - Windows (under Wine): `autostart_run_value` round-trips in the registry.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the tests, `make test`, Docker plus smoke and the Windows cross-build plus Wine.
- [ ] **Step 5: Commit:** "desktop: the hide shortcut and launch at login".

### Task 8: The first-run window

**Files:**
- Create:
  - `rust/catav-desktop/src/ui/welcome.rs`;
  - `rust/catav-desktop/tests/ui_welcome.rs`, plus golden PNGs.
- Modify: `rust/catav-desktop/src/app.rs`, `README.md`.

**Interfaces:**
- **Consumes:** Task 1's host, Task 3's `CatPane`, Task 2's `Change::{Size, OnboardingDone}`, and `KeyboardAccess`.
- **Shown** at start when `!prefs.onboarding_done`, and not in probe mode. `OnboardingDone` is set only by the last step's **Start**, so closing the window early shows it again next launch (map §3, G19).
- **Steps,** with dots and Back/Continue:
  1. **Hello:** "Meet your desk cat" and the Mac's sentence, with a `CatPane` waving (`ActivityRequested { wave }`).
  2. **Keys:** "Let the cat see your keys", with the three promises: keys only move the paws; nothing typed is saved or sent; password fields cover its eyes. Then by OS:
     - Linux: the live `KeyboardAccess` state and the three udev commands from the README, as selectable monospace text. A **Copy** button appears only if egui-winit's `clipboard` feature costs ≤ 0.3 MB on Linux x86-64 (measure and record); otherwise "See the README's Keyboard access section".
     - Windows: "Windows may warn that Catav is from an unknown publisher (SmartScreen): choose More info → Run anyway."
     - Both: "Password fields are detected on a best-effort basis, so typed letters don't pop up by default."
  3. **Size:** "Pick a size", the pane typing "hi", and the Size control.
  4. **Tips:** "Hold Alt and drag the cat to move it", "Stroke its head", and "The tray icon has stats, naps and Settings". On Linux it adds: "No tray? Launch Catav again to open Settings."

- [ ] **Step 1: Write the failing tests:**
  - `first_run_shows_until_start`: closing early keeps it; Start sets `onboarding_done` and saves;
  - `keys_step_follows_access_state`;
  - `size_step_writes_size`;
  - golden PNGs of each step for Linux and Windows, light and dark.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement,** and update the README's preview section with Settings, stats, the shortcut, launch at login and the first-run window.
- [ ] **Step 4: Run** the tests, `make test`, Docker plus smoke (the first run on an empty config dir) and the Windows cross-build plus Wine. Record the sizes.
- [ ] **Step 5: Commit:** "desktop: the first-run window".

### Task 9: Design pass, CI artifacts and the handoff

**Files:**
- Modify:
  - `rust/catav-desktop/src/ui/**`, and the golden PNGs re-recorded;
  - `.github/workflows/ci.yml`;
  - `docs/superpowers/notes/2026-12-04-desktop-cpu.md`.
- Create: `docs/superpowers/notes/2026-12-04-phase4b-handoff.md`.

- [ ] **Step 1: The design pass.** Review every golden PNG against the Mac's Settings, popover and onboarding, at 1× and 2×, in light and dark. Check:
  - spacing on an 8-pt grid;
  - one type scale;
  - aligned columns;
  - no clipped or overflowing text at 1×;
  - focus rings visible;
  - contrast ≥ 4.5:1 for body text;
  - the gold bar's contrast in both themes.

  Fix what falls short, re-record the PNGs and list the changes.
- [ ] **Step 2: CI.** The Linux smoke job uploads the Settings, stats and first-run screenshots. `raster_matches_golden` and the UI golden tests run on all three OSes.
- [ ] **Step 3: Run** `make test`, the Docker suite and smoke, the Windows cross-build plus Wine, `make ca-parity SIZES="140 240"` and `cargo deny check`. Record the final sizes and the CPU figures: Settings closed, open and idle, preview playing, typing.
- [ ] **Step 4: Write the handoff:**
  - the end state, and what ran where;
  - sizes against 10 / 8 MB;
  - CPU;
  - the Windows try checklist additions:
    - Settings focus from the tray;
    - DPI across monitors;
    - the hotkey;
    - the Run key;
    - headphones on real endpoints;
    - the layout-switch labels;
  - the Linux desktops to try (focus via the activation token on GNOME and KDE; the portal's dark mode);
  - carries into phase 5 (packages, the Mac DMG's third-party notices, the purr sound, AccessKit if wanted);
  - every ruling and deferred minor.
- [ ] **Step 5: Commit:** "desktop: design pass, UI screenshots in CI, phase 4b handoff".

---

## Rulings made while planning

- **Ruling:** Settings uses egui with the app's own CPU raster into softbuffer, not GL. The reason: GL loads a driver into the always-running cat for good (+27 MB anonymous, +61 MB file-backed memory and +9 threads under llvmpipe), and leaves machines without usable GL with no Settings at all. The CPU path draws the same pixels within 1/255 (spike §1). **Cost if wrong:** previews cost more CPU on slow machines. The GL backend is a ~205-line module behind the same interface (+0.15 MB).
- **Ruling:** the Linux x86-64 budget becomes 10 MB and Windows stays at 8 MB. This follows the user's "raise budget", with the spike's measured 8.98 MB plus the real form (expected about 9.3 MB). **Cost if wrong:** a later feature needs a further raise.
- **Ruling:** no AccessKit (screen readers) in 4b. It costs +0.75 MB on Linux x86-64 even with a patch to egui-winit (+1.21 MB stock), plus duplicate crates. The cat is a visual companion, and the Settings controls are standard. **Cost if wrong:** screen-reader users can't read Settings until it's added. Flagged to the user at plan review.
- **Ruling:** keys typed into Catav's own windows reach the cat like any typing, as on the Mac, whose event tap is global too. **Cost if wrong:** the stats count a few Settings keystrokes.
- **Ruling:** the hide shortcut defaults to Ctrl+Alt+Win/Super+C, the Mac's ⌃⌥⌘C with ⌘ as Win. Ctrl+Alt alone is AltGr on many layouts (Polish Ctrl+Alt+C types "ć"). **Cost if wrong:** a clash with a desktop's own binding; the person can record another.
- **Ruling:** the stats window opens on a left click of the tray icon, as the Mac's menu-bar popover does, and the right-click menu keeps the actions. Phase 4a's Linux left click (Show) moves into the popover's Show Cat switch. **Cost if wrong:** one more click to show a hidden cat on Linux.
- **Ruling:** headphones on Windows poll the default endpoint every 2 s on a sensor thread instead of implementing `IMMNotificationClient`. Linux uses `pactl subscribe`. It's simpler, and the cost is one cheap read every 2 s. **Cost if wrong:** up to 2 s of lag when headphones are plugged in.
- **Ruling:** Petting's purr options are hidden on the desktop until a sound exists (spec: the purr is "Later"). **Cost if wrong:** none; they return with the sound.
