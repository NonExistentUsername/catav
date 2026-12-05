//! The cat's window on Linux: an X11 client everywhere (XWayland on GNOME and Plasma Wayland,
//! which keep X11 clients on top and let them place themselves).
//!
//! - **Window:** winit's, transparent, so it has a 32-bit TrueColor (ARGB) visual; undecorated,
//!   a utility window, with `_NET_WM_STATE` `ABOVE`, `STICKY`, `SKIP_TASKBAR` and `SKIP_PAGER`
//!   and `_NET_WM_DESKTOP` all desktops, set on the property before it is mapped (EWMH: the
//!   window manager reads them at map time). It never takes the keyboard focus: `WM_HINTS`
//!   input is False (winit sets no `WM_HINTS`, which window managers read as True, so a click
//!   on the head would take the person's typing) and `_NET_WM_USER_TIME` is 0 (don't focus on
//!   map). Our connection is synced before winit maps the window on its own.
//! - **Drawing:** softbuffer's X11 backend (MIT-SHM `PutImage` of the damaged rects). Its
//!   buffer's top byte reaches the server as alpha on a depth-32 window: Task 6's spike under
//!   Xvfb read back every pixel, alpha and colour, exactly. The buffer keeps the last frame
//!   (age 1), so only the damage is copied in.
//! - **Input:** the SHAPE input region is the head and back (x11rb, on a connection of our
//!   own; X resources are the server's), so clicks elsewhere pass through. The pointer is
//!   `QueryPointer` once a frame (none over Wayland windows). Alt-press on the cat drags the
//!   window: the press's implicit grab sends the moves here until the release (a scale change on
//!   the way rescales the grip). Window managers that take Alt-drag themselves (Xfce, KDE,
//!   Cinnamon) move it as any window: a move that isn't ours is [`Signal::Moved`], with whether a
//!   button and Alt were held as it came (only then is it the person's).
//! - **Displays:** winit's monitors (RandR outputs: their names, which the ids hash), each less
//!   the window manager's `_NET_WORKAREA`, read on our connection.

use super::{Failures, PointerState, Presenter, Signal};
use crate::pixels::{bgra_to_rgba, copy_argb, damage_rects};
use crate::place::{Display, ScreenRect, display_id, rescale_offset, work_area};
use crate::png::Shot;
use crate::ui::host::CatWindow;
use catav_draw::raster::{Damage, PixelRect};
use softbuffer::{Context, Surface};
use std::num::NonZeroU32;
use std::rc::Rc;
use tiny_skia::Pixmap;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::platform::x11::{WindowAttributesExtX11, WindowType};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowId, WindowLevel};
use x11rb::connection::Connection;
use x11rb::properties::WmHints;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    AtomEnum, ClipOrdering, ConnectionExt as _, ImageFormat, ImageOrder, KeyButMask, PropMode,
    Rectangle,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// The cat's X11 window, its softbuffer surface and our own connection to the server.
pub struct X11Presenter {
    window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
    conn: RustConnection,
    /// The X screen of `conn` the window is on.
    screen: usize,
    xid: u32,
    size: (u32, u32),
    depth: u8,
    visual: u32,
    /// While Alt-dragging: the pointer's offset from the window's top-left corner.
    drag: Option<(i32, i32)>,
    /// The scale winit last said (the drag's grip is rescaled from it).
    scale: f64,
    /// Where we last put the window (a move elsewhere is the window manager's).
    placed: (i32, i32),
    signals: Vec<Signal>,
    failures: Failures,
}

fn x_err(what: &str) -> impl Fn(&dyn std::fmt::Display) -> String + '_ {
    move |e| format!("{what}: {e}")
}

impl X11Presenter {
    /// The displays before there is a window: winit's monitors, each less the window manager's
    /// work area (on a connection of its own).
    pub fn start_displays(event_loop: &ActiveEventLoop) -> Vec<Display> {
        let workarea = x11rb::connect(None)
            .ok()
            .and_then(|(conn, screen)| net_workarea(&conn, screen));
        displays_of(
            event_loop.available_monitors(),
            event_loop.primary_monitor(),
            workarea,
        )
    }

    /// The window, `size` pixels with its top-left corner at `at`, mapped above the others
    /// unless it starts hidden (`visible` false).
    pub fn new(
        event_loop: &ActiveEventLoop,
        size: (u32, u32),
        at: (i32, i32),
        visible: bool,
    ) -> Result<X11Presenter, String> {
        let attributes = Window::default_attributes()
            .with_title("Catav")
            .with_name("Catav", "catav")
            .with_transparent(true)
            .with_decorations(false)
            .with_resizable(false)
            .with_visible(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_x11_window_type(vec![WindowType::Utility])
            .with_inner_size(PhysicalSize::new(size.0, size.1))
            .with_position(PhysicalPosition::new(at.0, at.1));
        let window = Rc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| x_err("the window")(&e))?,
        );
        let xid = match window.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Xlib(h)) => h.window as u32,
            Ok(RawWindowHandle::Xcb(h)) => h.window.get(),
            _ => return Err("the window isn't an X11 window".to_string()),
        };
        let (conn, screen) = x11rb::connect(None).map_err(|e| x_err("the X server")(&e))?;
        let geometry = conn
            .get_geometry(xid)
            .map_err(|e| x_err("GetGeometry")(&e))?
            .reply()
            .map_err(|e| x_err("GetGeometry")(&e))?;
        let attributes = conn
            .get_window_attributes(xid)
            .map_err(|e| x_err("GetWindowAttributes")(&e))?
            .reply()
            .map_err(|e| x_err("GetWindowAttributes")(&e))?;
        set_wm_states(&conn, xid).map_err(|e| x_err("the window manager's states")(&e))?;

        let context = Context::new(window.clone()).map_err(|e| x_err("softbuffer")(&e))?;
        let mut surface =
            Surface::new(&context, window.clone()).map_err(|e| x_err("softbuffer")(&e))?;
        let (w, h) = nonzero(size).ok_or("a window without pixels")?;
        surface.resize(w, h).map_err(|e| x_err("softbuffer")(&e))?;

        let scale = window.scale_factor();
        let mut presenter = X11Presenter {
            window,
            surface,
            conn,
            screen,
            xid,
            size,
            depth: geometry.depth,
            visual: attributes.visual,
            drag: None,
            scale,
            placed: at,
            signals: vec![],
            failures: Failures::default(),
        };
        // No input anywhere until the hit region is set.
        presenter.set_hit_region(&[]);
        // The states, hints and input region are the server's before winit maps the window on
        // its own connection.
        presenter
            .conn
            .sync()
            .map_err(|e| x_err("the X server")(&e))?;
        presenter.window.set_visible(visible);
        Ok(presenter)
    }

    fn query_pointer(&self) -> Option<x11rb::protocol::xproto::QueryPointerReply> {
        let reply = self.conn.query_pointer(self.xid).ok()?.reply().ok()?;
        reply.same_screen.then_some(reply)
    }
}

/// The loop gives the cat's window only its own events (`ui::host::route_event`): a closed
/// Settings window's late `Destroyed` would read here as the cat's close, and quit the app.
impl CatWindow for X11Presenter {
    fn id(&self) -> WindowId {
        self.window.id()
    }

    /// The winit events of the cat's window: Alt-drag, a new scale, Expose, a close request.
    fn window_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let Some(p) = self.query_pointer() else {
                    return;
                };
                if p.mask.contains(KeyButMask::MOD1) {
                    self.drag = Some((i32::from(p.win_x), i32::from(p.win_y)));
                    self.signals.push(Signal::DragBegan);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                if self.drag.take().is_some() {
                    self.signals.push(Signal::DragEnded);
                }
            }
            WindowEvent::CursorMoved { .. } => {
                if let (Some((dx, dy)), Some(p)) = (self.drag, self.query_pointer()) {
                    let at = (i32::from(p.root_x) - dx, i32::from(p.root_y) - dy);
                    self.move_to(at.0, at.1);
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(grip) = self.drag {
                    self.drag = Some(rescale_offset(grip, self.scale, *scale_factor));
                }
                self.scale = *scale_factor;
                self.signals.push(Signal::Scale(*scale_factor));
            }
            WindowEvent::Moved(at) => {
                if self.drag.is_none() && (at.x, at.y) != self.placed {
                    let mask = self.query_pointer().map(|p| p.mask);
                    let held = |m: KeyButMask| mask.is_some_and(|mask| mask.intersects(m));
                    self.signals.push(Signal::Moved {
                        button: held(
                            KeyButMask::BUTTON1 | KeyButMask::BUTTON2 | KeyButMask::BUTTON3,
                        ),
                        alt: held(KeyButMask::MOD1),
                    });
                }
            }
            WindowEvent::RedrawRequested => self.signals.push(Signal::Exposed),
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                self.signals.push(Signal::Closed)
            }
            _ => {}
        }
    }
}

/// `_NET_WM_STATE` above, sticky, off the taskbar and pager, `_NET_WM_DESKTOP` all desktops,
/// `WM_HINTS` input False and `_NET_WM_USER_TIME` 0, on the still unmapped window.
fn set_wm_states(conn: &RustConnection, xid: u32) -> Result<(), Box<dyn std::error::Error>> {
    let atom = |name: &str| -> Result<u32, Box<dyn std::error::Error>> {
        Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
    };
    let states = [
        atom("_NET_WM_STATE_ABOVE")?,
        atom("_NET_WM_STATE_STICKY")?,
        atom("_NET_WM_STATE_SKIP_TASKBAR")?,
        atom("_NET_WM_STATE_SKIP_PAGER")?,
    ];
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        atom("_NET_WM_STATE")?,
        AtomEnum::ATOM,
        &states,
    )?;
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        atom("_NET_WM_DESKTOP")?,
        AtomEnum::CARDINAL,
        &[u32::MAX],
    )?;
    let mut hints = WmHints::new();
    hints.input = Some(false);
    hints.set(conn, xid)?;
    conn.change_property32(
        PropMode::REPLACE,
        xid,
        atom("_NET_WM_USER_TIME")?,
        AtomEnum::CARDINAL,
        &[0],
    )?;
    conn.flush()?;
    Ok(())
}

/// The window manager's work area on the current desktop (`_NET_WORKAREA`) of `conn`'s screen
/// `screen`, if it says.
fn net_workarea(conn: &RustConnection, screen: usize) -> Option<ScreenRect> {
    let root = conn.setup().roots.get(screen)?.root;
    let atom = |name: &str| {
        Some(
            conn.intern_atom(true, name.as_bytes())
                .ok()?
                .reply()
                .ok()?
                .atom,
        )
    };
    let cardinals = |name: &str| -> Option<Vec<u32>> {
        let reply = conn
            .get_property(false, root, atom(name)?, AtomEnum::CARDINAL, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        Some(reply.value32()?.collect())
    };
    let desktop = cardinals("_NET_CURRENT_DESKTOP")
        .and_then(|d| d.first().copied())
        .unwrap_or(0) as usize;
    let areas = cardinals("_NET_WORKAREA")?;
    let a = areas.get(desktop * 4..desktop * 4 + 4)?;
    Some(ScreenRect::new(a[0] as i32, a[1] as i32, a[2], a[3]))
}

/// winit's monitors as displays: each id the hash of its RandR output's name, each less
/// `workarea` where it meets it.
fn displays_of(
    monitors: impl Iterator<Item = MonitorHandle>,
    primary: Option<MonitorHandle>,
    workarea: Option<ScreenRect>,
) -> Vec<Display> {
    monitors
        .map(|m| {
            let (at, size) = (m.position(), m.size());
            let frame = ScreenRect::new(at.x, at.y, size.width, size.height);
            let name = m.name().unwrap_or_else(|| format!("{},{}", at.x, at.y));
            Display {
                id: display_id(&name),
                frame,
                work: work_area(frame, workarea),
                scale: m.scale_factor(),
                primary: primary.as_ref() == Some(&m),
            }
        })
        .collect()
}

fn nonzero(size: (u32, u32)) -> Option<(NonZeroU32, NonZeroU32)> {
    Some((NonZeroU32::new(size.0)?, NonZeroU32::new(size.1)?))
}

impl Presenter for X11Presenter {
    fn present(&mut self, frame: &Pixmap, damage: &Damage) {
        let size = (frame.width(), frame.height());
        let resized = size != self.size;
        if resized {
            let Some((w, h)) = nonzero(size) else {
                return;
            };
            if let Err(e) = self.surface.resize(w, h) {
                self.failures.add(format!("softbuffer resize: {e}"));
                return;
            }
            let _ = self
                .window
                .request_inner_size(PhysicalSize::new(size.0, size.1));
            self.size = size;
        }
        let mut buffer = match self.surface.buffer_mut() {
            Ok(buffer) => buffer,
            Err(e) => {
                self.failures.add(format!("softbuffer buffer: {e}"));
                return;
            }
        };
        // The buffer holds the last frame only at age 1 (softbuffer's X11 backend keeps one).
        let whole = resized || buffer.age() != 1;
        let rects = damage_rects(if whole { &Damage::Full } else { damage }, size.0, size.1);
        if rects.is_empty() {
            return;
        }
        for r in &rects {
            copy_argb(frame.data(), &mut buffer, size.0, *r);
        }
        let damage: Vec<softbuffer::Rect> = rects
            .iter()
            .filter_map(|r| {
                let (x, y, w, h) = r.xywh();
                Some(softbuffer::Rect {
                    x: x as u32,
                    y: y as u32,
                    width: NonZeroU32::new(w)?,
                    height: NonZeroU32::new(h)?,
                })
            })
            .collect();
        if let Err(e) = buffer.present_with_damage(&damage) {
            self.failures.add(format!("softbuffer present: {e}"));
        }
    }

    fn failures(&self) -> &Failures {
        &self.failures
    }

    fn move_to(&mut self, x: i32, y: i32) {
        self.placed = (x, y);
        self.window.set_outer_position(PhysicalPosition::new(x, y));
    }

    fn frame(&self) -> Option<ScreenRect> {
        let at = self.window.outer_position().ok()?;
        Some(ScreenRect::new(at.x, at.y, self.size.0, self.size.1))
    }

    fn displays(&self) -> Vec<Display> {
        displays_of(
            self.window.available_monitors(),
            self.window.primary_monitor(),
            net_workarea(&self.conn, self.screen),
        )
    }

    /// Unmapped, or mapped again with its states (EWMH: the window manager drops them when the
    /// window is withdrawn).
    fn set_visible(&mut self, on: bool) {
        if on && let Err(e) = set_wm_states(&self.conn, self.xid) {
            self.failures
                .add(format!("the window manager's states: {e}"));
        }
        self.window.set_visible(on);
    }

    fn set_hit_region(&mut self, rects: &[PixelRect]) {
        let clamp16 = |v: i32| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let rects: Vec<Rectangle> = rects
            .iter()
            .map(|r| {
                let (x, y, w, h) = r.xywh();
                Rectangle {
                    x: clamp16(x),
                    y: clamp16(y),
                    width: w.min(u32::from(u16::MAX)) as u16,
                    height: h.min(u32::from(u16::MAX)) as u16,
                }
            })
            .collect();
        let _ = self.conn.shape_rectangles(
            shape::SO::SET,
            shape::SK::INPUT,
            ClipOrdering::UNSORTED,
            self.xid,
            0,
            0,
            &rects,
        );
        let _ = self.conn.flush();
    }

    fn scale(&self) -> f64 {
        self.window.scale_factor()
    }

    fn pointer(&mut self) -> Option<PointerState> {
        let p = self.query_pointer()?;
        Some(PointerState {
            x: f64::from(p.win_x),
            y: f64::from(p.win_y),
            alt: p.mask.contains(KeyButMask::MOD1),
            button: p
                .mask
                .intersects(KeyButMask::BUTTON1 | KeyButMask::BUTTON2 | KeyButMask::BUTTON3),
        })
    }

    fn signals(&mut self) -> Vec<Signal> {
        std::mem::take(&mut self.signals)
    }

    /// The window's pixels from the server (`GetImage` on the depth-32 window).
    fn screenshot(&mut self) -> Option<Shot> {
        let (w, h) = self.size;
        let image = self
            .conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                self.xid,
                0,
                0,
                w as u16,
                h as u16,
                !0,
            )
            .ok()?
            .reply()
            .ok()?;
        if image.depth != 32 || image.data.len() < w as usize * h as usize * 4 {
            return None;
        }
        let data = &image.data[..w as usize * h as usize * 4];
        let rgba = if self.conn.setup().image_byte_order == ImageOrder::LSB_FIRST {
            bgra_to_rgba(data)
        } else {
            // Most significant byte first: A, R, G, B.
            data.chunks_exact(4)
                .flat_map(|p| [p[1], p[2], p[3], p[0]])
                .collect()
        };
        Some(Shot {
            width: w,
            height: h,
            rgba,
        })
    }

    fn describe(&self) -> String {
        format!(
            "window {:#x}, depth {}, visual {:#x}",
            self.xid, self.depth, self.visual
        )
    }
}
