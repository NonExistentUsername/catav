//! The window host: each of the app's windows ([`Surface`]) is a plain winit
//! window on the app's one loop, with its own egui context and a softbuffer surface the CPU
//! raster paints (X11 `PutImage`, Windows GDI). It is made when it opens and dropped whole when
//! it closes, so Settings closed costs the loop nothing: no context, no fonts, no timers.
//!
//! - **Routing** ([`route_event`]): a window's events go to the open window with its id; else
//!   to the cat's window if it is the cat's (Linux); else nowhere. A closed window's late
//!   `Destroyed` thus reaches nobody: the cat's presenter would read it as its own close, and
//!   quit.
//! - **Opening** ([`UiWindow::open`]): the window is made hidden, its first frame painted, then
//!   shown (a hidden Windows window gets no `WM_PAINT`), centred on the cat's display.
//!   [`Windows::open_or_raise`] then raises it through [`Raise`], the only way the host brings a
//!   window forward (on Windows winit's `focus_window` injects an Alt press that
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

mod placement;
mod routing;
mod theme;

pub use placement::{centred, popover_origin};
pub use routing::{CatWindow, Routed, Windows, route_event};
pub use theme::system_theme;

use super::fonts::{self, FontSource};
use super::painter::{Counts, Painted, Painter, Pass};
use super::{Action, Model, Surface, View};
use crate::place::Display;
use crate::png::Shot;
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
    /// would read it as a key. A tray click leaves the process the right to the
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
