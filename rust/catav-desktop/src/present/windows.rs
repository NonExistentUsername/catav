//! The cat's window on Windows: our own layered window (ecosystem study §1's trap: winit
//! rebuilds its windows' extended styles from its own flags and drops `WS_EX_LAYERED`), made
//! with `CreateWindowExW` on winit's thread, so winit's message loop dispatches its messages
//! to [`wndproc`].
//!
//! - **Drawing:** a top-down 32-bit DIB holds the frame as premultiplied BGRA;
//!   `UpdateLayeredWindowIndirect` (`ULW_ALPHA`, `AC_SRC_ALPHA`) shows it, with the damage's
//!   bounds as `prcDirty` when the size hasn't changed.
//! - **Clicks:** the window is `WS_EX_TRANSPARENT` (clicks pass through) unless the cursor,
//!   polled once a frame, is over the cat's head or back, or the cat is being dragged.
//! - **Alt-drag:** a left press with Alt held captures the mouse and moves the window with it
//!   until the release (no modal move loop, so the cat keeps drawing).
//! - **Scale:** the process is per-monitor DPI aware (winit makes it so); `WM_DPICHANGED` moves
//!   the window to the rect Windows suggests and says the new scale (mid-drag, the grip is
//!   rescaled). The frame of the new size resizes the window.
//! - **Displays:** `EnumDisplayMonitors`, each monitor's work area, primary flag and device name
//!   (`\\.\DISPLAY1`, which the ids hash: `HMONITOR`s change between sessions), and its DPI.
//!
//! A log-off or shut-down (`WM_QUERYENDSESSION`, `WM_ENDSESSION`) has the app save its files
//! and quit.
//!
//! The window never activates (`WS_EX_NOACTIVATE`, `MA_NOACTIVATE`), stays above others
//! (`WS_EX_TOPMOST`) and has no taskbar button (`WS_EX_TOOLWINDOW`). It is also where the
//! keyboard's Raw Input arrives (`WM_INPUT`, [`crate::keys::windows`]).

use super::{Failures, PointerState, Presenter, Signal};
use crate::hit::takes_pointer;
use crate::pixels::{bgra_to_rgba, bounds, copy_bgra, damage_rects};
use crate::place::{Display, ScreenRect, display_id, rescale_offset};
use crate::png::Shot;
use catav_draw::raster::{Damage, PixelRect};
use std::cell::RefCell;
use std::ffi::c_void;
use tiny_skia::Pixmap;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    EnumDisplayMonitors, GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITORINFO,
    MONITORINFOEXW, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, VK_LBUTTON, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, GetCursorPos, GetWindowLongPtrW,
    GetWindowRect, IDC_ARROW, LoadCursorW, MA_NOACTIVATE, MONITORINFOF_PRIMARY, PostMessageW,
    RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA, UPDATELAYEREDWINDOWINFO,
    UpdateLayeredWindowIndirect, WM_CAPTURECHANGED, WM_CLOSE, WM_DPICHANGED, WM_ENDSESSION,
    WM_INPUT, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NULL,
    WM_QUERYENDSESSION, WM_WTSSESSION_CHANGE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{BOOL, w};

/// What the window procedure saw, for the presenter to pick up at the next frame. Only the
/// window's thread (winit's) touches it.
#[derive(Default)]
struct WndState {
    /// While Alt-dragging: the cursor's offset from the window's top-left corner.
    drag: Option<(i32, i32)>,
    /// The window's DPI, as last said (the drag's grip is rescaled from it).
    dpi: u32,
    signals: Vec<Signal>,
}

thread_local! {
    static WND: RefCell<WndState> = RefCell::new(WndState::default());
}

/// Runs `f` on the window state, unless it is already borrowed (a message sent while a borrow
/// is held: never across a Win32 call here, so never in practice).
fn with_state<T>(f: impl FnOnce(&mut WndState) -> T) -> Option<T> {
    WND.with(|s| s.try_borrow_mut().ok().map(|mut s| f(&mut s)))
}

fn alt_held() -> bool {
    // SAFETY: reads the key's state; no pointers.
    unsafe { GetAsyncKeyState(i32::from(VK_MENU.0)) < 0 }
}

fn cursor() -> Option<POINT> {
    let mut p = POINT::default();
    // SAFETY: writes the point it is given.
    unsafe { GetCursorPos(&mut p) }.ok().map(|()| p)
}

fn window_rect(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    // SAFETY: writes the rect it is given.
    unsafe { GetWindowRect(hwnd, &mut r) }.ok().map(|()| r)
}

/// The cat window's messages. No borrow of the state is held across a Win32 call (`SetCapture`
/// and `SetWindowPos` send messages back here).
extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
            if alt_held()
                && let (Some(p), Some(r)) = (cursor(), window_rect(hwnd))
            {
                with_state(|s| {
                    s.drag = Some((p.x - r.left, p.y - r.top));
                    s.signals.push(Signal::DragBegan);
                });
                // SAFETY: captures the mouse for our own window.
                unsafe { SetCapture(hwnd) };
            }
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            if let (Some(Some((dx, dy))), Some(p)) = (with_state(|s| s.drag), cursor()) {
                // SAFETY: moves our own window; the flags keep its size, order and activation.
                let _ = unsafe {
                    SetWindowPos(
                        hwnd,
                        None,
                        p.x - dx,
                        p.y - dy,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                };
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let ended = with_state(|s| {
                let ended = s.drag.take().is_some();
                if ended {
                    s.signals.push(Signal::DragEnded);
                }
                ended
            });
            if msg == WM_LBUTTONUP && ended == Some(true) {
                // SAFETY: releases our own capture.
                let _ = unsafe { ReleaseCapture() };
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xffff) as u32;
            // SAFETY: WM_DPICHANGED's lParam points at the suggested window rect.
            let suggested = unsafe { *(lparam.0 as *const RECT) };
            // SAFETY: moves our own window to where Windows suggests; the size follows the
            // next frame.
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    suggested.left,
                    suggested.top,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
            with_state(|s| {
                if let Some(grip) = s.drag
                    && s.dpi != 0
                {
                    s.drag = Some(rescale_offset(grip, f64::from(s.dpi), f64::from(dpi)));
                }
                s.dpi = dpi;
                s.signals.push(Signal::Scale(f64::from(dpi) / 96.0));
            });
            return LRESULT(0);
        }
        WM_CLOSE => {
            with_state(|s| s.signals.push(Signal::Closed));
            return LRESULT(0);
        }
        // A log-off or shut-down asks first: the files are saved at the loop's next turn (a
        // posted message wakes it at once), and the session may end. When it does, the app quits.
        WM_QUERYENDSESSION => {
            with_state(|s| s.signals.push(Signal::EndSession));
            // SAFETY: posts a no-op to our own window.
            let _ = unsafe { PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0)) };
            return LRESULT(1);
        }
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                with_state(|s| s.signals.push(Signal::Closed));
            }
            return LRESULT(0);
        }
        // The keyboard's Raw Input (`keys::windows`); DefWindowProcW then cleans up after it.
        WM_INPUT => crate::keys::windows::on_input(lparam),
        // A lock, unlock or session switch: the keys held then are let go.
        WM_WTSSESSION_CHANGE => crate::keys::windows::on_session_change(wparam),
        _ => {}
    }
    // SAFETY: the default handling of a message for our own window.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// The display `monitor`, if Windows describes it.
fn display(monitor: HMONITOR) -> Option<Display> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `info` is a MONITORINFOEXW, sized as such; GetMonitorInfoW fills it.
    let ok = unsafe {
        GetMonitorInfoW(
            monitor,
            &mut info as *mut MONITORINFOEXW as *mut MONITORINFO,
        )
    };
    if !ok.as_bool() {
        return None;
    }
    let rect = |r: RECT| {
        ScreenRect::new(
            r.left,
            r.top,
            (r.right - r.left).max(0) as u32,
            (r.bottom - r.top).max(0) as u32,
        )
    };
    let (mut dx, mut dy) = (96, 96);
    // SAFETY: a query on a monitor Windows just listed.
    if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) }.is_err() {
        dx = 96;
    }
    let end = info
        .szDevice
        .iter()
        .position(|c| *c == 0)
        .unwrap_or(info.szDevice.len());
    let name = String::from_utf16_lossy(&info.szDevice[..end]);
    Some(Display {
        id: display_id(&name),
        frame: rect(info.monitorInfo.rcMonitor),
        work: rect(info.monitorInfo.rcWork),
        scale: f64::from(dx) / 96.0,
        primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
    })
}

/// The cat's layered window and the DIB it is drawn from.
pub struct Win32Presenter {
    hwnd: HWND,
    /// A memory DC with the DIB selected into it.
    dc: HDC,
    dib: Option<Dib>,
    shown: bool,
    /// The last update failed: the next one sends the whole window.
    stale: bool,
    failures: Failures,
    hit: Vec<PixelRect>,
    /// Whether the window lets clicks through (`WS_EX_TRANSPARENT`).
    transparent: bool,
}

/// A top-down 32-bit DIB section and its pixels.
struct Dib {
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    width: u32,
    height: u32,
}

impl Win32Presenter {
    /// The displays: each monitor's frame and work area (less the taskbar), its id (from its
    /// device name), its effective DPI's scale, and whether it is the primary.
    pub fn displays() -> Vec<Display> {
        unsafe extern "system" fn each(
            monitor: HMONITOR,
            _: HDC,
            _: *mut RECT,
            found: LPARAM,
        ) -> BOOL {
            // SAFETY: `found` is the Vec `displays` passes, alive for the enumeration.
            let found = unsafe { &mut *(found.0 as *mut Vec<HMONITOR>) };
            found.push(monitor);
            BOOL(1)
        }
        let mut monitors: Vec<HMONITOR> = vec![];
        // SAFETY: the callback only pushes onto `monitors`, which outlives the call.
        unsafe {
            let _ = EnumDisplayMonitors(
                None,
                None,
                Some(each),
                LPARAM(&mut monitors as *mut Vec<HMONITOR> as isize),
            );
        }
        monitors.into_iter().filter_map(display).collect()
    }

    /// The window, `size` pixels with its top-left corner at `at`, hidden until the first
    /// frame is shown, and letting clicks through until the cursor is over the cat.
    pub fn new(size: (u32, u32), at: (i32, i32)) -> Result<Win32Presenter, String> {
        let presenter = Win32Presenter::create(size, at)?;
        // SAFETY: a query on our own window.
        let dpi = unsafe { GetDpiForWindow(presenter.hwnd) };
        with_state(|s| s.dpi = dpi);
        Ok(presenter)
    }

    fn create(size: (u32, u32), at: (i32, i32)) -> Result<Win32Presenter, String> {
        let err = |what: &str, e: windows::core::Error| format!("{what}: {e}");
        // SAFETY: the class and window are ours; every handle is checked before use and
        // released in `Drop`.
        unsafe {
            let module = GetModuleHandleW(None).map_err(|e| err("GetModuleHandleW", e))?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: module.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: w!("CatavCat"),
                ..Default::default()
            };
            // A second presenter in the process finds the class registered: that's fine.
            RegisterClassExW(&class);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_TRANSPARENT,
                w!("CatavCat"),
                w!("Catav"),
                WS_POPUP,
                at.0,
                at.1,
                size.0 as i32,
                size.1 as i32,
                None,
                None,
                Some(module.into()),
                None,
            )
            .map_err(|e| err("CreateWindowExW", e))?;
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                let _ = DestroyWindow(hwnd);
                return Err("CreateCompatibleDC failed".to_string());
            }
            Ok(Win32Presenter {
                hwnd,
                dc,
                dib: None,
                shown: false,
                stale: false,
                failures: Failures::default(),
                hit: vec![],
                transparent: true,
            })
        }
    }

    /// A DIB of `width` × `height`, selected into the DC in place of the last one.
    fn make_dib(&mut self, width: u32, height: u32) -> Result<(), String> {
        self.free_dib();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                // Negative: top-down rows, as the frame's.
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        // SAFETY: `info` describes a 32-bit top-down DIB; `bits` receives its pixels, which
        // live as long as the bitmap.
        unsafe {
            let bitmap = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
                .map_err(|e| format!("CreateDIBSection: {e}"))?;
            if bits.is_null() {
                let _ = DeleteObject(bitmap.into());
                return Err("CreateDIBSection gave no pixels".to_string());
            }
            let previous = SelectObject(self.dc, bitmap.into());
            self.dib = Some(Dib {
                bitmap,
                previous,
                bits: bits.cast(),
                width,
                height,
            });
        }
        Ok(())
    }

    fn free_dib(&mut self) {
        if let Some(dib) = self.dib.take() {
            // SAFETY: puts the DC's first bitmap back, then deletes ours, which is no longer
            // selected.
            unsafe {
                SelectObject(self.dc, dib.previous);
                let _ = DeleteObject(dib.bitmap.into());
            }
        }
    }

    /// The window, for the keyboard's Raw Input to be delivered to.
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    fn set_transparent(&mut self, on: bool) {
        if on == self.transparent {
            return;
        }
        // SAFETY: reads and writes our own window's extended style.
        unsafe {
            let style = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let flag = WS_EX_TRANSPARENT.0 as isize;
            let style = if on { style | flag } else { style & !flag };
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style);
        }
        self.transparent = on;
    }
}

impl Presenter for Win32Presenter {
    fn present(&mut self, frame: &Pixmap, damage: &Damage) {
        let (width, height) = (frame.width(), frame.height());
        let resized = self
            .dib
            .as_ref()
            .is_none_or(|d| (d.width, d.height) != (width, height));
        if resized && let Err(e) = self.make_dib(width, height) {
            self.failures.add(e);
            return;
        }
        let Some(dib) = self.dib.as_ref() else {
            return;
        };
        let full = resized || !self.shown || self.stale;
        let rects = damage_rects(if full { &Damage::Full } else { damage }, width, height);
        let Some(dirty) = bounds(&rects) else {
            return;
        };
        let len = width as usize * height as usize * 4;
        // SAFETY: the DIB holds `width` × `height` 32-bit pixels, and nothing else writes them.
        let pixels = unsafe { std::slice::from_raw_parts_mut(dib.bits, len) };
        for r in &rects {
            copy_bgra(frame.data(), pixels, width, *r);
        }
        let size = SIZE {
            cx: width as i32,
            cy: height as i32,
        };
        let source = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let dirty = RECT {
            left: dirty.x0,
            top: dirty.y0,
            right: dirty.x1,
            bottom: dirty.y1,
        };
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: HDC::default(),
            // The window stays where it is (Alt-drag and WM_DPICHANGED move it).
            pptDst: std::ptr::null(),
            psize: &size,
            hdcSrc: self.dc,
            pptSrc: &source,
            crKey: COLORREF(0),
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            // The whole window at a new size; else only what changed.
            prcDirty: if full { std::ptr::null() } else { &dirty },
        };
        // SAFETY: every pointer in `info` points at a local that outlives the call.
        let ok = unsafe { UpdateLayeredWindowIndirect(self.hwnd, &info) }.as_bool();
        if !ok {
            let error = windows::core::Error::from_thread();
            self.failures
                .add(format!("UpdateLayeredWindowIndirect: {error}"));
            self.stale = true;
            return;
        }
        self.stale = false;
        if !self.shown {
            // SAFETY: shows our own window without activating it.
            let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
            self.shown = true;
        }
    }

    fn failures(&self) -> &Failures {
        &self.failures
    }

    fn move_to(&mut self, x: i32, y: i32) {
        // SAFETY: moves our own window.
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }

    fn frame(&self) -> Option<ScreenRect> {
        let r = window_rect(self.hwnd)?;
        Some(ScreenRect::new(
            r.left,
            r.top,
            (r.right - r.left).max(0) as u32,
            (r.bottom - r.top).max(0) as u32,
        ))
    }

    fn displays(&self) -> Vec<Display> {
        Win32Presenter::displays()
    }

    /// Hidden at once; shown with the next frame, drawn whole.
    fn set_visible(&mut self, on: bool) {
        if !on && self.shown {
            // SAFETY: hides our own window.
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
        if !on {
            self.shown = false;
        }
    }

    fn set_hit_region(&mut self, rects: &[PixelRect]) {
        self.hit = rects.to_vec();
    }

    fn scale(&self) -> f64 {
        // SAFETY: a query on our own window.
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 }
    }

    /// The cursor poll: where the cursor is, and the window lets clicks through unless it is
    /// over the head or back or the cat is being dragged.
    fn pointer(&mut self) -> Option<PointerState> {
        let dragging = with_state(|s| s.drag.is_some()).unwrap_or(false);
        let (Some(p), Some(r)) = (cursor(), window_rect(self.hwnd)) else {
            self.set_transparent(!dragging);
            return None;
        };
        let (x, y) = (f64::from(p.x - r.left), f64::from(p.y - r.top));
        let over = takes_pointer(&self.hit, x + 0.5, y + 0.5);
        self.set_transparent(!(over || dragging));
        Some(PointerState {
            x,
            y,
            alt: alt_held(),
            // SAFETY: reads the button's state; no pointers.
            button: unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } < 0,
        })
    }

    fn signals(&mut self) -> Vec<Signal> {
        with_state(|s| std::mem::take(&mut s.signals)).unwrap_or_default()
    }

    fn screenshot(&mut self) -> Option<Shot> {
        let dib = self.dib.as_ref()?;
        let len = dib.width as usize * dib.height as usize * 4;
        // SAFETY: the DIB's pixels, read while nothing writes them.
        let bgra = unsafe { std::slice::from_raw_parts(dib.bits, len) };
        Some(Shot {
            width: dib.width,
            height: dib.height,
            rgba: bgra_to_rgba(bgra),
        })
    }

    fn describe(&self) -> String {
        format!(
            "window {:#x}, layered (UpdateLayeredWindowIndirect from a premultiplied BGRA DIB)",
            self.hwnd.0 as usize
        )
    }
}

impl Drop for Win32Presenter {
    fn drop(&mut self) {
        self.free_dib();
        crate::keys::windows::unregister(self.hwnd);
        // SAFETY: our own DC and window, released once.
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
