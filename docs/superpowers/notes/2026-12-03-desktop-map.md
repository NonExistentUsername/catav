# Phase 4 map: what `catav-desktop` reuses, what is missing, what to watch

Written 2026-12-03 (branch `main`, after phase 3b) for the phase 4 planner. Read-only survey: every
claim is cited `path:line` (paths relative to `rust/` unless they start with `Catav/`, `MacShell/`,
`docs/`, `.github/`). "not found" means a grep found nothing. Items marked (unverified) come from
general platform knowledge, not from this repo. One check was run: `CatSession`, `Renderer`,
`Cache`, `PreviewPlayer`, `StatsBook`, `MacFonts` are all `Send`, and `DisplayList` and `MacFonts`
are `Sync` (a throwaway crate in `/tmp`, `cargo check --offline`), so a render thread is possible.

## 1. What the desktop app reuses as is

The whole live loop already exists in Rust with no Mac type in it. `catav-snap`'s `SnapView`
(`catav-snap/src/snap.rs:140-250`) is a working headless example of session + renderer + raster.

### 1.1 A live cat on screen (no Core Animation)

| Piece | API (file:line) | Notes |
|---|---|---|
| Catalog | `BehaviorCatalog::standard() -> Arc<BehaviorCatalog>` (`catav-core/src/behavior/standard_catalog.rs:35`) | Rebuilt on each call; the FFI calls it per query. Build once. |
| Session | `CatSession::new(geometry: KeyboardGeometry, config: BrainConfig, seed: Option<u64>, catalog: Arc<BehaviorCatalog>)` (`catav-core/src/session.rs:96`) | No I/O, no threads. Clock starts at 0. `None` seed means 42 (not random): the desktop must pick a random seed, as `CatView` does (`MacShell/View/CatView.swift`, `UInt64.random`). |
| Clock + inputs | `set_now(t)` :139, `step_to(t) -> CatFrame` :299, `handle(KeyEvent)` :182, `receive(&dyn Stimulus)` :175, `pointer(Option<Point>)` :219 (canvas units, y down), `set_bedtime(bool)` :228, `set_paused(bool)` :237, `skip(secs)` :273, `advance(by, fps)` :256 (tests only) | Live contract (`catav-ffi/src/cat.rs:1-10`, `:251-290`): `set_now(now)`, then `pointer`, then one `step_to(now)`, then `Renderer::apply` with nothing in between. A step caps `dt` at 0.1 s (`session.rs` `step`). |
| Flags | `session.show_popups` (pub field, :79), `cat_mut().set_reduce_motion` (`catav-core/src/cat.rs:56`), `set_anticipating_grab` (:64), `cat_mut().brain.set_config(BrainConfig)`, `cat_mut().set_geometry(g)` | Geometry has two owners: set `Renderer::set_geometry` too (`renderer.rs:87`; phase 2 carry). |
| Per-frame read-outs | `session.frame_rate() -> FrameRatePreference {minimum, maximum, preferred}` (`session.rs:151`, `behavior/modes/strategies.rs:170-188`), `session.status_text() -> &'static str` :161, `frame.output.purring` (`CatFrame.output`, `catav-core/src/cat.rs:15-20`), `session.cat().brain.mode().name()` | Rates: SLEEPING 8/12/10, CALM 20/60/30, ACTIVE 30/60/60 (`strategies.rs:185-187`). |
| Renderer | `Renderer::new(theme: CatTheme, geometry, &BehaviorCatalog)` (`catav-draw/src/renderer.rs:58`), `layout(bounds: Rect, scale)` :77, `apply(&CatFrame, &CatSession, RenderOptions)` :117, `set_theme` :81, `set_geometry` :87, `set_labels(BTreeMap<KeyCode,String>)` :98 (exists now; the phase 2 note saying it does not is stale), `clear_popups()` :135, `set_fonts(Arc<dyn Fonts + Send + Sync>)` :140, `display_list() -> &DisplayList` :144 | Call `apply` exactly once per displayed step, right after it (`renderer.rs:100-116`). |
| On-screen options for tiny-skia | `RenderOptions { on_screen: true, text: true, core_animation: false }` (`renderer.rs:21-43`; the bench's `APP` const, `benches/render.rs:99-103`) | `on_screen: true` gives the shadowPath shadows, arms ordered by zPosition, pop-ups, Zzz, key-release fades. `core_animation: false` makes the renderer pose the Zzz every frame instead of handing it to Core Animation. These are the "per-frame tracks": `PopupTrack` (`animations.rs:232`, `advance` :254, `nodes(text)` :339), `ZzzTrack` (:527, `advance` :556, `nodes` :587; `animated_nodes` :598 is the CA form), `ReleaseFades` (:624). The `Renderer` owns and advances them; the shell does nothing. |
| Raster | `raster::render(list: &DisplayList, target: &mut Pixmap, base: Transform, fonts: &dyn Fonts, cache: &mut Cache)` (`catav-draw/src/raster/mod.rs:73`); `Cache::new()` (`raster/cache.rs:57`) | **It does not clear `target`**: the bench does `target.fill(Color::TRANSPARENT)` first (`benches/render.rs:304`). Output is premultiplied RGBA8. Keep one `Cache` per view (`cache.rs:36-39`); two views sharing one thrash each other's bitmaps. |
| Canvas to pixels | Canvas is 200 x 172 (`CatLayout::standard().canvas`, `layout.rs:57`). `Snapshot::new(size)` and `base()` (`catav-snap/src/snap.rs:70-91`): pixmap `Int(w*scale) x Int(h*scale)`, `base = Transform::from_row(s,0,0,s,0,-frac(h*scale))`, `s = scale*w/200`. | Copy this arithmetic, not a new one: parity and the cache were tuned on it. `snap.rs` hard-codes `SCALE = 2.0`; the desktop needs fractional DPI (125 %, 150 %). Sizes: Small/Medium/Large = 140/180/240 pt, height `round(w*172/200)` (`Catav/App/AppSettings.swift:6-16`). |
| Fonts | `trait Fonts { glyph_paths(&TextRun) -> Vec<Path>; line_width(&TextRun) -> f32 }` (`raster/mod.rs:62-70`), `NoText` (`fonts.rs:250`) | Without fonts pop-up bubbles are square (`animations.rs` test comment `tests/animations.rs:775`). See 3.3. |
| Hit test | `CatLayout::standard().is_over_cat(p)`; `head_hit_rect` (66,26,68,64), `back_hit_rect` (62,86,76,28) (`layout.rs:46-47,81-82,157`) | Source for the Wayland input region (spec: head and back only). Both pub. |

Window fit: a live view is `width x width*172/200` points; `Renderer::layout(bounds, scale)` takes the
width (labels fade on small views), the raster base transform does the placement.

### 1.2 Previews

| Piece | API | Notes |
|---|---|---|
| Player | `PreviewPlayer::new(preview: BehaviorPreview, module: ModuleID, options: ModuleSettings, geometry, catalog) -> PreviewPlayer` (`catav-core/src/behavior/preview_player.rs:38`); `skip() -> Option<CatFrame>` :141, `step(dt) -> CatFrame` :146, `set_options(ModuleSettings)` :134, `is_done()` :115, `session()/session_mut()` :95-101, `set_reduce_motion` :129 | Fixed seed 7 (:36). Its `session` is what `Renderer::apply` takes. |
| Finding a preview | `catalog.modules().iter().find(\|m\| m.id().name()==id)`, then `module.previews().into_iter().find(\|p\| p.id==..)` (`catav-ffi/src/preview.rs:55-85`) | Catalog JSON lists `{id,title,when}` per preview (`catav-ffi/src/catalog.rs:53-72`). |
| Driving | Clock = shell's time since last step, clamped to `[0, 0.1]` (`preview.rs:33-40`); run `skip()` once and apply its frame (`preview.rs:96-110`) | Only in the FFI today: see 2. |

### 1.3 Settings, stats, placement, theme, keyboard

| Area | Reuse (file:line) | What a desktop shell must supply |
|---|---|---|
| Specs | `BehaviorModule::{id,title,summary,switchable,enabled_by_default,settings()->Vec<SettingSpec>,previews()}` (`behavior/module.rs:33-58`); `SettingSpec {module,name,storage_key,title,footnote,kind,default_value,shown_when,shown_when_equals}`, `SettingKind::{Toggle,Choice,Slider,TimeOfDay,Location}` (`behavior/module_settings.rs:73-110`); `BehaviorCatalog::settings_order()` (`behavior/standard_catalog.rs:66`) | egui generator over these types directly (no JSON needed). `ModuleSettings::{get,set,get_spec,set_spec,is_on,set_on,shows,entries}` (`module_settings.rs:195-306`) already gives the "shown when" rule. |
| Storage | `trait SettingsStorage { contains(&str)->bool; bool(&str)->bool; number(&str)->f64; set_bool; set_number; remove }` (`behavior/settings_storage.rs:7-14`); `MemoryStorage` :28. `ModuleSettingsStore::{load(&dyn SettingsStorage,&[Arc<dyn BehaviorModule>]), save(&ModuleSettings,&mut dyn SettingsStorage,..), migrate_legacy_keys, switch_key, option_key}` (`behavior/module_settings_store.rs:25-126`) | A desktop storage must read missing keys as `false`/`0`, coerce bool<->number like UserDefaults (copy `MemoryStorage`'s rules, `settings_storage.rs:44-70`), and keep `contains` honest (only values the person set are stored). Keys are `catav.<module>.on` / `catav.<module>.<key>`. Simplest: `MemoryStorage` loaded from and flushed to one JSON/TOML file. `migrate_legacy_keys` (:10 keys) is Mac 1.0 history: skip on desktop. |
| Stats | `StatsBook::{new, record_key(LocalDay, at, _bool), record_wpm, today, week, streak, recap, reset, to_json, from_json, all_days, FILE_VERSION=2}` (`catav-core/src/stats.rs:131-309`); `LocalDay {year,month,day}` (`stats.rs:11`); `TypingMetrics::{new, record(&KeyInput,t), wpm(t)->Option<f64>, in_zone, delete_spree}` (`behavior/typing_metrics.rs:8-101`) | Local day from the OS time zone (needs a time crate), file I/O, a lock. `record_key`'s third parameter is ignored (`stats.rs:158`, underscore). The cat has its own `TypingMetrics` inside the brain (`behavior/senses/keyboard_projection.rs:41`), the stats handle has a second one for the displayed WPM. |
| Placement | `Placement::{anchor(frame,visible,display_id)->CornerAnchor, frame(anchor,size,&BTreeMap<u32,Rect>,main_id)->Rect, clamp, target_frame(..)->Option<Rect>, default_frame(size,main_visible)}`, `MARGIN=16`, `CornerAnchor {display_id:u32,corner,offset:Vector}` (serde: `"displayID"`, offset as `[dx,dy]`), `FullScreen::is_full_screen(&[Rect],&Rect)` (`catav-core/src/placement.rs:10-177`) | **Frames are y-up (Mac)**: `BottomLeft` adds to `min_y` (`placement.rs:88-110`). Windows and X11 are y-down: convert at the edge. `display_id` is `u32`: Windows needs a stable id per monitor (hash of device name; HMONITOR changes across sessions) (unverified). Full-screen hiding is "later" in the spec, but the function exists. |
| Theme | `CatTheme {fur,eyes,accessory,keyboard,increase_contrast}` (Copy, serde camelCase, `catav-draw/src/theme.rs:284`), `CatTheme::INK` :319, `palette() -> CatPalette` :327 (fields `fur, patch_a, patch_b, iris, kb_body`, used by swatches, `ffi/catalog.rs:136-150`), `FurColor/EyeColor/Accessory/KeyboardFinish::{ALL, raw_value, from_raw_value, display_name}` (`theme.rs:19-185`) | `increase_contrast` and Reduce Motion come from the OS on the Mac (`Catav/App/AppModel.swift` `applyEnvironment`); Windows: `SPI_GETCLIENTAREAANIMATION` and high-contrast (unverified). |
| Keyboard | `KeyboardGeometry::make(PhysicalLayout::{Ansi,Iso,Jis})`, `.keys: Vec<KeyCap {code,rect,role,symbol}>`, `.cap(code)` with aliases, `.strip_target` (`catav-core/src/keyboard/keyboard_geometry.rs:19-113`); `USKeyLabels::labels()`, `DemoKeys::code(char)` | See 3.1: no PC layout yet. |
| Status text | `session.status_text()` (menu line), catalog `statusText` per mode (`ffi/catalog.rs:31-52`) | In the tray menu. |
| Frame rate | `FrameRatePreference` above | The Mac hands it to the display link; the desktop needs its own pacer (2). |

## 2. Platform-neutral logic that lives only in catav-ffi or the Mac side

All of this is plain Rust-able logic, tested only through the FFI or Swift today. Without extraction the
desktop copies it, and the Mac and desktop drift.

| # | Piece | Where today (file:line) | What it does | Extract to `catav-shell`? |
|---|---|---|---|---|
| 1 | **Live driver** | `catav-ffi/src/cat.rs:68-95` (`Driver::{Live,Preview}`), `:105-165` (`CatavCat::new/apply/set_width`), `:251-290` (`catav_step`), `:325-355` (`handle_key`), `:501-512` (`set_paused` + `clear_popups`), `:589-608` (`advance`) | One step = `set_now`, pointer, `step_to`, `Renderer::apply(LIVE)`, remember `FrameInfo`; pause = `session.set_paused` + `renderer.clear_popups()`; geometry set on both owners (`cat.rs:454-470`); width -> `Renderer::layout(Rect(0,0,w,w*172/200), 2.0)` (`:163-167`) | **Move** a `CatDriver` (session or preview + renderer + `FrameInfo`). **Stays in ffi**: `CatavCat`'s `LayerDiff`, op buffer, `#[repr(C)]` structs, C-pointer/NULL handling, `LIVE` options (Mac: `core_animation: true`, :35). The driver takes `RenderOptions` as a parameter. |
| 2 | **Input bounds** | `cat.rs:47-60` (`MAX_ADVANCE_STEPS` 10 000, `MAX_SECONDS` 1e9, `MAX_POINTER` 1e6, `MAX_WIDTH` 1e6, `time_ok`); `json.rs:183-196` (`MAX_NUMBER` 1e9, `bounded`) | Refuse non-finite or huge numbers so f32 op streams and brain integers cannot overflow | Move the constants and `time_ok`/`bounded` into the shell as `validate`; both crates call them. The desktop sees OS values, but a hand-edited settings file needs the same bounds. |
| 3 | **Preview driver** | `ffi/src/preview.rs:25-50` (`Preview {player,last}`, `step` clamps dt to [0,0.1]), `:55-110` (new, `start`, `set_options`, `is_done`) | Looks up module and preview by id, builds the player, runs the skip, moves the clock by the shell's delta | **Move** (`PreviewDriver`); the C functions stay. |
| 4 | **Settings load/validate** | `ffi/src/json.rs:132-181` (`set_entry`, `spec_value`: a key->value map checked against the catalog, wrong type or unknown key refuses the whole map), `ffi/src/settings.rs:59-100` (`Recorded` storage that records writes/removes; `catav_settings_load` = migrate + `ModuleSettingsStore::load`), `:112-130` (`save`), `:135-145` (`catav_is_bedtime`) | Untrusted map -> `ModuleSettings`; UserDefaults snapshot diffing | **Move** `settings_from_map(map, catalog)`. **Stays in ffi**: `Recorded` (it exists to hand UserDefaults a diff). Desktop adds `FileStorage: SettingsStorage`. |
| 5 | **Stats handle** | `ffi/src/stats.rs:25-35` (`CatavStats {book, metrics}`), `:44-65` (`local_day`, `book`: reject a day number beyond 1e9, years 1..9999), `:119-150` (`record_key`: ignore repeats and non-Down, `types_text` from characters), `:180-215` (`report`: today, week, streak, recap) | Counting is the core's; this is the glue | **Move** `StatsTracker` (+ `Report` struct). Desktop adds local-day source, file, lock. **Stays Mac-only**: the Gregorian re-key of 1.0.0 files (`MacShell/Stats/StatsStore.swift:130-185`, decided by `StatsBook::FILE_VERSION`), `Calendar`, `NSLock`. Atomic save (temp + rename) is `Data.write(.atomic)` on the Mac (`StatsStore.swift:~100`): write the same in the desktop. |
| 6 | **SenseLoop** | `MacShell/Senses/SenseLoop.swift:6-68` (`PolledSense {every, wanted, read, changed, stimulus, offReading}`) | Per sense: reads only while wanted, at once when it becomes wanted, every N ticks after, sends only on change; when no longer wanted, sends the off-reading once and forgets | **Rewrite in Rust** as `SenseLoop` + `trait Sensor` (the spec's design, spec §4 boundaries). The Mac keeps its Swift copy until it chooses to switch. |
| 7 | **What each sense wants and when it counts as changed** | `ffi/src/senses.rs:26-45` (`catav_senses_wanted`: backlight/video/battery/music from `KeyboardBacklightModule::wants_readings`, `VideoSense::wanted`, `settings.is_on(BatteryModule)`, `MusicModule`), `:52-67` (`should_report`), `Catav/Input/BatterySensor.swift:11-16` (`BatteryReading::changed`: whole-percent or charger change; **only in Swift**), cadence `Catav/App/AppModel.swift:176-197` (every 2/4/60/4 half-second ticks) | The sense table | Move to the shell: `Sense` declarations for idle, time, battery, headphones (first release), with `battery_changed` ported from Swift. |
| 8 | **App orchestration** | `Catav/App/AppModel.swift` `startTimers` (0.5 s poll, 2 s typing sample, 30 s save + environment), `pollActivity` (`ActivityReport`, `LocalTime`, `SecureInputChanged` on change, `ModifiersReported`, `tickSenses`), `sampleTyping` (WPM record every >= 5 s), `applyEnvironment` (`set_bedtime` from `SleepModule::is_bedtime(settings, minute)`, reduce motion, contrast), `observeSleep` (`MacSlept {duration}` on wake) | The cadence and rules of everything around the cat | **Move** as a `Housekeeping`/`Tick` plan (pure: given `now`, readings, settings, returns stimuli and "save now"). It is in `Catav/`, not MacShell, so it is easy to miss. |
| 9 | **Frame-rate policy and wake rule** | `MacShell/View/CatView.swift` `adjustFrameRate` (hand `min/max/preferred` to the link only on change), `handle` (a key while the link's max < 60 raises it to 30/60/60 at once so the first key after a nap does not wait) | Frame pacing | **Move** `FramePacer`: `target_fps(info)`, `on_key()` returning "run at 60 now", plus the pause rule below. Winit has no display link: the desktop schedules its own timer from `preferred`. |
| 10 | **Pause and flush rules** | `CatView.swift` `isPaused` didSet: `set_paused`, then flush the pop-up layers now (no frame comes while paused) and end the purr; leaving the window also ends the purr | Hidden / covered / screen asleep -> keys count as activity only, pop-ups and typed text dropped, purr ended | **Move**: `driver.set_paused(on)` returns "purr ended" so every shell can stop its sound. Rendering the cleared frame is the shell's call. |
| 11 | **Demo typing** | `CatView.swift` `runDemo` (text -> down/up pairs 0.07 s apart, 0.13..0.24 s between keys, 0.2 s for unmapped chars, loop pause 2.2 s, first pass at +0.8 s; each key also sends `ActivityReport(0,0)`) | Settings preview and the first-run window | **Move** `DemoTyper` (uses `DemoKeys`, `catav-core/src/keyboard/demo_keys.rs:11`). Randomness comes from the Swift RNG today; any seed is fine, it is not part of the traces. |
| 12 | **Local time + zone** | `MacShell/Senses/LocalTime+Make.swift:12-25` (`make(at:timeZone:region:)`), `:30-66` (`ZoneCoordinates`: parse `zone.tab`, `+DDMM+DDDMM` and `+DDMMSS..`), `catav-core/src/behavior/senses/calendar_fact.rs:116-124` (`Hemisphere::is_southern` already in core; MacShell has a duplicate list) | `LocalTime {month, day, seconds_into_day, southern, utc_offset, zone_latitude/longitude, daylight_saving}` (`behavior/senses/local_time.rs:9-24`) | **Move** the `zone.tab` parser and a `local_time(components, utc_offset, dst, tz_id, region)` builder. The table is `/usr/share/zoneinfo/zone.tab` (exists on Linux and macOS, **not on Windows**): bundle it with `include_str!` for desktop. |
| 13 | **Key-label policy** | `MacShell/Input/LayoutLabels.swift:26-45` (character keys -> translated text, uppercased if one char; fallback `USKeyLabels`; space -> ""; others -> fixed symbol; drop control chars < 0x20 and 0x7F) | Turns a "translate this key" callback into `BTreeMap<KeyCode,String>` for `Renderer::set_labels` | **Move** `labels_for(geometry, translate)`; Carbon/ToUnicodeEx/xkbcommon stay in each shell. |
| 14 | **Headphones decision** | `MacShell/Senses/HeadphonesDetection.swift:7-26` (transport enum + worn words `headset, headphone, earphone, earbud, airpods`) | "Is the output headphones" | Move the name-word rule and a neutral `Transport`; Windows/Linux supply their own device kind (unverified: Windows endpoint form factor, PipeWire/Pulse port type). Event-driven today (`HeadphonesChanged {on}`, `modules/headphones/headphones_changed.rs:7`), not in the SenseLoop: the desktop can poll it. |
| 15 | **App prefs** | `Catav/App/AppSettings.swift:19-57` (`size, displayID, anchor, hideInFullScreen, hideFromCapture, showKeyPopups, theme, mirroringPaused, catVisible, onboardingDone`, defaults at :45-56; `brainConfig` :59) | The non-module preferences; none is in Rust | **New** `AppPrefs` (serde) in the shell, with `catav.*` names and the same defaults. Desktop default for `showKeyPopups` is **false** (spec password-field ruling). |
| 16 | **Permission state machine** | `MacShell/Input/PermissionTracker.swift:1-29` (denied/granted/needsRelaunch) | Same idea fits "evdev not readable -> granted after relogin" | Optional move; small. |
| 17 | **Placement JSON layer** | `ffi/src/placement.rs` (request/reply JSON over `Placement`) | CoreGraphics-shaped adapter | Stays in ffi; desktop calls `Placement` directly. |

**Recommendation.** One new crate `rust/catav-shell` (deps: `catav-core`, `catav-draw`, `serde`,
`serde_json`; no OS crate, no threads). It takes rows 1-5, 6-8 (SenseLoop in Rust), 9-15. `catav-ffi`
becomes JSON/C marshalling over it and keeps Mac-only pieces (LayerDiff, `core_animation: true`,
Recorded, Gregorian re-key, Carbon labels). `catav-desktop` depends on `catav-shell` plus OS crates.
Order: extract with the FFI tests (`catav-ffi/tests/ffi_cat.rs`, `ffi_preview.rs`, `ffi_stats.rs`,
`ffi_settings.rs`) green before and after; those tests are the guard. The Mac's Swift SenseLoop,
`StatsStore` and `CatView` can keep their own copies until a later phase moves them (they are tested by
`MacShellTests`).

## 3. Gaps the desktop needs in core and draw

### 3.1 PC keyboard geometry

Today (`keyboard_geometry.rs`): `PhysicalLayout::{Ansi, Iso, Jis}` (:19-23), all with the Mac bottom row
`mac_bottom_row()` (:241-285: fn, ctrl, opt, cmd, space 5.0, cmd, opt, then arrows at x=11.5) and a
thin top strip standing in for Esc and F-keys (`strip_rect`, `STRIP_SLOTS` :577-597). Fixed size:
`WIDTH = 14.5`, 5 rows, `ROW_ORIGIN = 0.45` (:44-46); the art and `CatLayout` scale off these.

| Need | Today | Gap |
|---|---|---|
| New layouts | `make(layout)` matches 3 variants (:86-92) | Add PC ANSI and PC ISO (spec §4: ANSI/ISO). Either new `PhysicalLayout` variants (`PcAnsi`, `PcIso`; the FFI's layout byte 0..2 must not change, `ffi/cat.rs:454-465`) or a `KeyboardFamily` parameter. JIS-on-PC is not in the spec. |
| Bottom row | fn 1, ctrl 1, opt 1, cmd 1.25, space 5, cmd 1.25, opt 1 = 11.5, arrows 3 = 14.5 | PC needs Ctrl, Win(Super), Alt, space, Alt/AltGr, then a right Win/Menu and Ctrl, which do not fit in 11.5 with the Mac widths. Planner decision: drop right Win and Menu, or widen; no `fn` key (hooks cannot see Fn on most PCs). |
| Modifier roles | `ModifierKind::{Shift,Control,Option,Command,Function,CapsLock}` (`key_code.rs:127-134`) | No Win/Alt kinds. Map Win -> `Command`, Alt -> `Option`, Ctrl -> `Control` (cheapest, keeps `ModifierSet` and `KeyMirror::reconcile` at `behavior/key_mirror.rs:150-160` unchanged), or add kinds. |
| Symbols | single glyphs: `⌃ ⌥ ⌘ ⇧ ⇪ ⌫ ⏎ ⇥` (:259-345) | PC wants words `Ctrl Win Alt` (and `Shift`, `Tab`, `Caps`, `Enter`, `Bksp`). Label sizing: 4.6 pt for one letter/digit, else 3.4 pt, medium weight for 2+ chars (`catav-draw/src/render/keyboard_layers.rs:350-364`). Whether "Ctrl" fits a 1.0u key is **not checked anywhere** (only "fn" is a multi-char symbol today). Needs an eye check and maybe a smaller size for 4-char symbols. |
| Key codes | `KeyCode(pub u16)` = macOS virtual key codes (Carbon `kVK_*`, `key_code.rs:1-5`). Core keys on: `RETURN` (`paw_planner.rs:115`), `KEYPAD_ENTER` (`reactions/enter_tap_rule.rs:24`), `DELETE`/`FORWARD_DELETE` (`senses/stimulus.rs:58`), `CAPS_LOCK` (`key_mirror.rs:101`, `keyboard_projection.rs:31`), `ESCAPE` (`session.rs:376`), digits (`catav-draw/src/props/new_year/countdown.rs:22-31`), letters (`reactions/shortcuts.rs:89-114`), `FUNCTION`->`CONTROL` alias. | Keep the Mac codes as the core's physical-key namespace and map OS codes to them **by physical key (scancode), not by layout-dependent VK**, in one table in the desktop. Windows: `KBDLLHOOKSTRUCT.scanCode` + `LLKHF_EXTENDED` (+ `vkCode` only for distinguishing). Linux: evdev `KEY_*`. For the main block the two coincide (evdev codes 1..88 are the XT set-1 scancodes; unverified here, check against `linux/input-event-codes.h`), so one table plus an "extended" column serves both. Arrows, nav cluster, keypad, Win/Menu need the extended flag. F1..F19 map to `STRIP_SLOTS`. Two physical keys the Mac has no code for: PC `Insert`, `PrintScreen`, `ScrollLock`, `Pause`, `Menu`: unmapped (`cap()` returns `None`, harmless: no paw) or aliased. |
| ISO swap | In ISO geometry the key left of Z is `KeyCode::GRAVE` (0x32) and the top-left key is `ISO_SECTION` (0x0A) (`iso_keys` :370, :411-415); `ALIASES` (:542-575) swaps them for lookup (:568-569) | A PC's top-left `\`` key must map to `ISO_SECTION` when the layout is ISO, but to `GRAVE` when ANSI; and PC's `<>` key (evdev 86, scancode 0x56) -> `GRAVE` on ISO. The table is **layout-dependent**; an ANSI-keyed table on an ISO keyboard puts the paw on the wrong key. |
| Shortcuts | `Shortcut::new` accepts `ModifierSet::COMMAND` only (`modules/reactions/shortcuts.rs:133-140`). The only other place: reaction previews send `COMMAND` and caption "⌘C, ⌘V / ⌘S" (`reactions_previews.rs:65,78,124`). Pop-up/stat text rule: `produces_character` returns false if COMMAND **or CONTROL** held (`input/key_event.rs:90-109`; `session.rs:368-369`) | Ctrl+C/X/V/S must be Copy/Paste/Save on PC. Options: (a) shell maps PC Ctrl into `ModifierSet::COMMAND` (zero core change; but then `produces_character` suppression of AltGr text is hit twice, see 7.3); (b) add `shortcut_modifier: ModifierSet` to `BrainConfig`/a platform fact (default COMMAND, golden traces unchanged) and make previews use it. Captions need a platform string ("Ctrl+C"). Recommend (b); Mac 1.0 does not treat Ctrl+C as copy, so changing the default would change Mac behavior. |
| Caps Lock state | Core reads `CAPS_LOCK` from `ModifierSet` of each key or `ModifiersReported` (`keyboard_projection.rs:22-27`) | Desktop must report it: `GetKeyState(VK_CAPITAL)&1` on Windows (hooks do not carry it); on Linux, evdev LED state or xkb state (unverified). |

### 3.2 Labels

`Renderer::set_labels` exists (`renderer.rs:94`); the shell builds the map (row 13, section 2).
`ToUnicodeEx` needs the scancode, the thread's layout (`GetKeyboardLayout`) and a key-state array with
no dead-key side effect (flag bit 2, Windows 10+, unverified). `xkbcommon` needs the keymap from the
compositor or `XKB_DEFAULT_*`, and `xkb_state_key_get_utf8` per evdev code + 8. Dead keys, AltGr and
multi-char results: keep the first scalar, uppercase one-char labels as the Mac does. Cyrillic labels
need Cyrillic glyphs in the label font (3.3).

### 3.3 Fonts and text

| Thing | Today | Desktop must |
|---|---|---|
| Trait | `Fonts: glyph_paths(&TextRun)->Vec<Path>`, `line_width(&TextRun)->f32` (`raster/mod.rs:62-70`). `Renderer::set_fonts(Arc<dyn Fonts + Send + Sync>)` sizes bubbles; `raster::render` takes `&dyn Fonts` separately. | Implement it once per platform; hand the same `Arc` to both. |
| `MacFonts` | `SFNS.ttf`, `SFNSRounded.ttf`, `LucidaGrande.ttc` (face 2/3) mapped with `memmap2` (`fonts.rs:26-30,107-160`), loaded `MacFonts::load() -> Option<MacFonts>` | Nothing Mac is reusable except the shaper. |
| What the shaper needs | `TextRun {id,text,font: FontKind::{System,Rounded},size,weight,color,frame,align,upright}` (`display_list.rs:261-292`); weights used: key labels medium 0.23 / semibold 0.3 (`keyboard_layers.rs:28-29`), pop-ups and Zzz Rounded (`animations.rs:163,469`: weight `BubbleSpec::WEIGHT` 0.4 and 0.3); one glyph per `char`, no ligatures; advance = hmtx + `trak` (apple-layout) + GPOS pair kerning (`fonts.rs:200-235`); `wght` and `opsz` variation set from `NSFont.Weight` through hard tables (`SYSTEM_WGHT`, `ROUNDED_WGHT`, `fonts.rs:35-58`) | A loader that returns, per `(FontKind, weight)`, a face and an optional `wght` value. The shaping loop (`MacFonts::shape`, :168-235) is generic over faces: factor it out (`FaceFonts<Source>`), keep `MacFonts` as the Mac source. |
| Windows | not found | **Segoe UI** (static files `segoeui.ttf` regular, `seguisb.ttf` semibold, `segoeuib.ttf` bold; Windows 11 also has Segoe UI Variable; file names unverified) from `%WINDIR%\Fonts`; `Rounded` has no counterpart: use Segoe UI Semibold. Metrics will differ from SF; bubble widths come from `line_width`, so they adapt. |
| Linux | not found | The desktop's UI font via fontconfig's usual paths: scan `/usr/share/fonts`, `/usr/local/share/fonts`, `~/.local/share/fonts` (a `fontdb`-style scan avoids a C dependency; linking libfontconfig adds pkg-config to CI; check its license and size against the spec's rules). Variable fonts (Cantarell, Inter) vs static need both paths; `ttf-parser` is built with `variable-fonts`. |
| Bundled fallback | not found; spec §4 wants "a small bundled Latin and Cyrillic subset" | Choose and license a font (SIL OFL is fine for embedding, spec requires MIT/Apache/BSD/zlib-compatible *dependencies*: ruling needed), subset to Latin, Latin-1, Cyrillic + the key symbols the PC set uses. Budget: desktop binary <= 8 MB (spec §4). Also the **per-glyph fallback** MacFonts has (Lucida Grande for `⇥`, `fonts.rs:3,193`): PC symbols `⇥ ⌫ ⏎ ← ↑ ↓ → ⇧ ⇪` must exist in Segoe UI or the bundled font or draw `.notdef`. |
| CJK | JIS "英数" / "かな" draw `.notdef` (phase 2/3b carry). | JIS is Mac-only in the spec; a PC with JIS hardware would hit it too. Out of scope or add Noto subset; planner call. |
| Raster side | `raster/text.rs:60-77`: glyph outlines filled as one path in the run colour, shifted by `backing_shift(height, device_scale)` (a CATextLayer emulation: text moved by `round(h*s)-h*s`) | On a fractional DPI the shift is small but still applied; harmless. Glyph outlines are rebuilt every time a run draws (no cache, `raster/mod.rs:161`); static keycaps hide that (1 µs idle, `render-cost.md` "Measured and not done"). |

### 3.4 Mac-specific content inside core and draw

Grep for `target_os`/`macos`/Apple paths in `catav-core`, `catav-draw`, `catav-ffi`, `catav-snap`:

| Hit | Where | Matters because |
|---|---|---|
| `cfg(target_os = "macos")` | `catav-core/tests/golden.rs:112,133,156`; `catav-snap/tests/regression.rs:17` | Tests only (section 5). **No `cfg(target_os)` in any `src/`.** |
| `/System/Library/Fonts/...` | `catav-draw/src/fonts.rs:26-28` | Only inside `MacFonts`. It compiles everywhere (memmap2 builds on Windows; paths are just strings). |
| `MacFonts::load()` | `catav-ffi/src/cat.rs:184`, `catav-snap/src/snap.rs:243`, tests: `catav-draw/tests/{text.rs:21,shadows.rs:331,layer_ops.rs:943}`, `benches/render.rs:422` | The desktop and CI swap this. |
| Mac wording in user text | `modules/keyboard_backlight/keyboard_backlight_module.rs:71,77` ("Sync with this Mac", "needs a Mac with a backlit keyboard... Space Gray"), `keyboard_backlight_previews.rs:34`, `night_eyes/night_eyes_module.rs:51` ("stays on this Mac"), `reactions_previews.rs:65,78` ("⌘C", "⌘S"); `KeyboardFinish` names SpaceGray/Silver (`theme.rs`) | egui shows these strings as generated from the specs. Needs a platform-aware string (`"this computer"`), at least for Night and Reactions; Backlight is not available on desktop at all. |
| Bundle IDs | `modules/music/music_fact.rs:26-41` (`com.apple.Music`, `com.spotify.client`, Safari prefixes) | Music is a "later" sense; it will need process names, not bundle IDs. |
| Event/stimulus names | `MacSlept` (`modules/welcome_back/welcome_back_fact.rs:15`), `ModifierKind::Command/Option` | Names only. Welcome back needs a sleep/wake or large-clock-gap signal: Windows `WM_POWERBROADCAST`, Linux logind `PrepareForSleep` (unverified), or just a monotonic-vs-wall gap. |
| **No availability concept** | not found (`grep available|platform|supported` in core and ffi: no hit) | Spec: features whose sense is missing are "switched off" and Settings says "not available on this system". The core has no flag on a module or spec for that and the catalog JSON has none (`ffi/catalog.rs:53-72`). Needs a `Capabilities`/`unavailable: Vec<ModuleID>` in the shell and a way for `ModuleSettings::is_on` to treat them as off (or the shell forces them off when building `BrainConfig`). |

## 4. Render cost on the raster path

Current numbers (M4 Pro, 240 pt, scale 2 = 480 x 412 px, app config, `make draw-bench`; phase 3b
handoff table, `docs/superpowers/notes/2026-12-03-phase3b-handoff.md` "CPU", and
`docs/superpowers/notes/2026-12-02-render-cost.md` "Final numbers"):

| Scene | Build | Raster | One core |
|---|---|---|---|
| idle | 5.7 µs | 1405 µs | 4.2 % at 30 fps |
| typing | 10.2 µs | 1826 µs | 11.0 % at 60 fps |
| asleep | 6.1 µs | 1440 µs | 4.3 % at 30, 1.4 % at the 10 fps it sleeps at |
| Christmas | 9.2 µs | 2470 µs | 7.4 % at 30 fps |
| New Year (waves) | 63.7 µs | 4495 µs | 13.7 % at 30 fps |

Small (140 pt) idle 934 µs, typing 1237 µs (`render-cost.md` final table). The Mac's gate is on the
whole app (idle 2.5 %); Windows and Linux have **no gate** in the spec (the energy gate is "in a real
window at the Large size" on the Mac), but the same figures apply as a target. A Windows/Linux CPU is
not an M4: 3 to 5x slower per frame is plausible (the note says efficiency cores cost 3-5x,
`benches/render.rs:30-32`), so idle at 30 fps could be 12-20 % of a core. Not measured. First action:
run `make draw-bench` equivalent on a Windows and a Linux box.

**Where the time goes now** (`render-cost.md` "What's left", idle 240 pt, 1.45-1.5 ms): wide strokes
414 µs (rim light mask 300), solid fills 288, gradients 276 (body/head volumes ~130 each), static
bitmap composites 253 (keyboard, keys, ground shadows, rim gradient: 211 K px), masked-layer
composites 138, fine strokes 70, clear + build ~45. The cat breathes, so its device transforms change
every frame; the cache cannot help the cat.

**Levers** (`render-cost.md`, `phase3b-handoff.md` "CPU"):

1. Dirty rects: about 0.25 ms of an idle frame (the static composites and the clear), to ~1.2 ms. Alone it does not reach a Mac-style gate.
2. Inexact speed-ups, each needs a parity run and a ruling: coarser rim-light stroke outline, fewer gradient pieces (`GRADIENT_PIECES`), reusing the body and head bitmaps under sub-pixel motion.
3. Frame-rate policy (product call): idle 20 fps instead of 30 saves a third. The core's own floor is 20 for CALM (`strategies.rs:186`), so 20 is already inside the allowed range.
4. Compositor: on the Mac Core Animation does this; not available here. Idea not in the notes: present at the window's scale only (an integer scale of 1 on 100 % displays halves pixels: 240x206 instead of 480x412), the raster scales with pixels (cost is roughly per-pixel for gradients and masks, `render-cost.md` "Where the time went").
5. Skip frames whose display list is equal to the last (cheap: `Node: PartialEq` with `Shared::eq`'s pointer short-circuit). Asleep at 10 fps and a still resting cat are candidates; idle breathing changes every frame, so it rarely hits.

**Can `raster::render` do dirty-rect redraw with today's structures?** Partly, with one new function.

- What exists: the display list is a tree of `Node::Group {id, transform, opacity, mask, shadow, children: Nodes (Shared<Vec<Node>>), is_static}` (`display_list.rs`). The 11b memos make an unchanged part the very same `Shared` of the previous frame (`render/memo.rs:1-8`; `Shared::ptr_eq` `display_list.rs:40`). `LayerDiff` already walks old versus new this way and skips by pointer (`layer_ops/diff.rs:172,195`). `Raster` already has a region clip (`clip: Option<PixelRect>`, `raster/mod.rs:101-103`) used for offscreen layers, and a device-bounds estimator `Raster::bounds(nodes, ts)` (`raster/mod.rs:358-418`: path box through the transform, plus half stroke, plus shadow reach and offset, plus glyph boxes plus 1 px; masks ignored on purpose, they only remove).
- How to derive damage: walk previous and new roots together with the accumulated transform; where `Shared::ptr_eq(old.children, new.children)` and the group's own transform, opacity, mask, shadow are equal, skip; where they differ, add `bounds(old)` and `bounds(new)` (device pixels) to the damage. Ids are not unique (`phase2-handoff.md` "NodeIds aren't unique": wrapper groups share ids), so match by position in the child list, not by id. A changed list length or order damages the parent's bounds.
- How to use it: `render_region(list, target, base, fonts, cache, damage)`: clear only `damage`, set `Raster.clip = Some(damage)` at the root, draw as today. Static subtrees composite only `within` the clip (`raster/mod.rs:175-206`, already clip-aware), so the keyboard costs only its overlap. Pixels outside the damage are the last frame's, kept by presenting into the same buffer.
- Caveats: (a) `bounds` is private and not tested as a tight bound for damage purposes (it is an "outer bound" for offscreen sizing); expand by 1-2 px for AA. (b) Shadows and blurs read outside their content: `bounds` already adds reach, but the clip must be applied after the shadow's region is computed, as `shadowed` does (`raster/mod.rs:235-300`), or the blur gets clipped. (c) The cache's static bitmaps are keyed on transform and layer size (`cache.rs:185-196`); a resize or scale change must force a full redraw. (d) The pixel result in the clipped region must equal a full render: `raster/mod.rs:46-50` says offscreen regions do "exactly what a whole cleared layer would hold" but static subtrees "round a little differently", so assert `render_region == render` pixel-for-pixel in a test over the existing scenes (it is cheap to write with `tests/support/mod.rs`). (e) Every frame the cat moves, so the damage is the cat's bounding box (about the middle 60 % of the canvas) most frames: the saving is the ~0.25 ms of the note, not more. (f) New Year and Christmas have moving props and the New Year sparkler's `union_outline` costs half a frame's core time (`phase3b-handoff.md` deferred minors), so the build side matters more there.
- Expect: idle 1.45 -> ~1.2 ms. Worth doing only after measuring on the target OS; the frame-rate policy and the 1x-scale presentation are bigger and simpler.

## 5. Tests and tools on Windows and Linux

Counted by `grep -c "#[test]"`: catav-core integration tests 485 (+ inline unit tests), draw, ffi and snap
integration tests 202. (Not run on Windows/Linux: nothing in this survey was executed there.)

| Test | Mac-only today | Would fail on Linux/Windows? | Why / fix |
|---|---|---|---|
| `catav-core/tests/golden.rs`: 20 `golden_*` (:150-200) | exact byte match gated by `cfg!(target_os="macos")` (:133, :156) | **No by design**: off-Mac the rule is "numbers within 1e-9, same tick count" (:131-170), the spec's §5 rule. Two limits: a sub-1e-9 float difference can flip a brain decision and change a token or line, which is *not* tolerated (the `assert_eq!(a.len(), b.len())` at :139 and the token-mismatch panic); libm differs by OS (core uses `f64::sin/cos` etc., e.g. `layout.rs:146-147`, `covering_eyes_mode.rs:49`, `senses/sun.rs:24-25`). Unknown until run on Linux/Windows. |
| `golden.rs::the_recorder_reproduces_every_fixture` (:112) | `#[cfg(target_os="macos")]` | Skipped off-Mac (not compiled). | OK. |
| `golden.rs::num_matches_c_printf` (:21-37) | no gate | **Passes** if Rust's own formatting is what is under test (the comment names `/usr/bin/printf` as the source of the expected strings only). | none |
| `catav-snap/tests/regression.rs` (`#![cfg(target_os="macos")]`, :17) | the `snap_hashes.txt` frame hashes | Not compiled off-Mac. | Expected: hashes depend on libm and CPU float behavior; arm64 vs x86 Mac equality is an open phase 5 carry (`phase2-handoff.md` "Carries into phase 5"). |
| `catav-draw/tests/text.rs` (6 tests) | `MacFonts::load().expect(..)` (:21) + `data/cg/text_metrics.txt` from CoreText | **Fail**: no SF fonts. Gate on `#[cfg(target_os="macos")]` or skip when `load()` is `None` (the phase 2 carry already says so). |
| `catav-draw/tests/shadows.rs` | `check_popup` loads `MacFonts` (:331), 2 of 13 tests | **2 fail**; the other 11 use no fonts. |
| `catav-draw/tests/layer_ops.rs::replaying_ops_reproduces_every_frame` (:943) | `MacFonts::load().expect` | **1 of 16 fails**. A `Boxes`-style stub font (as `tests/on_screen_cache.rs:41-52` does) would make it portable. |
| Other `catav-draw/tests` (primitives, renderer, animations, keyboard, kept_matches_fresh, ... ) | compare to CoreGraphics PNGs in `tests/data/cg` within tolerance; use `NoText` or a stub | Should pass **if tiny-skia rasterizes the same on x86**: `raster/composite.rs:6` reproduces tiny-skia's rounding "(NEON's `vcvtnq`, SSE's `cvtps`)" and its tests compare against tiny-skia itself, but byte equality of arm64 and x86 raster output is not proven anywhere. Treat any pixel-test failure on x86 as an arithmetic difference first. `kept_matches_fresh` compares lists, not pixels. |
| `catav-snap/tests/harness.rs` | runs the `catav-snap` binary (`CARGO_BIN_EXE_catav-snap`), reads `tests/data/*.txt` | Likely fine; text files read with `read_to_string` and split by `\n`: **CRLF checkouts on Windows** (no `.gitattributes`, not found) can add `\r`. Add `* text=auto eol=lf` for `rust/**/tests/data/*.txt`, `known_deviations.txt`, `snap_hashes.txt` before a Windows CI. |
| `catav-ffi/tests/header.rs` | parses `include/catav.h` and `src/` | Passes anywhere; the FFI crate is `staticlib + rlib` (`catav-ffi/Cargo.toml`) and builds on Windows/Linux. Not needed by the desktop; consider `cargo test -p catav-core -p catav-draw -p catav-shell -p catav-desktop` on Win/Linux plus the whole workspace on macOS. |
| `make ca-parity`, `make energy*`, `scripts/*` | macOS + Xcode | Not portable; nothing to port. |
| `Makefile` `rust-test` (:116-117) | `cargo clippy --all-targets -- -D warnings && cargo test` in `rust/` | `clippy.toml` bans `f64::min/max/clamp/mul_add/powi` and f32 equivalents (swift-order rules); the desktop crate and shell crate inherit them only if they use that workspace. Decide if the OS crates get the lint (they will call `min`/`max` freely). |
| Benchmark | `benches/render.rs` is a `[[test]]` gated by `CATAV_BENCH=1`, needs `MacFonts` (:422) | Needs a font stub or the new loader to run on Windows/Linux. |

Spec §5/§4 CI (verbatim intent): `cargo test` on macOS, Ubuntu, Windows; golden-trace parity exact on macOS;
trace tests with 1e-9 tolerance elsewhere (already coded as above).

## 6. Build and workspace facts

| Fact | Value (file:line) |
|---|---|
| Workspace | `rust/Cargo.toml:1-3`: members `catav-core`, `catav-draw`, `catav-ffi`, `catav-snap`; resolver 3; edition 2024; license MIT. **No root `Cargo.toml`**: run cargo from `rust/`. |
| Toolchain | `rust/rust-toolchain.toml`: channel `1.92.0`, components `clippy`, `rustfmt`. It is under `rust/`, not the repo root (the release workflow reads it from there, `release.yml:46-52`). |
| Release profile | `opt-level="s"`, `lto=true`, `codegen-units=1`, `strip=true`, `panic="abort"` (`Cargo.toml:5-11`) |
| Per-package | `catav-draw`, `catav-ffi`, `tiny-skia`, `tiny-skia-path` at `opt-level = 3` (`Cargo.toml:15-26`); "s" costs over 2x per frame (`render-cost.md` step 1). Add `catav-desktop` and `catav-shell` at 3 (under fat LTO the final crate's level drives the last passes, `render-cost.md` section 1). Size budget: desktop <= 8 MB (spec §4): measure with opt 3 for draw + tiny-skia. |
| `catav-core` deps | `serde` (derive), `serde_json`; dev: `flate2` |
| `catav-draw` deps | `catav-core`, `memmap2 0.9`, `serde`, `tiny-skia 0.12.0` (`std`, `simd`; dev adds `png-format`), `ttf-parser 0.25.1` (`std, variable-fonts, gvar-alloc, opentype-layout, apple-layout`); `autobenches=false`, `[[test]] render` |
| `catav-ffi` deps | core, draw, `serde`, `serde_json` (`float_roundtrip`); `crate-type = ["staticlib","rlib"]` |
| `catav-snap` deps | core, draw, `tiny-skia` (`png-format`) |
| Lock versions | tiny-skia 0.12.0, ttf-parser 0.25.1, memmap2 0.9.12, serde 1.0.229, serde_json 1.0.154, flate2 1.1.11 (`Cargo.lock`) |
| New crates implied by the spec | `winit`, `softbuffer`, `tray-icon`, `muda`, `egui`/`eframe` or `egui-winit`, `windows`, `evdev`, `xkbcommon`, a time crate, `dirs`; each must pass `cargo deny` (MIT/Apache/BSD/zlib, spec §6). `deny.toml` not found. `cargo deny` would flag `png`'s duplicate `miniz_oxide` (0.8.9/0.9.1; phase 5 carry). |
| draw pulls Mac-only weight | `layer_ops` (diff, wire, op tree: ~1,600 lines) and `MacFonts`/`apple-layout` compile into the desktop binary. A cargo feature (`layer-ops`) off for the desktop trims size; not required. |
| CI today | One workflow: `.github/workflows/release.yml`, `on: push: tags: ["v*"]`, `runs-on: xcode-27` (macOS only). Steps: manual SHA-256 checkout, `scripts/ci-select-xcode.sh`, `brew install xcodegen rustup`, install the pinned toolchain, `scripts/check-version.sh`, signing import, `make test` (xctest + `make rust-test`: clippy + `cargo test` + `check-no-swift-engine.sh`), `make dmg`, `gh release create`. No push or PR workflow exists. |

What a push-triggered CI needs (matrix `macos`, `ubuntu`, `windows`):

1. **Checkout**: the repo is a SHA-256 git repo (`git rev-parse --show-object-format` is `sha256`). `actions/checkout` cannot fetch it (comment at `release.yml:19-21`). Reuse the manual `git init --object-format=sha256` + fetch step on every OS; Git for Windows must be new enough (>= 2.4x; unverified). Use `bash` as the shell on Windows.
2. **Toolchain**: read channel and components from `rust/rust-toolchain.toml` as `release.yml:42-52` does (that script is Homebrew-specific; on Linux/Windows `rustup` is preinstalled).
3. **Commands, from `rust/`**: all OSes `cargo test -p catav-core -p catav-draw -p catav-shell` (+ `-p catav-desktop` where it builds); macOS only: the whole workspace (`catav-ffi`, `catav-snap` including `regression`), `cargo clippy --all-targets -- -D warnings`.
4. **Gates needed first**: `text.rs`, 2 tests in `shadows.rs`, 1 in `layer_ops.rs` (section 5), either `cfg(target_os="macos")` or skip-when-no-fonts. `catav-snap` tests: `regression` already macOS only; check `harness` on Linux.
5. **Linux system packages** for `catav-desktop`: X11 and xkbcommon dev packages (`libxkbcommon-dev`, `libx11-dev`, `libxcb*`), `libdbus-1-dev` for tray/AT-SPI (unverified, depends on chosen crates).
6. **Windows**: nothing special for core/draw. `memmap2` and `ttf-parser` build there.
7. Golden traces: exact on macOS only is already in the test (no CI flag needed).
8. Time: debug `cargo test` builds the rasterizer at `opt-level` 0 for tests unless `[profile.test]`/dev overrides exist (none found in `Cargo.toml`): the heavy pixel tests may run slowly. Not measured.

## 7. Surprises

1. **The core never filters keys during a password field.** On the Mac Secure Input stops the events from arriving, so the core only needs `SecureInputChanged` to cover its eyes and release holds (`behavior/key_mirror.rs:71-76`, `senses/system_projection.rs:21-22`). It does not drop `KeyInput`s. The spec says "no key reaches the brain, its stats or its pop-ups" on desktop: that filter is **entirely new shell code** (and it must also stop `TypingMetrics`/stats and `Popup` capture). Put it in `catav-shell` as one gate in front of `handle` and `StatsTracker::record_key`.
2. **`show_popups` is the privacy switch, not the password detector.** With pop-ups off `CatSession` keeps no characters at all (`session.rs:188-192`); the desktop default is off. If the first-run window turns them on, password detection (best effort) is the only guard.
3. **AltGr kills text.** Windows reports AltGr as Ctrl+Alt (a fake LCtrl precedes RAlt in the hook); `produces_character` returns false whenever CONTROL or COMMAND is in the modifiers (`input/key_event.rs:90-109`), and `popup_label` repeats the rule (`session.rs:368-369`). Pop-ups, typing stats and WPM would silently skip every AltGr character (Polish, German `@`, Ukrainian layouts with AltGr). The shell should drop the fake Ctrl or the core should ignore Ctrl when Alt-Right is also down. (Mechanism unverified here; verify with a Windows hook.)
4. **Mac codes are the core's "physical key".** The ISO swap (section 3.1) means the OS-to-core table depends on the current physical layout. `KeyboardGeometry::cap` aliases (:542-575) hide mistakes in tests (a wrong code still finds a key) so only an on-screen check catches them.
5. **Placement is y-up Mac geometry** with `u32` display ids and a Codable JSON shape (`displayID`, offset array). A stored anchor from Windows/Linux needs its own display identity and a y flip at the edge. Do not reuse the Mac's stored `catav.anchor` shape across OSes without saying so (files are per machine, so no clash).
6. **`CatSession::new(seed: None)` is 42, not random.** A desktop that passes `None` gets the same cat every launch (`session.rs:96-98`).
7. **`raster::render` does not clear and the base transform matters.** Output is premultiplied RGBA8; softbuffer wants `0x00RRGGBB` (and an alpha-capable surface for a transparent window: check what the pinned softbuffer version offers; not verified). The frac-row offset in `base` and `Int()` truncation of the pixmap size are what parity and the static cache assume; fractional DPI changes both on every resize (cache invalidates).
8. **`Renderer` and `Cache` are single-view, single-thread-at-a-time but `Send`** (checked). Memos use `RefCell` (`render/memo.rs:11`), so share nothing between threads; put session + renderer + raster on one render thread and send frames or buffers to the UI thread.
9. **Phase 2/3 notes are partly stale:** `Renderer::set_labels` exists (`renderer.rs:94`); the `snap-parity`, `bench` targets and Swift engine are gone; `catav-snap` is a Rust tool, its list files live in `catav-snap/tests/data/` (phase 3b handoff).
10. **A key held through a width change keeps the new width's label opacity** (phase 3b deferred minor): a desktop window resize (DPI change, size picker) will show it. Fix or accept on purpose.
11. **Debug builds rebuild every memo hit to check it** (`memo.rs:31`, `cfg(debug_assertions)`): a debug desktop build costs about twice the build time and shows nothing about release speed. Measure only release.
12. **Fonts are the largest unfinished piece:** SF-tuned tables (`wght` mapping, `opsz`, `trak`) are meaningless for Segoe/other fonts; labels were designed at 3.4-4.6 pt in SF metrics. Expect label and bubble look differences, which no parity test covers (text is excluded from the pixel metric, `parity.rs:1-14`).
13. **Everything "Mac" in Settings text comes from the specs** (section 3.4), so egui will show "Sync with this Mac" and ⌘ captions unless the catalog is made platform-aware.
14. **Sensor semantics differ**: Mac idle comes from `CGEventSource`; Linux Wayland cannot see the pointer or global idle without the desktop's service (spec §4 "Pointer on Wayland"), so `ActivityReport.since_any_input` is keyboard-only there. The cat "looks at the pointer" only where the pointer is readable: `session.pointer(None)` is the "not available" path (`session.rs:219`).
15. **Hide shortcut and `RegisterHotKey`:** the Linux plan reads the hide shortcut from the same evdev stream, so it must not be swallowed by the password-field gate (item 1) while still never reaching the brain.
