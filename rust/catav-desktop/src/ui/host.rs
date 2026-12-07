//! The window host (spike §2, §7): each of the app's windows ([`Surface`]) is a plain winit
//! window on the app's one loop, with its own egui context and a softbuffer surface the CPU
//! raster paints (X11 `PutImage`, Windows GDI). It is made when it opens and dropped whole when
//! it closes, so Settings closed costs the loop nothing: no context, no fonts, no timers.
//!
//! - **Routing** ([`route_event`]): a window's events go to the open window with its id; else
//!   to the cat's window if it is the cat's (Linux); else nowhere. A closed window's late
//!   `Destroyed` thus reaches nobody: the cat's presenter would read it as its own close, and
//!   quit (Review Focus 1).
//! - **Opening** ([`UiWindow::open`]): the window is made hidden, its first frame painted, then
//!   shown (a hidden Windows window gets no `WM_PAINT`), centred on the cat's display.
//!   [`Windows::open_or_raise`] then raises it through [`Raise`], the only way the host brings a
//!   window forward (Review Focus 2: on Windows winit's `focus_window` injects an Alt press that
//!   the key reader would read). Opened again while open (the tray's Settings…, a second
//!   launch), the raise restores a minimized window and focuses it. On first open, Windows'
//!   `SetForegroundWindow` takes effect; on X11 the raise does nothing yet (winit's focus waits
//!   until the window is mapped): the window manager's policy for a new window gives it the
//!   focus, helped by a tray click's activation token where the window manager asks for one.
//! - **Painting** ([`Painter`]): input marks the window due, and it paints once at the loop's
//!   turn ([`Windows::paint_if_due`]), as do egui's own repaints (`repaint_delay`), at most 60 a
//!   second, folded into the loop's `WaitUntil` through [`Windows::due`]; the OS's
//!   `RedrawRequested` paints at once. Untouched, a window doesn't paint at all. A playing cat
//!   pane's frames are due at its own rate, and only its changed pixels are copied and
//!   presented (`present_with_damage`).
//! - **A popover** (a view's [`View::popover`], the statistics): no frame, always on top, not in
//!   the taskbar; opened at the place given ([`popover_origin`]: next to the tray icon, in the
//!   work area), and closed when it loses the focus ([`Blur`]), as a popover is.
//! - **Away** (unfocused, or covered whole where the OS says: X11): the window's cat pane rests,
//!   holding its frame, until the window is back ([`Painter::rest`]).
//! - **Paste chords** ([`is_paste`]: Ctrl+V, Shift+Insert, the Paste key) never reach
//!   egui-winit, which would read the clipboard for them: nothing in these windows takes a paste.
//! - **Look:** the [`Model`]'s theme ([`system_theme`]: Windows' setting; on Linux the XDG
//!   portal's `color-scheme`, else light). Linux: `WM_CLASS` ("catav", "Catav") and the tray's
//!   glyph as the icon, as the cat's window; a tray click's XDG activation token, if any, lets
//!   it take the focus where a window manager asks for one.

use super::fonts::{self, FontSource};
use super::painter::{Counts, Painted, Painter, Pass};
use super::{Action, Model, Surface, View};
use crate::place::{Display, margin};
use crate::png::Shot;
use crate::tray::Anchor;
use catav_draw::raster::PixelRect;
use egui::ViewportId;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Icon, Window, WindowId, WindowLevel};

/// egui's texture size limit: its font atlas is this wide (egui's default).
const MAX_TEXTURE_SIDE: usize = 2048;
/// The window icon's size in pixels (the tray's glyph).
const ICON_SIZE: u32 = 64;

/// What a window's event or paint asks of the app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Keep,
    /// The window is closed (its close button, Alt+F4, the window manager, or its view).
    Close,
}

/// Why a window couldn't open.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UiError(String);

impl UiError {
    pub fn new(why: impl Into<String>) -> UiError {
        UiError(why.into())
    }
}

impl std::fmt::Display for UiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// An open window, as [`Windows`] drives it ([`UiWindow`]).
pub trait Host {
    fn id(&self) -> WindowId;

    /// An event of this window: what its view asked for, and whether it closed.
    fn window_event(
        &mut self,
        event: &WindowEvent,
        model: &dyn Fn() -> Model,
    ) -> (Vec<Action>, Outcome);

    /// When it next paints without the OS asking: input waiting, egui's repaint, the view's.
    fn due(&self) -> Option<Instant>;

    /// Paints if that time has come by `now`; `model` makes the app's model, only for a pass.
    fn paint_if_due(&mut self, now: Instant, model: &dyn Fn() -> Model) -> (Vec<Action>, Outcome);

    /// What the app shows it changed without input to the window (a chord the recorder took): a
    /// pass is due at the loop's turn. Nothing by default.
    fn wake(&mut self) {}
}

/// Brings an open window to the front, with the keyboard: the only way the host raises one
/// (opened, or opened again while open).
pub trait Raise<W> {
    fn raise(&mut self, window: &W);
}

/// The OS's raise for the app's windows.
pub struct OsRaise;

#[cfg(windows)]
impl Raise<UiWindow> for OsRaise {
    /// Restored if minimized, then `SetForegroundWindow`; never winit's `focus_window`, which
    /// sends a synthetic Alt press (`SendInput`) when the window isn't in front, and Raw Input
    /// would read it as a key (spike §7). A tray click leaves the process the right to the
    /// foreground; without it, Windows flashes the taskbar button instead.
    fn raise(&mut self, window: &UiWindow) {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
        if window.window.is_minimized() == Some(true) {
            window.window.set_minimized(false);
        }
        if let Ok(RawWindowHandle::Win32(h)) = window.window.window_handle().map(|h| h.as_raw()) {
            // SAFETY: our own live window's handle.
            let _ = unsafe { SetForegroundWindow(HWND(h.hwnd.get() as *mut _)) };
        }
    }
}

#[cfg(target_os = "linux")]
impl Raise<UiWindow> for OsRaise {
    /// `_NET_ACTIVE_WINDOW`, which restores and focuses: for a minimized window through winit's
    /// `set_minimized(false)`, which sends it as is; else through winit's focus, which sends it
    /// only for a mapped window it doesn't take to be iconic (so not on first open, before the
    /// map: the window manager's own policy places the focus then). X11 injects no key. Window
    /// managers with focus-stealing prevention may only mark the window urgent unless it was
    /// made with a tray click's activation token.
    fn raise(&mut self, window: &UiWindow) {
        if window.window.is_minimized() == Some(true) {
            window.window.set_minimized(false);
        } else {
            window.window.focus_window();
        }
    }
}

/// Whether a key event is a paste chord as egui-winit reads one (its `is_paste_command`, on the
/// key egui names from the logical key, else from the physical one, as for a layout without
/// Latin letters): the Paste key, Ctrl+V, Shift+Insert (egui-winit's on Windows; dropped on
/// Linux too, where it has none). `modifiers`: egui's, as the window's events left them.
/// egui-winit would read the clipboard for it, and nothing in these windows takes a paste.
pub fn is_paste(
    modifiers: egui::Modifiers,
    logical: &winit::keyboard::Key,
    physical: winit::keyboard::PhysicalKey,
) -> bool {
    use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
    #[derive(PartialEq)]
    enum Which {
        Paste,
        Insert,
        V,
        Other,
    }
    // egui-winit's key: the logical one where egui has a name for it (any named key but Paste
    // and Insert falls back here: dropping more can't read the clipboard).
    let logical = match logical {
        Key::Named(NamedKey::Paste) => Some(Which::Paste),
        Key::Named(NamedKey::Insert) => Some(Which::Insert),
        Key::Character(text) => egui::Key::from_name(text).map(|k| {
            if k == egui::Key::V {
                Which::V
            } else {
                Which::Other
            }
        }),
        _ => None,
    };
    let key = logical.or(match physical {
        PhysicalKey::Code(KeyCode::Paste) => Some(Which::Paste),
        PhysicalKey::Code(KeyCode::Insert) => Some(Which::Insert),
        PhysicalKey::Code(KeyCode::KeyV) => Some(Which::V),
        _ => None,
    });
    match key {
        Some(Which::Paste) => true,
        Some(Which::V) => modifiers.command,
        Some(Which::Insert) => modifiers.shift,
        _ => false,
    }
}

/// A popover's focus: it closes when it loses it, but not before it has had it (a window
/// manager may say "unfocused" while the window is still opening, and the window may never get
/// the focus at all).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Blur {
    focused: bool,
}

impl Blur {
    /// `event` lost the focus the popover had.
    pub fn lost(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::Focused(true) => {
                self.focused = true;
                false
            }
            WindowEvent::Focused(false) => std::mem::take(&mut self.focused),
            _ => false,
        }
    }
}

/// Live egui contexts: one per open window.
static CONTEXTS: AtomicUsize = AtomicUsize::new(0);

/// How many windows' egui contexts are alive (none while every window is closed).
pub fn contexts_alive() -> usize {
    CONTEXTS.load(Ordering::Relaxed)
}

/// Where and how a window opens.
#[derive(Clone, Default, Debug)]
pub struct Place {
    /// The display it is centred on (the cat's), unless `at` says.
    pub near: Option<Display>,
    /// Its top-left corner, if not centred (a popover's: [`popover_origin`]).
    pub at: Option<(i32, i32)>,
    /// A tray click's XDG activation token (Linux), for the focus.
    pub activation: Option<String>,
}

/// One open window: its winit window, egui's input from it, the painter (its view, egui
/// context and frame) and the surface it is shown through.
pub struct UiWindow {
    surface: Surface,
    /// Holds the window: dropped before it.
    pixels: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    window: Rc<Window>,
    state: egui_winit::State,
    painter: Painter,
    /// Whether the window was minimized, and when that was asked (on X11 a round trip to the
    /// server: asked at each pass, and at most once a second between a pane's frames).
    minimized: bool,
    minimized_at: Option<Instant>,
    /// softbuffer's buffer size.
    buffer: [u32; 2],
    /// A present failed and said so (once).
    failed: bool,
    /// A popover's focus (`None`: a window that stays).
    blur: Option<Blur>,
    /// The size in points the window was asked to have (its view's).
    points: (f32, f32),
    /// Whether the window has the focus, and is covered whole (where the OS says: X11), as its
    /// last events said: a cat pane rests while it hasn't, or is.
    focused: bool,
    occluded: bool,
}

impl UiWindow {
    /// The `surface` window showing `view`: made hidden, its first frame painted from `model`,
    /// then shown; centred on `near` (the cat's display); its text in the system's UI face
    /// (`fonts`) over the bundled ones; `activation` a tray click's XDG activation token
    /// (Linux). `at`: its top-left corner, if not centred (a popover's place). Not yet raised: [`Windows::open_or_raise`] does that. An error, never a panic,
    /// if the OS gives no window or surface.
    pub fn open(
        event_loop: &ActiveEventLoop,
        surface: Surface,
        view: Box<dyn View>,
        model: &Model,
        fonts: Option<FontSource>,
        place: Place,
    ) -> Result<UiWindow, UiError> {
        let Place {
            near,
            at,
            activation,
        } = place;
        let (w, h) = view.size();
        let popover = view.popover();
        let icon = Icon::from_rgba(crate::tray::icon_rgba(ICON_SIZE), ICON_SIZE, ICON_SIZE).ok();
        let mut attributes = Window::default_attributes()
            .with_title(view.title())
            .with_inner_size(LogicalSize::new(w, h))
            // A popover has no frame to drag; it is the app that sizes it as its view changes.
            .with_resizable(popover)
            .with_visible(false)
            .with_window_icon(icon.clone());
        let spot = at.or_else(|| near.as_ref().map(|display| centred(display, (w, h))));
        if let Some((x, y)) = spot {
            attributes = attributes.with_position(PhysicalPosition::new(x, y));
        }
        if popover {
            attributes = attributes
                .with_decorations(false)
                .with_window_level(WindowLevel::AlwaysOnTop);
        }
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attributes = attributes
                .with_taskbar_icon(icon)
                .with_skip_taskbar(popover);
            let _ = activation;
        }
        #[cfg(target_os = "linux")]
        {
            use winit::platform::startup_notify::WindowAttributesExtStartupNotify;
            use winit::platform::x11::WindowAttributesExtX11;
            attributes = attributes.with_name("Catav", "catav");
            if popover {
                use winit::platform::x11::WindowType;
                attributes = attributes.with_x11_window_type(vec![WindowType::Utility]);
            }
            if let Some(token) = activation {
                let token = winit::window::ActivationToken::from_raw(token);
                attributes = attributes.with_activation_token(token);
            }
        }
        let error = |what: &str, e: &dyn std::fmt::Display| UiError::new(format!("{what}: {e}"));
        let window = event_loop
            .create_window(attributes)
            .map_err(|e| error("the window", &e))?;
        let window = Rc::new(window);
        let context =
            softbuffer::Context::new(window.clone()).map_err(|e| error("softbuffer", &e))?;
        let pixels = softbuffer::Surface::new(&context, window.clone())
            .map_err(|e| error("softbuffer", &e))?;
        let painter = Painter::new(view, fonts::definitions(fonts));
        let state = egui_winit::State::new(
            painter.ctx().clone(),
            ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            None,
            Some(MAX_TEXTURE_SIDE),
        );
        CONTEXTS.fetch_add(1, Ordering::Relaxed);
        let mut ui = UiWindow {
            surface,
            pixels,
            window,
            state,
            painter,
            minimized: false,
            minimized_at: None,
            buffer: [0, 0],
            failed: false,
            blur: popover.then(Blur::default),
            points: (w, h),
            focused: true,
            occluded: false,
        };
        // Nothing to act on yet: no input has come.
        let _ = ui.paint(model);
        ui.window.set_visible(true);
        ui.window.request_redraw();
        // Shown without the focus (Windows refused it the foreground; X11 hands it at the map,
        // where winit says it again), its cat rests from its first frame until it has it.
        ui.focused = ui.window.has_focus();
        ui.painter.rest(!ui.focused, Instant::now());
        Ok(ui)
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    /// Its winit window (the tests minimize it).
    pub fn window(&self) -> &Window {
        &self.window
    }

    /// The window for the probe's log: its OS id.
    pub fn describe(&self) -> String {
        match self.window.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Xlib(h)) => format!("window {:#x}", h.window),
            Ok(RawWindowHandle::Xcb(h)) => format!("window {:#x}", h.window.get()),
            Ok(RawWindowHandle::Win32(h)) => format!("window {:#x}", h.hwnd.get()),
            _ => "window".to_string(),
        }
    }

    /// The pixels last painted.
    pub fn screenshot(&self) -> Shot {
        let frame = self.painter.frame();
        Shot {
            width: frame.width(),
            height: frame.height(),
            rgba: frame.data().to_vec(),
        }
    }

    /// How many passes and cat pane frames it painted (the probe's count).
    pub fn counts(&self) -> Counts {
        self.painter.counts()
    }

    /// Shows its view's page `name` (the probe's screenshots), painted at the loop's turn.
    pub fn show_page(&mut self, name: &str) -> bool {
        let shown = self.painter.view_mut().show_page(name);
        if shown {
            self.painter.wake(Instant::now());
        }
        shown
    }

    /// The window's size in pixels at `now`; none while minimized (nothing to show). Whether
    /// it is minimized is asked again if `fresh` or a second has passed.
    fn size(&mut self, now: Instant, fresh: bool) -> [u32; 2] {
        let stale = self
            .minimized_at
            .is_none_or(|at| now >= at + Duration::from_secs(1));
        if fresh || stale {
            self.minimized = self.window.is_minimized() == Some(true);
            self.minimized_at = Some(now);
        }
        if self.minimized {
            return [0, 0];
        }
        let size = self.window.inner_size();
        [size.width, size.height]
    }

    /// A pass now: egui lays the view out from `model` (with the input since the last), the
    /// raster paints it, softbuffer shows it. What the view asked for.
    fn paint(&mut self, model: &Model) -> (Vec<Action>, Outcome) {
        let now = Instant::now();
        let raw = self.state.take_egui_input(&self.window);
        let size = self.size(now, true);
        let pass = self.painter.paint(raw, size, model, now);
        self.finish(pass, size)
    }

    /// After a paint: egui's output to the OS (the cursor), what it painted shown, and whether
    /// its view asked to close.
    fn finish(&mut self, pass: Pass, size: [u32; 2]) -> (Vec<Action>, Outcome) {
        // The view's size changed (the statistics' notices): the window follows, repainted when
        // the OS says it was resized.
        let points = self.painter.view_mut().size();
        if points != self.points {
            self.points = points;
            let _ = self
                .window
                .request_inner_size(LogicalSize::new(points.0, points.1));
        }
        if let Some(platform) = pass.platform {
            self.state.handle_platform_output(&self.window, platform);
        }
        match pass.painted {
            Painted::Whole => self.present(size, None),
            Painted::Rect(rect) => self.present(size, Some(rect)),
            Painted::Nothing => {}
        }
        let mut actions = pass.actions;
        let close = actions.contains(&Action::Close);
        actions.retain(|a| *a != Action::Close);
        (actions, if close { Outcome::Close } else { Outcome::Keep })
    }

    /// The frame through softbuffer (0RGB words): all of it, or only `damage` when the buffer
    /// still holds the last frame (softbuffer's age), presented as that damage.
    fn present(&mut self, size: [u32; 2], damage: Option<PixelRect>) {
        let (Some(w), Some(h)) = (NonZeroU32::new(size[0]), NonZeroU32::new(size[1])) else {
            return;
        };
        let frame = self.painter.frame();
        let shown = (|| {
            if self.buffer != size {
                self.pixels.resize(w, h).map_err(|e| e.to_string())?;
                self.buffer = size;
            }
            let mut buffer = self.pixels.buffer_mut().map_err(|e| e.to_string())?;
            let width = size[0] as usize;
            let rect = damage
                .filter(|_| buffer.age() != 0)
                .and_then(|r| r.clip(0, 0, size[0] as i32, size[1] as i32));
            let Some(r) = rect else {
                for (out, p) in buffer.iter_mut().zip(frame.data().chunks_exact(4)) {
                    *out = u32::from_be_bytes([0, p[0], p[1], p[2]]);
                }
                return buffer.present().map_err(|e| e.to_string());
            };
            let (x0, x1) = (r.x0 as usize, r.x1 as usize);
            for y in r.y0 as usize..r.y1 as usize {
                let row = &mut buffer[y * width + x0..y * width + x1];
                let pixels = &frame.data()[(y * width + x0) * 4..(y * width + x1) * 4];
                for (out, p) in row.iter_mut().zip(pixels.chunks_exact(4)) {
                    *out = u32::from_be_bytes([0, p[0], p[1], p[2]]);
                }
            }
            let (Some(rw), Some(rh)) = (
                NonZeroU32::new((r.x1 - r.x0) as u32),
                NonZeroU32::new((r.y1 - r.y0) as u32),
            ) else {
                return Ok(());
            };
            let rect = softbuffer::Rect {
                x: r.x0 as u32,
                y: r.y0 as u32,
                width: rw,
                height: rh,
            };
            buffer
                .present_with_damage(&[rect])
                .map_err(|e| e.to_string())
        })();
        if let Err(e) = shown
            && !std::mem::replace(&mut self.failed, true)
        {
            eprintln!(
                "catav-desktop: the {} window's pixels: {e}",
                self.surface.name()
            );
        }
    }
}

impl Host for UiWindow {
    fn id(&self) -> WindowId {
        UiWindow::id(self)
    }

    fn window_event(
        &mut self,
        event: &WindowEvent,
        model: &dyn Fn() -> Model,
    ) -> (Vec<Action>, Outcome) {
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                return (vec![], Outcome::Close);
            }
            // The OS lost the pixels (shown, uncovered): at once (on Windows a modal move or
            // size loop holds the loop's turn).
            WindowEvent::RedrawRequested => return self.paint(&model()),
            _ => {}
        }
        if self.blur.as_mut().is_some_and(|b| b.lost(event)) {
            return (vec![], Outcome::Close);
        }
        // A paste chord never reaches egui-winit, which would read the clipboard for it (on
        // Linux the X selection, on this thread: up to 4 s if its owner is slow), what's there
        // the person's (a password, perhaps); nothing in these windows takes a paste. The cat's
        // keys don't come from here (Raw Input, evdev).
        if let WindowEvent::KeyboardInput { event: key, .. } = event
            && is_paste(
                self.state.egui_input().modifiers,
                &key.logical_key,
                key.physical_key,
            )
        {
            return (vec![], Outcome::Keep);
        }
        // Unfocused or covered, a cat pane rests (holds its frame, asks for none); back, it
        // plays on.
        match *event {
            WindowEvent::Focused(focused) => self.focused = focused,
            WindowEvent::Occluded(occluded) => self.occluded = occluded,
            _ => {}
        }
        if matches!(event, WindowEvent::Focused(_) | WindowEvent::Occluded(_)) {
            self.painter
                .rest(!self.focused || self.occluded, Instant::now());
        }
        if self.state.on_window_event(&self.window, event).repaint {
            self.painter.wake(Instant::now());
        }
        (vec![], Outcome::Keep)
    }

    fn due(&self) -> Option<Instant> {
        self.painter.due(Instant::now())
    }

    fn paint_if_due(&mut self, now: Instant, model: &dyn Fn() -> Model) -> (Vec<Action>, Outcome) {
        if self.painter.due(now).is_none_or(|at| at > now) {
            return (vec![], Outcome::Keep);
        }
        // A pass asks the OS afresh whether the window is minimized.
        let pass = self.painter.pass_due().is_some_and(|at| at <= now);
        let size = self.size(now, pass);
        let (state, window) = (&mut self.state, &self.window);
        let pass = self
            .painter
            .paint_if_due(now, || state.take_egui_input(window), size, model);
        self.finish(pass, size)
    }

    fn wake(&mut self) {
        self.painter.wake(Instant::now());
    }
}

impl Drop for UiWindow {
    fn drop(&mut self) {
        CONTEXTS.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The app's open windows: at most one of each [`Surface`].
pub struct Windows<W = UiWindow> {
    open: Vec<(Surface, W)>,
}

impl<W> Default for Windows<W> {
    fn default() -> Windows<W> {
        Windows { open: vec![] }
    }
}

impl<W: Host> Windows<W> {
    /// None open.
    pub fn new() -> Windows<W> {
        Windows::default()
    }

    pub fn is_open(&self, surface: Surface) -> bool {
        self.get(surface).is_some()
    }

    /// None is open.
    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    pub fn get(&self, surface: Surface) -> Option<&W> {
        self.open
            .iter()
            .find(|(s, _)| *s == surface)
            .map(|(_, w)| w)
    }

    pub fn get_mut(&mut self, surface: Surface) -> Option<&mut W> {
        self.open
            .iter_mut()
            .find(|(s, _)| *s == surface)
            .map(|(_, w)| w)
    }

    /// Opens `surface`'s window (`open` makes it, painted and shown) and raises it; or raises it
    /// if it is open. Either way through `raise`, the only way a window comes to the front.
    pub fn open_or_raise(
        &mut self,
        surface: Surface,
        open: impl FnOnce() -> Result<W, UiError>,
        raise: &mut dyn Raise<W>,
    ) -> Result<(), UiError> {
        if let Some(window) = self.get(surface) {
            raise.raise(window);
            return Ok(());
        }
        let window = open()?;
        raise.raise(&window);
        self.open.push((surface, window));
        Ok(())
    }

    /// The event of the window `id`, if it is an open one's: its surface and what its view
    /// asked for; the window dropped if the event closed it. `None`: not ours.
    pub fn route(
        &mut self,
        id: WindowId,
        event: &WindowEvent,
        model: &dyn Fn() -> Model,
    ) -> Option<(Surface, Vec<Action>)> {
        let i = self.open.iter().position(|(_, w)| w.id() == id)?;
        let (surface, window) = &mut self.open[i];
        let surface = *surface;
        let (actions, outcome) = window.window_event(event, model);
        if outcome == Outcome::Close {
            self.open.remove(i);
        }
        Some((surface, actions))
    }

    /// `surface`'s window, if open, lays out again at the loop's turn ([`Host::wake`]).
    pub fn wake(&mut self, surface: Surface) {
        if let Some(window) = self.get_mut(surface) {
            window.wake();
        }
    }

    /// Closes `surface`'s window, if open: dropped whole.
    pub fn close(&mut self, surface: Surface) {
        self.open.retain(|(s, _)| *s != surface);
    }

    /// When the loop must wake for a window's paint; `None` when none is due (none open).
    pub fn due(&self) -> Option<Instant> {
        self.open.iter().filter_map(|(_, w)| w.due()).min()
    }

    /// Paints the windows due by `now` (`model` makes the app's model for a pass): what their
    /// views asked for; a window whose view asked to close is dropped.
    pub fn paint_if_due(
        &mut self,
        now: Instant,
        model: &dyn Fn() -> Model,
    ) -> Vec<(Surface, Vec<Action>)> {
        let mut asked = vec![];
        self.open.retain_mut(|(surface, window)| {
            let (actions, outcome) = window.paint_if_due(now, model);
            if !actions.is_empty() {
                asked.push((*surface, actions));
            }
            outcome == Outcome::Keep
        });
        asked
    }
}

/// The cat's window as the loop routes to it: Linux's presenter (Windows' cat window isn't
/// winit's, and gets its messages in its own window procedure).
pub trait CatWindow {
    fn id(&self) -> WindowId;
    fn window_event(&mut self, event: &WindowEvent);
}

/// Where a window's event went.
#[derive(Clone, PartialEq, Debug)]
pub enum Routed {
    /// To an open window of the app's: what its view asked for.
    Ui(Surface, Vec<Action>),
    /// To the cat's window.
    Cat,
    /// To nobody: a closed window's late events (`Destroyed` after it was dropped).
    Nobody,
}

/// The event of the window `id` to that window: an open one of `windows`, else `cat` if it is
/// the cat's window, else nobody.
pub fn route_event<W: Host>(
    windows: &mut Windows<W>,
    cat: Option<&mut dyn CatWindow>,
    id: WindowId,
    event: &WindowEvent,
    model: &dyn Fn() -> Model,
) -> Routed {
    if let Some((surface, actions)) = windows.route(id, event, model) {
        return Routed::Ui(surface, actions);
    }
    match cat {
        Some(cat) if cat.id() == id => {
            cat.window_event(event);
            Routed::Cat
        }
        _ => Routed::Nobody,
    }
}

/// Where a window of `size` points opens on `display`: centred on its work area at its scale,
/// its top-left corner on the work area when it is larger.
pub fn centred(display: &Display, size: (f32, f32)) -> (i32, i32) {
    let px = |v: f32| (f64::from(v) * display.scale).round() as i64;
    let work = display.work;
    let at = |start: i32, room: u32, length: i64| {
        (i64::from(start) + ((i64::from(room) - length) / 2).max(0)) as i32
    };
    (
        at(work.x, work.width, px(size.0)),
        at(work.y, work.height, px(size.1)),
    )
}

/// Where a popover of `size` points opens (its top-left corner), in the work area of the display
/// the tray icon is on:
/// - with the icon's `anchor`: centred on it, below it if it is in the upper half of the work
///   area (a top panel), above it otherwise (a taskbar), a few points off it; kept inside the
///   work area;
/// - without (a panel that gives no position): in the top-right corner of `near` (the cat's
///   display), `place::margin` from the edges, as the Mac's menu bar popover is at the right of
///   the bar; `None` if there is no display to say.
pub fn popover_origin(
    anchor: Option<Anchor>,
    size: (f32, f32),
    displays: &[Display],
    near: Option<&Display>,
) -> Option<(i32, i32)> {
    let on = anchor.and_then(|a| {
        let (cx, cy) = (
            i64::from(a.x) + i64::from(a.width) / 2,
            i64::from(a.y) + i64::from(a.height) / 2,
        );
        displays.iter().find(|d| d.frame.contains(cx, cy))
    });
    let display = on.or(near).or_else(|| displays.first())?;
    let px = |v: f32| (f64::from(v) * display.scale).round() as i64;
    let (w, h) = (px(size.0), px(size.1));
    let work = display.work;
    let (left, top) = (i64::from(work.x), i64::from(work.y));
    let (right, bottom) = (left + i64::from(work.width), top + i64::from(work.height));
    let (x, y) = match anchor.filter(|_| on.is_some()) {
        Some(a) => {
            let gap = px(6.0);
            let (a_x, a_y) = (i64::from(a.x), i64::from(a.y));
            let (a_w, a_h) = (i64::from(a.width), i64::from(a.height));
            let x = a_x + a_w / 2 - w / 2;
            let below = a_y + a_h / 2 < (top + bottom) / 2;
            let y = if below {
                a_y + a_h + gap
            } else {
                a_y - h - gap
            };
            (x, y)
        }
        None => {
            let margin = i64::from(margin(display.scale));
            (right - w - margin, top + margin)
        }
    };
    // Inside the work area; its top-left corner if the popover is larger.
    let inside = |v: i64, lo: i64, hi: i64, length: i64| v.min(hi - length).max(lo);
    Some((
        inside(x, left, right, w) as i32,
        inside(y, top, bottom, h) as i32,
    ))
}

/// Light or dark, as the system says: Windows' app mode; on Linux the XDG desktop portal's
/// `org.freedesktop.appearance` `color-scheme` (1 prefers dark), asked when a window opens;
/// light when it doesn't say.
pub fn system_theme(event_loop: &ActiveEventLoop) -> egui::Theme {
    #[cfg(windows)]
    let dark = event_loop.system_theme() == Some(winit::window::Theme::Dark);
    #[cfg(target_os = "linux")]
    let dark = {
        let _ = event_loop;
        portal::color_scheme() == Some(1)
    };
    if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    }
}

#[cfg(target_os = "linux")]
mod portal {
    use std::time::Duration;
    use zbus::zvariant::{OwnedValue, Value};

    const DESKTOP: &str = "org.freedesktop.portal.Desktop";
    /// The longest the portal may take to answer (the loop, and the cat, wait for it).
    const CALL_TIMEOUT: Duration = Duration::from_millis(300);

    /// The portal's `color-scheme`: 0 no preference, 1 dark, 2 light. `None` without a session
    /// bus or a running portal (it isn't started for this: Settings would wait for it), or if
    /// it doesn't say.
    pub fn color_scheme() -> Option<u32> {
        let bus = zbus::blocking::connection::Builder::session()
            .and_then(|b| b.method_timeout(CALL_TIMEOUT).build())
            .ok()?;
        let dbus = zbus::blocking::fdo::DBusProxy::new(&bus).ok()?;
        let name = zbus::names::BusName::try_from(DESKTOP).ok()?;
        if !dbus.name_has_owner(name).ok()? {
            return None;
        }
        let read = |method: &str| {
            let reply = bus
                .call_method(
                    Some(DESKTOP),
                    "/org/freedesktop/portal/desktop",
                    Some("org.freedesktop.portal.Settings"),
                    method,
                    &("org.freedesktop.appearance", "color-scheme"),
                )
                .ok()?;
            let value: OwnedValue = reply.body().deserialize().ok()?;
            scheme(&value)
        };
        // `ReadOne` (portal version 2); older portals have only `Read`, its answer wrapped once
        // more.
        read("ReadOne").or_else(|| read("Read"))
    }

    fn scheme(value: &Value) -> Option<u32> {
        match value {
            Value::U32(n) => Some(*n),
            Value::Value(inner) => scheme(inner),
            _ => None,
        }
    }
}
