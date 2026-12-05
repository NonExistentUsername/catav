# egui Settings in the desktop app: how to host it, and what it costs (spike, 2026-12-04)

A throwaway spike for phase 4b: how `catav-desktop` hosts an egui Settings window on its one winit
loop, and what that costs in size, CPU and memory. Done on a copy of `main` at `ba643ae` in
`/tmp/egui-spike/rust`; the diff against `main` is `/tmp/egui-spike/spike.patch` (10 files, about
+1,280 lines, mostly `catav-desktop/src/settings.rs`). Nothing in the repo changed except this note.

**Tags:** **M** = measured here. **V** = read in the crate's source (egui 0.35.0, eframe 0.35.0,
egui-winit 0.35.0, egui_glow 0.35.0, glutin 0.32.3, glutin-winit 0.5.0, winit 0.30.13, ksni 0.3.8,
accesskit_winit 0.32.2). **E** = estimate, with the reasoning.

## Verdict

- **Shape: (c), egui + egui-winit with our own CPU raster into a softbuffer surface.** The Settings
  window is a plain winit window on the app's loop. It is created when Settings opens and dropped
  whole when it closes. The app routes events by `WindowId`. egui's `repaint_delay` joins the loop's
  `WaitUntil`. No eframe, no GL.
- **Why not GL (b):** it works (the spike's GL backend ran on GLX, EGL, GLES and under Wine). But
  one visit to Settings loads the GL driver into the always-running cat's process, and it stays
  until quit. Under Mesa llvmpipe that was +27 MB anonymous and +61 MB file-backed memory and
  +9 threads (M). A system without usable GL (Windows VMs, RDP or Windows on ARM with GL 1.1 only)
  would get no Settings at all. The CPU path draws the same pixels: GL and CPU screenshots differ
  by at most 1/255 per channel (M). It needs no driver and leaves nothing behind when Settings
  closes: memory goes back to within 1–5 MB of before. It is also the smaller of the two, by
  0.11–0.16 MB.
- **Why not eframe (a):** `create_native` only accepts an `EventLoop<eframe::UserEvent>`, so the
  loop can't carry our own events. Its `AppCreator` can be used once. Closing its root window
  exits our loop (V, §1).
- **Size:** Settings adds **+2.96 MB on Linux x86-64 (6.02 → 8.98 MB)**, +2.44 MB on Linux arm64
  and +2.98 MB on Windows (M, §4). The real form will add a few hundred KB more (E). That fits the
  raised budget of about 9.5 MB. Screen readers (AccessKit) add +0.75 MB on Linux x86-64 with a
  one-line patch to egui-winit, or +1.21 MB without it.
- **The cost to watch:** the CPU raster runs on the loop thread. Measured on an M4 Pro core in
  Docker: 1.4 ms per Settings frame at 1×, 3.3 ms at 2×. With a stand-in for a ▶ preview, which
  repaints the whole form continuously, the process used 21 % of a core at 1× and 30 % at 2× (M).
  An older x86 laptop is maybe 3× slower (E). Two cuts are planned before previews ship: repaint
  only the preview's rectangle, and copy the preview's pixels straight into the frame (§8). The
  cat kept exactly 20.0 fps in every run (M).

## 1. The three shapes

**(a) `eframe::create_native` on our `ApplicationHandler`: rejected (V).**
- The signature is `create_native(app_name, NativeOptions, AppCreator, event_loop: &EventLoop<eframe::UserEvent>)`
  (`eframe/src/lib.rs:376`). `eframe::UserEvent` is a closed enum (`RequestRepaint{..}`,
  `AccessKitActionRequest`). Our loop is `EventLoop<app::UserEvent>`, and it carries keys, password
  and lock messages, the tray, the instance and quit. To share the loop we would have to adopt
  eframe's type and send our own events through a channel, using fake repaint events to wake the
  loop.
- It needs the `&EventLoop`, so it has to be called before `run_app`, once. Opening Settings again
  later is impossible: the `AppCreator` is "single-use" (`glow_integration.rs:300`, an `expect`).
- Closing the root viewport calls `save_and_destroy()`. The next event for that window returns
  `EventResult::Exit` (`glow_integration.rs:486-496`), which is `event_loop.exit()` and ends the
  cat. The only way around it is to cancel the close and hide the window, which keeps the GL
  context alive for good. A hidden eframe window is also repainted every 100 ms, with a 10 ms
  `thread::sleep` on the loop thread (`run.rs:26`, `glow_integration.rs:791-792`).
- eframe also always links `image` (png), `webbrowser`, and `arboard` with `smithay-clipboard`:
  egui-winit's `clipboard` and `links` features are always on under eframe.

**(b) egui-winit + egui_glow + glutin, our own window: works, not recommended.**
The spike's `mod gl` is 205 lines (`/tmp/egui-spike/rust/catav-desktop/src/settings.rs`). It calls
glutin directly, without `glutin-winit`:
- Linux: `Display::new(handle, GlxThenEgl(register_xlib_error_hook))`, kept for the whole run. Then
  `find_configs(..).next()`, and the window is created with the config's
  `with_x11_visual(visual_id)`. Contexts are tried as desktop GL first, then GLES. Swap interval
  `DontWait`.
- Windows: the window first, then `Display::new(.., Wgl(Some(hwnd)))`.
- It works, but §5's memory and §7's gotchas count against it.

**(c) egui → `tessellate` → our raster → softbuffer: recommended.**
The spike's `mod cpu` is 276 lines with comments. It does what egui_glow's shader and blend do, on
the CPU:
- **Fill:** every `Mesh` triangle is filled inside its clip rectangle. Pixel centres are sampled,
  with a top-left fill rule so shared edges are drawn once.
- **Colour:** vertex colour times a bilinear texel, premultiplied in gamma space, then
  `src + dst·(1 − src.a)`. That is `ONE, ONE_MINUS_SRC_ALPHA`, as in egui_glow's
  `fragment.glsl` (V).
- **Textures:** kept from `TexturesDelta`, as whole images or patches.
- **Output:** a 0RGB frame for softbuffer. On X11 that is `PutImage`/SHM, as for the cat; on
  Windows it is GDI `BitBlt`.
- **No ready-made crate:** `egui_software_backend` 0.0.3 is on egui 0.34, so it can't be used with
  0.35.

## 2. Integration sketch (as the spike runs it)

```rust
// app.rs: App gains the window (None while closed)
settings: Option<settings::Settings>,

fn window_event(&mut self, _: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
    if let Some(s) = &mut self.settings && s.id() == id {
        if s.window_event(&event) == Outcome::Close { self.settings = None; } // drop = gone
        return;
    }
    // Linux: only the cat's own events reach its presenter (§7, the first gotcha).
    if let Some(cat) = &mut self.cat && cat.presenter.id() == id { cat.presenter.window_event(&event); }
}
// about_to_wait: s.about_to_wait(now) asks for the redraw when egui's delay is due;
// wake = wake.min(s.due()). Opening: UserEvent::Tray(TrayCommand::Settings) → Settings::open, then show().
```

```rust
// settings.rs
pub struct Settings { backend: Backend, state: egui_winit::State, ctx: egui::Context,
                      window: Rc<Window>, repaint_at: Option<Instant>, model: Model }
fn paint(&mut self) {
    let raw = self.state.take_egui_input(&self.window);          // also sets native ppp
    let out = self.ctx.run_ui(raw, |ui| self.model.ui(ui));      // egui 0.35's root-Ui API
    self.state.handle_platform_output(&self.window, out.platform_output);
    let delay = out.viewport_output[&ViewportId::ROOT].repaint_delay;  // Duration::MAX = only on input
    self.repaint_at = (delay < 60 s).then(|| now + delay);
    let prims = self.ctx.tessellate(out.shapes, out.pixels_per_point);
    self.backend.paint(size, out.pixels_per_point, &prims, &out.textures_delta, panel_fill);
}
```

- **Opening:** `open()` creates the window invisible, plus the backend and egui. `show()` paints the
  first frame directly, then `set_visible(true)`. A hidden Windows window gets no `WM_PAINT`, so
  waiting for `RedrawRequested` would never show it.
- **AccessKit's adapter** must be made between those two steps. It panics on a window that is
  already visible (V, `accesskit_winit` docs).
- **Events:** `RedrawRequested` paints. `Resized` resizes the surface. Everything else goes to
  `egui_winit::State::on_window_event`, and its `repaint` flag means `request_redraw()`.
  `CloseRequested` and `Destroyed` mean drop the window.
- **No `UserEvent` for egui:** egui-winit's repaint callback isn't needed, because
  `viewport_output.repaint_delay` says the same thing on our own thread. With AccessKit,
  `UserEvent` gains `AccessKit(accesskit_winit::Event)` and a `From` impl. Its three requests map
  to `ctx.enable_accesskit()`, `state.on_accesskit_action_request(..)` and
  `ctx.disable_accesskit()`, each followed by a redraw.
- **The spike's own test hooks (not product code):**
  - a tray item **Settings…** (`TrayCommand::Settings`, id `catav.settings`); wired, but not
    clicked here because Xvfb has no tray host;
  - `--settings-spike "open@2,close@5,…"`: timed opens and closes, in seconds of the cat's clock;
  - `CATAV_SETTINGS_FONTS=bundled`;
  - `CATAV_SPIKE_PREVIEW=1`: a 200 × 172 pt texture redrawn every frame.

## 3. Does it run? (M)

**Where:**
- **Linux:** Docker `catav-t9` (rust 1.92 bookworm, linux/arm64 on the M4 Pro, 4 vCPU), Xvfb
  1280×800×24 with openbox, Mesa 22.3.6 llvmpipe. Screenshots with GdkPixbuf; input with xdotool.
- **Windows:** Docker `catav-wine10` (Wine 10.0, Mesa 25.0.7 llvmpipe, amd64 emulated), on the
  same X server through a shared socket volume.

**Probe idle, 20 s after a 10 s warm-up, the arm64 build:**

| Run | Process CPU | Cat frames | Loop wake-ups |
|---|---|---|---|
| `main`'s code (no Settings feature), two runs | 7.99 %, 6.22 % | 400 (20.0 fps) | 803, 830 |
| GL compiled in, never opened | 7.68 % | 400 | 826 |
| GL open, untouched, through the measurement | 8.24 % | 398 | 839 |
| GL opened and closed twice before the measurement | 7.73 % | 400 | 828 |
| CPU open, untouched | 6.07 % | 400 | 810 |
| CPU opened and closed twice before the measurement | 8.10 % | 400 | 825 |

- **CPU noise:** about ±1 point between identical runs.
- **Closed Settings costs nothing:** with Settings closed, the wake-ups and CPU are the
  baseline's.
- **Open and untouched:** egui paints 4–5 frames after opening and then stops. No repaint loop.

**Using the window, 15 s measured.** xdotool toggles the checkbox, opens and closes the combo,
drags the slider, then moves the pointer over the window for 5 s at about 25 moves a second:

| | GL 1× | GL 2× | CPU 1× | CPU 2× |
|---|---|---|---|---|
| Process CPU | 22.9 % | 56.3 % | 11.3 % | 19.2 % |
| Settings frames painted | 623 | 522 | 655 | 519 |
| ms per Settings frame on the loop thread (egui + tessellation + backend + present) | 1.80 | 4.59 | 1.40 | 3.30 |
| Cat | 300 frames, 20.0 fps | same | same | same |

**A ▶ preview stand-in.** A texture of 200 × 172 pt is updated every frame. It asks for 33 ms
repaints, but egui repainted at about 49 fps, because each texture update asks for another
repaint. 14 s measured:

| | GL 1× | GL 2× | CPU 1× | CPU 2× |
|---|---|---|---|---|
| Process CPU | 45.0 % | 86.1 % | 20.9 % | 30.2 % |
| ms per frame (of which the backend's) | 3.30 (2.84) | 5.14 (4.83) | 3.15 (2.69) | 5.25 (4.96) |
| Cat | 280 frames, 20.0 fps | same | same | same |

llvmpipe's numbers are the worst case for GL. With a real GPU, GL would cost about the
0.3–0.5 ms per frame of egui itself (E, from the rows above). The CPU raster costs the same on
every machine, and an older x86 laptop is maybe 3× slower than the M4 (E). §8 covers the cuts.

**Other checks:**
- **Close by the window manager:** Alt+F4 under openbox gives `CloseRequested`, and the window is
  dropped. Reopening works: the second GL open took 11 ms.
- **Repeated opening:** 25 open/close cycles 0.4 s apart. GL memory levelled off at 109.5 MB after
  about 10 cycles, with no further growth.
- **Focus:** the reopened window took the keyboard focus (`xdotool getwindowfocus` named Catav
  Settings).
- **No GL libraries** (libGL, libEGL and libGLX deleted in the container): the spike printed
  `SETTINGS unavailable: no OpenGL (GLX or EGL): not found`. The cat went on at 20 fps. The CPU
  build opened normally in the same container.
- **Xvfb without GLX** (`-extension GLX`): the GL build fell back to EGL and worked.
- **GL forced to 1.1** (`MESA_GL_VERSION_OVERRIDE=1.1`): the desktop context was unusable, the
  spike made a GLES 3.2 context instead, and it worked.
- **Windows under Wine:** both builds opened, closed at 8 s and reopened at 9 s. GL ran on
  "llvmpipe (LLVM 19.1.7) / 4.5 Core, Mesa 25.0.7". The first GL open took 1,105 ms (Mesa loading
  under emulation); the CPU build opened in 78 ms. The cat kept 20.0 fps. The loop's 33,000
  wake-ups are Wine's known storm (`2026-12-04-wine-wakeups.md`), not this spike.
- **Screen readers:** the CPU build with AccessKit ran with an AT-SPI bus up (`IsEnabled` and
  `ScreenReaderEnabled` true). `Atspi` from Python saw this tree:
  - `application 'cpua11yp-linux-arm64'` › `frame ''`
  - labels "Catav Settings" and the Ukrainian and Japanese lines
  - `check box 'Type along with me' [checked]`, `combo box 'Cat size'`
  - `slider 'Purr volume'` + `spin button`
  - `push button 'Close'`

  The frame has no name yet (§7). Without the bus, the build runs exactly as without AccessKit.

**Screenshots** (PNG, in `/tmp/egui-spike/out/`):
- `shot-first.png`: the first GL run, the whole screen, with the cat in its corner.
- `shot-bundled.png`: bundled fonts only, cropped.
- `shot-gl-x1-combo.png` and `shot-cpu-x1-combo.png`: checkbox cleared, combo open. They differ in
  1,386 of 151,800 pixels, by 1/255 at most.
- `shot-{gl,cpu}-x1-after.png`: the slider dragged to 100.
- `shot-{gl,cpu}-x2-{combo,after}.png`: at 2×.
- `shot-{gl,cpu}-x1.5.png`: at 1.5×. They differ in 2,819 of 341,550 pixels, by 1/255 at most.
- `shot-cpu-preview.png`: the preview stand-in.
- `shot-wine-gl.png` and `shot-wine-cpu.png`: the Windows builds under Wine, in egui's light theme.

The Settings window in every screenshot shows:
- the title "Catav Settings", with the cat-head icon in openbox's title bar;
- the heading;
- «Ґанок», "—", "№5" and "20 ₴" in Cyrillic;
- the JIS keycaps 英数 かな カナ and ← ↑ → ↓, drawn with the bundled JP subset;
- the checkbox, the combo (open in the `-combo` shots), the slider with its value box, and Close.

The text is crisp at 1×, 1.5× and 2×. At 2× the always-on-top cat covers part of Settings (§7).

## 4. Size (M)

Stripped release binaries, with the workspace's profile (`opt-level = "s"`, desktop crate at 3,
fat LTO, `codegen-units = 1`, `panic = "abort"`). "Base" is the spike's tree with no Settings
feature. It still has the spike's extra tray item, so it is 0.7–4.7 KB over `main`'s 4a numbers.

| Target | Base | + Settings, CPU (c) | + Settings, GL (b) | (c) + AccessKit, egui-winit patched | (b) + AccessKit, stock egui-winit |
|---|---|---|---|---|---|
| Linux x86-64 (cross gcc) | 6,016,712 | **8,978,984 (+2.96 MB)** | 9,134,640 (+3.12) | 9,731,784 (+3.72) | 10,347,552 (+4.33) |
| Linux arm64 | 5,632,624 | 8,075,784 (+2.44) | 8,184,376 (+2.55) | 8,730,624 (+3.10) | 9,348,128 (+3.72) |
| Windows x86-64 (mingw) | 3,019,300 | 5,997,717 (+2.98) | 6,041,549 (+3.02) | 6,239,862 (+3.22) | 6,273,016 (+3.25) |

| Compressed, gzip -9 / xz -9e | Base | CPU (c) | GL (b) | (b) + AccessKit |
|---|---|---|---|---|
| Linux x86-64 | 2.54 / 1.92 MB | 3.80 / 2.86 | 3.86 / 2.91 | 4.32 / 3.23 |
| Linux arm64 | 2.43 / 1.72 | 3.46 / 2.45 | 3.52 / 2.48 | 3.97 / 2.77 |
| Windows x86-64 | 1.35 / 1.04 | 2.66 / 2.01 | 2.67 / 2.02 | 2.77 / 2.09 |

**What these sizes mean:**
- **GL against CPU:** the GL stack (glutin, glow, egui_glow) costs 0.11–0.16 MB more than the CPU
  raster. Size doesn't decide between (b) and (c).
- **Windows' larger share:** Windows adds more than Linux arm64 because winit's window code now
  links. The cat's window is our own `CreateWindowExW`, so before this nothing used winit's window
  code. New imports: `dwmapi`, `uxtheme`, `imm32`, and `OPENGL32` for GL.
- **Linked libraries:** the Linux `NEEDED` list is the same with Settings (libxkbcommon,
  libxkbcommon-x11, libgcc_s, libm, libc). glutin dlopens libGL and libEGL, and softbuffer
  dlopens libxcb.
- **Where the bytes go:** an unstripped CPU build on arm64, by symbol, gives about 1.1 MB of named
  egui-stack code: harfrust 0.30, egui 0.22, skrifa 0.20, read-fonts 0.16, epaint 0.09,
  vello_cpu 0.07 MB. Its share of generic `core`, `alloc` and `hashbrown` code and the Unicode
  tables come on top. Text shaping and font reading are about half of egui's cost.
- **egui's `default_fonts`** add **+1.42 MB** (Linux x86-64, both backends). Keep them off (§6).
- **AccessKit** on Linux comes through egui-winit's `accesskit` feature. That enables
  `accesskit_winit` with its default features, and they turn on `winit/wayland`: winit's whole
  Wayland backend, smithay-client-toolkit and the wayland-* crates. `wayland-sys` then needs
  libwayland-client at build time, unless `winit/wayland-dlopen` is on. A one-line `[patch]`,
  giving egui-winit `accesskit_winit` with `default-features = false` and
  `["accesskit_unix", "async-io", "rwh_06"]`, drops all of that: +0.75 instead of +1.21 MB on
  x86-64. That is an upstream PR, or a vendored copy until it lands. On Windows AccessKit costs
  +0.23 MB (UI Automation; imports `uiautomationcore.dll`). Without AccessKit, Settings is silent
  to Orca, Narrator and NVDA. That trade-off is the user's call.
- **The real Settings will be larger than the spike's form** (E: +0.2–0.4 MB). It is generated
  from the specs, and it adds the statistics view and more egui widgets that LTO keeps. The
  previews' raster and `CatDriver` are already linked. So Linux x86-64 lands at about
  **9.2–9.4 MB** with (c), and **9.9–10.1 MB** with patched AccessKit.

## 5. Memory and opening time (M, Linux arm64)

| | Before Settings | Open | After closing |
|---|---|---|---|
| GL (llvmpipe) | RSS 11.6 MB (anon 3.2, file 8.4), 10–11 threads | ~104 MB (anon 34, file 69: libLLVM-15, libGLX_mesa, libGL…), 19–20 threads | anon 30.5 MB, file 69 MB, 19–20 threads: **stays until quit** |
| CPU | same | 22 MB at 1×, 36 MB at 2× (the spike's f32 frame), 10–11 threads | 12.7–17 MB, threads unchanged |

**Time to open:**
- **GL:** 125–200 ms the first time on Linux, and 11–25 ms after that.
- **CPU:** 18–35 ms every time.
- **The loop stalls for that long:** the cat skips about 3 frames on GL's first open, and none on
  CPU.

**Real GPU drivers weren't measured.** They load different libraries, but the shape is the same:
the driver stays loaded and its threads stay alive (E).

## 6. Fonts

- **The spike's setup:** `FontDefinitions::empty()`, then three entries:
  - `"system"`: the system UI font, if found, via `FontData::from_owned(bytes)`;
  - `"noto"`: `FontData::from_static(catav_draw::fonts::BUNDLED_LATIN)`;
  - `"noto-jp"`: `FontData::from_static(…BUNDLED_JIS)`.

  `Proportional` and `Monospace` both get `[system?, noto, noto-jp]`.
- **Per-glyph fallback:** egui falls back glyph by glyph. With DejaVu Sans as the container's
  `system-ui`, the JIS keycaps and arrows came from the bundled JP subset (screenshots).
- **Exporting the bytes:** the bundled faces are `include_bytes!` consts that catav-draw keeps
  private. The spike made them `pub` (a 4-line change in `catav-draw/src/fonts.rs` and
  `fonts/bundled.rs`).
- **No size added:** the same statics are already in the binary for the cat. Not using egui's
  `default_fonts` saves 1.42 MB (§4).
- **The system font:**
  - Linux: `fc-match -f %{file} system-ui`. The real code should reuse catav-draw's `LinuxFonts`
    lookup rather than run `fc-match` a second time.
  - Windows: `%WINDIR%\Fonts\SegUIVar.ttf`, else `segoeui.ttf`. Wine has neither, so it used the
    bundled fonts.

  The file is read into memory while Settings is open (DejaVu: 741 KB) and freed when it closes.
  egui's `FontData` needs `Cow<'static, [u8]>`, so the mmap that catav-draw already holds can't
  be lent without leaking it.
- **Variable fonts:** they draw at their default instance (Noto Sans: wght 400). For a bold, add a
  second entry with `tweak.coords = VariationCoords::new([(b"wght", 600.0)])` under a named family
  (V, epaint 0.35 `FontTweak::coords`).
- **egui 0.35's text stack:** shaping with harfrust, outlines with skrifa, glyph raster with
  vello_cpu.
- **Full Japanese (or Chinese, Korean) text** in Settings needs a system CJK font
  (`fc-match :lang=ja`; Yu Gothic UI or Meiryo on Windows). The bundled JP subset has only the
  keycap glyphs.

## 7. Gotchas

- **Linux: events must be routed by window id.** `App::window_event` ignores the id today, and
  `X11Presenter::window_event` turns `CloseRequested | Destroyed` into `Signal::Closed`, the cat's
  close, for any window (`present/x11.rs`). A closed Settings window's `Destroyed` arrives after it
  is gone and would quit the app. The spike adds `X11Presenter::id()` and checks it.
- **Windows: don't call winit's `focus_window()`.** If the window isn't already in front,
  `force_window_active` sends a synthetic `VK_LMENU` press and release with
  `KEYEVENTF_EXTENDEDKEY` through `SendInput` (V, `winit/src/platform_impl/windows/window.rs:1537`).
  Raw Input with `RIDEV_INPUTSINK` sees it, and the key reader keeps injected input: the scan code
  is E0 38, which reads as Right Alt or AltGr, so the cat and the statistics get a key. A window
  shown from the tray menu's command may take the foreground anyway, because the tray made the
  process foreground before its menu. Either skip `focus_window` on Windows, or drop Raw Input
  records whose `hDevice` is 0 (injected).
- **Windows: a hidden window gets no `WM_PAINT`.** Paint the first frame directly, then show it
  (§2).
- **Linux: focus.** winit sets no `WM_HINTS`, so `input` counts as True and Settings can take the
  focus, unlike the cat (openbox gave it the focus).
  - `focus_window()` sends `_NET_ACTIVE_WINDOW` with source 1 and `CurrentTime` (V). GNOME's and
    KDE's focus-stealing prevention may only mark the window urgent.
  - **Untested lever:** ksni 0.3.8 has `ksni::current_xdg_activation_token()`, valid inside a menu
    or activate callback (V). winit 0.30 has `WindowAttributes::with_activation_token` (startup
    notification on X11). Passing the tray's token through the user event might let the window
    take the focus. tray-icon's callbacks run inside ksni's, so the token should be readable there
    (E).
- **GL only:**
  - glutin's GLX display registers an Xlib error hook in winit's global list each time one is
    made (`register_xlib_error_hook`), so keep one display for the whole run.
  - `glutin_winit::DisplayBuilder`'s config picker must return a `Config`. An empty list means a
    panic, and with `panic = "abort"` that ends the cat. Make the display and config by hand (the
    spike does), and `glutin-winit` isn't needed.
  - Use swap interval `DontWait`, so a swap never holds the loop until the next vblank.
  - The GL window has the config's X visual, the cat's window its ARGB visual; the two got along.
- **Theme:** `event_loop.system_theme()` is `None` on X11, so egui chooses dark. On Windows (here
  Wine) it is `Light`, so egui is light. Decide deliberately. On Linux that could follow the XDG
  portal's `color-scheme`, which zbus is already here to read.
- **The cat is always on top** and covers Settings where they overlap (the 2× screenshot). Open
  Settings centred on the cat's display.
- **Keys typed in Settings** also reach the cat and the statistics: the key reader is global.
  Product call: count them, or gate them while Settings has the keyboard.
- **Clipboard:** egui-winit without `clipboard` keeps copy and paste inside egui. Turning it on
  pulls in arboard, plus smithay-clipboard (Wayland) on Linux. That matters only if a text field
  appears, for example for a location.
- **AccessKit:**
  - The adapter must exist before the window is first shown (an `open()` + `show()` split).
  - `UserEvent` needs `From<accesskit_winit::Event>`.
  - The root frame's name is empty: give egui the window's title. The AT-SPI application name is
    the binary's.
  - Duplicates in cargo-deny: `atspi` 0.29 (accesskit_unix) beside our 0.30; `windows` 0.62
    (accesskit_windows) beside 0.101; `accesskit_consumer` ×2–3; `hashbrown` 0.16. These need
    `skip` entries, or AccessKit releases on atspi 0.30.
- **Identity:**
  - Linux: `WM_CLASS ("catav", "Catav")`, the same as the cat's window, via `with_name`. The icon
    is the tray glyph at 64 px, set as `_NET_WM_ICON` with `with_window_icon`.
  - Windows: also `with_taskbar_icon` (`ICON_BIG`).
  - Under Wine, `WM_CLASS` is the exe's name.
- **Wayland:** the app forces X11, so Settings is an XWayland window.
  - Decorations come from the compositor.
  - HiDPI depends on the compositor. GNOME scales X11 clients, blurry unless Mutter's
    xwayland-native-scaling is on. KDE's "apply scaling themselves" passes `Xft.dpi`, which
    winit's scale factor reads.
  - The CPU path uses the same `PutImage` as the cat. GL under XWayland (DRI3, or NVIDIA's GLX) was
    not tested.
- **DPI:** `take_egui_input` reads winit's scale factor every frame, and `ScaleFactorChanged` goes
  through `on_window_event`. Checked at 1×, 1.5× and 2× (`WINIT_X11_SCALE_FACTOR`). Not checked: a
  monitor change on real Windows.
- **Repaints driven by egui textures:** updating a texture made egui paint at about 49 fps when
  33 ms was asked. Previews should drive their own repaints (§8).

## 8. Open risks and next steps

1. **The CPU raster on slow hardware with previews.** Measure on the phase-4 reference laptops at
   125–200 %. The cuts, in order:
   - When egui's primitives are unchanged and only the preview changed, rasterize just the
     preview's rectangle and present only that damage (softbuffer has `present_with_damage`).
   - Copy the preview's tiny-skia pixmap straight into the frame, bypassing egui's texture
     conversion.
   - A u8 frame instead of the spike's f32 one: 4× less memory traffic, and 2× scale stays near
     20 MB.
   - SIMD on the fill.

   If that still misses, the GL backend is a 205-line module behind the same `Backend` interface,
   and +0.15 MB.
2. **The raster against future egui releases.** It relies on egui's painting rules: premultiplied
   gamma-space colours, `Primitive::Mesh` and `TexturesDelta`. Guard it with golden PNG tests of
   the Settings window. The raster is deterministic and needs no GPU or X server, so the tests can
   run in CI on all three OSes.
3. **Focus on GNOME and KDE** when Settings opens from the tray (the activation token, §7).
   Untested.
4. **Real Windows**, not Wine: focus from the tray menu, a DPI change across monitors, Narrator
   with AccessKit, MSVC sizes (±10 %), and the injected-Alt question if `focus_window` stays.
5. **The AccessKit decision** (+0.75 MB on Linux x86-64 with the egui-winit patch, +0.23 MB on
   Windows) and the duplicate-crate `skip` entries.
6. **The real form's size:** measure again once the spec-generated Settings and the statistics
   view exist.

## 9. Crates and licenses

- **CPU variant (c):** 38 crates on Linux x86-64 (`cargo tree -e normal`, against main):
  - accesskit 0.24.1 (types only; egui needs them), ahash, bytemuck_derive, color, ecolor, egui,
    egui-winit, either, emath, epaint, euclid, fearless_simd, foldhash, font-types, guillotiere;
  - harfrust, itertools, kurbo, linebender_resource_handle, lock_api, nohash-hasher, num-traits,
    parking_lot(+_core), peniko, polycool, profiling, read-fonts, scopeguard, self_cell, skrifa;
  - smallvec, unicode-general-category, unicode-segmentation, vello_common, vello_cpu, web-time,
    zerocopy;
  - Windows adds hashbrown 0.17, once_cell and uuid.

  softbuffer becomes a Windows dependency too, at 0 bytes when unused.
- **GL (b) adds:** glow 0.17, glutin 0.32.3, glutin_egl_sys, glutin_glx_sys (or glutin_wgl_sys),
  egui_glow and memoffset (45–46 crates in all).
- **AccessKit adds on Linux:** accesskit_winit, accesskit_unix, accesskit_atspi_common,
  accesskit_consumer, atspi 0.29 (+ -common, -proxies), phf ×4, siphasher, hashbrown 0.16. Stock
  egui-winit adds the 11 Wayland crates as well.
- **AccessKit adds on Windows:** accesskit_windows, accesskit_consumer 0.35, the windows 0.62
  family (10 crates) and static_assertions.

| License | Crates |
|---|---|
| MIT OR Apache-2.0 (and Apache-2.0 OR MIT, MIT/Apache-2.0) | egui, egui-winit, egui_glow, epaint, emath, ecolor, accesskit*, ahash, either, euclid, font-types, guillotiere, itertools, lock_api, num-traits, parking_lot*, polycool, profiling, read-fonts, skrifa, smallvec, color, fearless_simd, kurbo, linebender_resource_handle, nohash-hasher, peniko, vello_*, web-time, unicode-segmentation, uuid, once_cell, atspi 0.29*, windows 0.62*, phf*, siphasher, static_assertions, downcast-rs, scoped-tls |
| MIT | harfrust, memoffset, glutin-winit, quick-xml, wayland-* and smithay-client-toolkit (stock AccessKit only) |
| Apache-2.0 | glutin, glutin_egl_sys, glutin_glx_sys, glutin_wgl_sys, unicode-general-category, accesskit_winit |
| MIT OR Apache-2.0 OR Zlib | glow, bytemuck_derive |
| Zlib | foldhash |
| BSD-2-Clause OR Apache-2.0 OR MIT | zerocopy |
| Apache-2.0 OR GPL-2.0-only | self_cell (taken as Apache-2.0) |

- **`cargo deny check` on the copy, every feature on** (the repo's `deny.toml`): "advisories ok,
  bans ok, licenses ok, sources ok". The only new warnings are AccessKit's duplicates (§7).
- **With `settings` + `settings-cpu` only:** no warnings at all.
- **No new license** needs allowing.

## What ran where, and what was cleaned up

- **Host (macOS):** `cargo tree`, `cargo metadata` and `cargo deny` on the copy.
- **Docker `catav-t9`:** every build, with the named volumes `catav-registry` and `catav-target`:
  arm64 natively, x86-64 Linux with the cross gcc, Windows with mingw. Each build checked the
  sources' sha256 against the host's, and it was in step every time.
- **Linux and Wine runs:** as in §3.
- **The Docker VM's disk was full** (0 bytes free) at the start. To make room, 127 superseded test
  executables (5.9 GB) in `catav-target`'s `debug/deps` were deleted: the older-hash copies of each
  test binary, keeping the newest. Rebuilt on demand.
- **Removed afterwards:**
  - every file the spike's builds added to `catav-target` (3.2 GB);
  - the crate sources it extracted into `~/.cargo/registry/src` (0.8 GB);
  - its binaries in `/tmp`.
- **Kept:** the copy, the patch, the logs and the screenshots in `/tmp/egui-spike/`.
