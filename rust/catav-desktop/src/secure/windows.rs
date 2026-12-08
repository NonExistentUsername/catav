//! Windows: password fields through UI Automation.
//!
//! The watcher's thread joins COM's multithreaded apartment (UI Automation's advice for a client
//! with event handlers: they are called on UI Automation's own threads, so the thread that
//! registers them needs no message loop and owns no window). It creates the `CUIAutomation`
//! object and registers a focus handler (`AddFocusChangedEventHandler`) with a cache request for
//! `UIA_IsPasswordPropertyId` (30019), so each focus event brings the property along (no extra
//! call into the focused application), then asks the element focused at the start once
//! (`GetFocusedElementBuildCache`). An element is a password field when its `IsPassword` is true
//! ("When the IsPassword property is TRUE and the element has the keyboard focus, a client
//! application should disable keyboard echoing", Microsoft's property docs). Nothing else of the
//! element is asked: no name, value or application.
//!
//! The handler, on UI Automation's threads, reports through the shared [`Reporter`]. Once the
//! loop is gone it wakes the watcher's thread, which removes the handler and leaves COM. When the
//! app quits, the handler is not removed: the watcher's thread is still waiting (the loop's end
//! is noticed only at the next focus event), and the process's exit ends it. Nothing needs it
//! removed then: UI Automation drops a client's handlers with its process.
//!
//! UI Automation's event comes some milliseconds after the focus moves. A key typed in that gap
//! would pass, so before each loop turn's key-downs the app also asks the OS at once whether
//! the window with the focus is a Win32 password edit ([`focused_password_edit`]: the foreground
//! thread's focus window, `GetGUIThreadInfo`, its class and `ES_PASSWORD` style). That needs no
//! COM and covers classic edits, WinForms and rich edits; other fields wait for the event.
//!
//! If COM or UI Automation fails, the watcher says it can't tell (a line on stderr, once) and
//! ends: no field is ever focused, keys always pass.
//!
//! Side effect: Chromium and Edge switch their accessibility tree on when a UI Automation client
//! listens to events, which costs the browser memory and CPU (not measured). Console prompts, Java
//! Swing without its access bridge and custom-drawn UI aren't reported. Fields on the secure
//! desktop (UAC, the sign-in screen) and in elevated windows aren't seen, and their keys don't
//! reach the app.

use super::{Detection, FocusSource, Reporter, is_password_edit};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationFocusChangedEventHandler,
    IUIAutomationFocusChangedEventHandler_Impl, UIA_IsPasswordPropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GWL_STYLE, GetClassNameW, GetGUIThreadInfo, GetWindowLongW,
};
use windows::core::Ref;

/// Whether the window with the keyboard focus (the foreground thread's) is a Win32 password edit
/// ([`is_password_edit`]): a synchronous check, no COM. Only its class name and style are read,
/// and kept no longer than the call.
pub fn focused_password_edit() -> bool {
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: plain queries: `info` is sized for the call, the class buffer's length is passed.
    unsafe {
        // Thread 0: the foreground thread.
        if GetGUIThreadInfo(0, &mut info).is_err() || info.hwndFocus.is_invalid() {
            return false;
        }
        let mut class = [0u16; 256];
        let n = GetClassNameW(info.hwndFocus, &mut class);
        let Ok(n) = usize::try_from(n) else {
            return false;
        };
        let class = String::from_utf16_lossy(&class[..n.min(class.len())]);
        let style = GetWindowLongW(info.hwndFocus, GWL_STYLE) as u32;
        is_password_edit(&class, style)
    }
}

/// The UI Automation focus watcher.
pub struct UiaFocus;

impl UiaFocus {
    pub fn new() -> UiaFocus {
        UiaFocus
    }
}

impl Default for UiaFocus {
    fn default() -> UiaFocus {
        UiaFocus::new()
    }
}

impl FocusSource for UiaFocus {
    fn watch(self, mut report: Reporter) {
        // SAFETY: COM is joined on this thread, which leaves it below after every COM object
        // made here is dropped.
        if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
            report.unavailable("COM didn't start");
            return;
        }
        let (gone, wait) = mpsc::channel();
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                report,
                heard: false,
            }),
            gone,
        });
        if let Err(why) = listen(&shared, &wait) {
            shared.lock().report.unavailable(why);
        }
        // SAFETY: the COM objects `listen` made are gone; the handler UI Automation may still
        // hold refers only to Rust state.
        unsafe { CoUninitialize() };
    }
}

/// What the watcher's thread and the handler share.
struct Shared {
    state: Mutex<State>,
    /// Wakes the watcher's thread once the loop is gone.
    gone: mpsc::Sender<()>,
}

struct State {
    report: Reporter,
    /// A focus event came (the start's reading is then older than it).
    heard: bool,
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A focus event: whether the newly focused element is a password field.
    fn heard(&self, on: bool) {
        let mut state = self.lock();
        state.heard = true;
        if !state.report.focused(on) {
            let _ = self.gone.send(());
        }
    }
}

/// UI Automation's focus events, until the loop is gone; what failed, if anything did.
fn listen(shared: &Arc<Shared>, wait: &mpsc::Receiver<()>) -> Result<(), &'static str> {
    // SAFETY: plain COM calls on this thread's apartment, each object used while alive.
    unsafe {
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .map_err(|_| "UI Automation didn't start")?;
        let cache = automation
            .CreateCacheRequest()
            .map_err(|_| "UI Automation didn't make a cache request")?;
        cache
            .AddProperty(UIA_IsPasswordPropertyId)
            .map_err(|_| "UI Automation didn't cache IsPassword")?;
        let handler: IUIAutomationFocusChangedEventHandler = FocusHandler {
            shared: shared.clone(),
        }
        .into();
        automation
            .AddFocusChangedEventHandler(&cache, &handler)
            .map_err(|_| "UI Automation refused the focus handler")?;
        if shared.lock().report.detection(Detection::Watching) {
            // The focus at the start, unless an event already said newer.
            let now = automation
                .GetFocusedElementBuildCache(&cache)
                .is_ok_and(|element| is_password(&element));
            let mut state = shared.lock();
            let open = if state.heard {
                state.report.is_open()
            } else {
                state.report.focused(now)
            };
            drop(state);
            if open {
                let _ = wait.recv();
            }
        }
        let _ = automation.RemoveFocusChangedEventHandler(&handler);
    }
    Ok(())
}

/// Whether `element` is a password field: its cached `IsPassword`, else asked. An element that
/// doesn't say is taken for not one.
fn is_password(element: &IUIAutomationElement) -> bool {
    // SAFETY: COM calls on a live element.
    unsafe {
        element
            .CachedIsPassword()
            .or_else(|_| element.CurrentIsPassword())
            .is_ok_and(|b| b.as_bool())
    }
}

/// The focus handler UI Automation calls on its own threads. Declared with windows-core's
/// declarative `implement_decl!` (the `#[implement]` attribute would need `windows-core` as a
/// dependency of its own).
struct FocusHandler {
    shared: Arc<Shared>,
}

windows::core::implement_decl! {
    impl FocusHandler as FocusHandler_Impl: [IUIAutomationFocusChangedEventHandler]
}

impl IUIAutomationFocusChangedEventHandler_Impl for FocusHandler_Impl {
    fn HandleFocusChangedEvent(
        &self,
        sender: Ref<IUIAutomationElement>,
    ) -> windows::core::Result<()> {
        let on = sender.ok().is_ok_and(is_password);
        self.shared.heard(on);
        Ok(())
    }
}
