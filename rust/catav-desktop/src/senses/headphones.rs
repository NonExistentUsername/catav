//! Whether the sound goes to headphones, for the cat's `HeadphonesChanged` (the Mac's
//! `HeadphonesSensor`: told at start and on each change, whether or not the Headphones switch is
//! on). Only yes or no leaves a reader: a device's name is read, compared and dropped, never kept,
//! logged or sent.
//! - **Windows:** a thread (COM, multithreaded) reads the default render endpoint every 2 s: its
//!   form factor (`PKEY_AudioEndpoint_FormFactor`: Headphones or Headset); a Bluetooth endpoint
//!   with no form factor by the Mac's rule (always), with another not; a USB endpoint by the
//!   shell's rule on its friendly name ([`endpoint_on`]).
//! - **Linux:** `pactl subscribe` on a thread (every `pactl` runs with `LC_ALL=C`: it translates
//!   its event words and its port types): it blocks on the sound server's events, and on
//!   each sink or server event re-reads the default sink from `pactl --format=json list sinks`
//!   ([`pactl_on`]): its active port's type Headphones or Headset; Bluetooth with a form factor
//!   of headphone, headset or hands-free, or with none (the Mac's rule: Bluetooth always), and
//!   not with another (speaker, car, ...); USB by the description's words. With no `pactl` the feature is unavailable for the run ([`availability`]).
//!
//! The readers keep their last answer where the loop's tick takes it ([`Headphones::latest`]):
//! they never wake the loop.

use catav_core::behavior::module::ModuleID;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::platform::Availability;
use catav_shell::app::Desktop;
use catav_shell::senses::{Transport, is_headphones};
use std::ffi::OsStr;
use std::path::Path;

/// Sends the answer at start and whenever it changes (`HeadphonesSensor.report`).
#[derive(Clone, Copy, Default, Debug)]
pub struct OnlyChanges {
    last: Option<bool>,
}

impl OnlyChanges {
    pub fn new() -> OnlyChanges {
        OnlyChanges::default()
    }

    /// What to tell the cat for `on`: the first answer, and any that differs from the last.
    pub fn next(&mut self, on: bool) -> Option<HeadphonesChanged> {
        (self.last.replace(on) != Some(on)).then_some(HeadphonesChanged { on })
    }
}

/// The desktop's availability on a computer where `sound_server_found` (`pactl`): without it the
/// headphones can't be read, so the feature says "Not available on this system".
pub fn availability(sound_server_found: bool) -> Availability {
    let mut off: Vec<ModuleID> = Desktop::unavailable().unavailable().collect();
    if !sound_server_found {
        off.push(ModuleID::HEADPHONES);
    }
    Availability::without(off)
}

/// Whether an executable `pactl` is in a `PATH`-style list of directories.
pub fn find_in_path(path: &OsStr) -> bool {
    std::env::split_paths(path)
        .filter(|dir| !dir.as_os_str().is_empty())
        .any(|dir| is_executable(&dir.join("pactl")))
}

fn is_executable(file: &Path) -> bool {
    let Ok(meta) = file.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

/// Whether this computer has what the headphones are read from.
pub fn sound_server_found() -> bool {
    #[cfg(windows)]
    {
        true
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("PATH").is_some_and(|path| find_in_path(&path))
    }
}

/// Linux: whether a line of `pactl subscribe` (run with `LC_ALL=C`: pactl translates its words)
/// is an event on a sink or the server: "Event 'change' on sink #3", "Event 'change' on server
/// #4294967295", but not on a sink input ("Event 'new' on sink-input #7").
pub fn is_sink_or_server_event(line: &str) -> bool {
    line.contains(" on sink #") || line.contains(" on server")
}

/// Linux: whether the default sink `default` in `pactl --format=json list sinks`' output is
/// headphones: its active port's type is Headphones (or Headset), or it is Bluetooth with a
/// headphone, headset or hands-free form factor (or none: the shell's rule), or it is USB and the shell's rule says its description is
/// worn. Anything unreadable is no.
pub fn pactl_on(sinks_json: &str, default: &str) -> bool {
    use serde_json::Value;
    let Ok(Value::Array(sinks)) = serde_json::from_str::<Value>(sinks_json) else {
        return false;
    };
    let Some(sink) = sinks
        .iter()
        .find(|s| s.get("name").and_then(Value::as_str) == Some(default))
    else {
        return false;
    };
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_lowercase);
    let property = |key: &str| text(sink.get("properties").and_then(|p| p.get(key)));
    if let Some(active) = sink.get("active_port").and_then(Value::as_str)
        && let Some(ports) = sink.get("ports").and_then(Value::as_array)
        && ports
            .iter()
            .filter(|p| p.get("name").and_then(Value::as_str) == Some(active))
            .any(|p| {
                matches!(
                    text(p.get("type")).as_deref(),
                    Some("headphones" | "headset")
                )
            })
    {
        return true;
    }
    match property("device.bus").as_deref() {
        Some("bluetooth") => match property("device.form_factor").as_deref() {
            Some(form) => matches!(form, "headphone" | "headset" | "hands-free"),
            // No form factor: the Mac's rule for Bluetooth (always), which can't tell.
            None => is_headphones(Transport::Bluetooth, false, ""),
        },
        Some("usb") => {
            let description = sink
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default();
            is_headphones(Transport::Usb, false, description)
        }
        _ => false,
    }
}

/// Windows: whether an endpoint is headphones, from its form factor (3: Headphones, 5: Headset),
/// its enumerator (`BTHENUM`, `USB`, `HDAUDIO`, ...) and its friendly name. Bluetooth as on Linux
/// ([`pactl_on`]): another form factor (a speaker, a car kit) is off; none, the Mac's rule.
pub fn endpoint_on(form_factor: Option<u32>, enumerator: &str, name: &str) -> bool {
    if matches!(form_factor, Some(3 | 5)) {
        return true;
    }
    let enumerator = enumerator.to_ascii_uppercase();
    let transport = if enumerator.starts_with("BTH") {
        if form_factor.is_some() {
            return false;
        }
        Transport::Bluetooth
    } else if enumerator.starts_with("USB") {
        Transport::Usb
    } else {
        Transport::Other
    };
    is_headphones(transport, false, name)
}

#[cfg(any(windows, target_os = "linux"))]
pub use os::Headphones;

#[cfg(any(windows, target_os = "linux"))]
mod os {
    use std::sync::Arc;
    #[cfg(target_os = "linux")]
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::sync::mpsc::{self, Sender};
    use std::thread::JoinHandle;

    const UNKNOWN: u8 = 0;
    const OFF: u8 = 1;
    const ON: u8 = 2;

    /// What the thread knows, shared with the loop.
    #[derive(Default)]
    struct Shared {
        reading: AtomicU8,
        /// Linux: the `pactl subscribe` child, so that quitting can kill and reap it.
        #[cfg(target_os = "linux")]
        child: Mutex<Option<std::process::Child>>,
        #[cfg(target_os = "linux")]
        stopped: std::sync::atomic::AtomicBool,
    }

    impl Shared {
        fn publish(&self, on: bool) {
            self.reading
                .store(if on { ON } else { OFF }, Ordering::Relaxed);
        }
    }

    /// The reader of the headphones, on a thread of its own; stops (and, on Linux, kills and
    /// reaps its `pactl subscribe`) when dropped.
    pub struct Headphones {
        shared: Arc<Shared>,
        stop: Option<Sender<()>>,
        thread: Option<JoinHandle<()>>,
    }

    impl Headphones {
        /// Starts reading.
        pub fn start() -> Headphones {
            let shared = Arc::new(Shared::default());
            let (stop, wait) = mpsc::channel::<()>();
            let thread = std::thread::Builder::new()
                .name("catav-headphones".into())
                .spawn({
                    let shared = shared.clone();
                    move || watch(&shared, &wait)
                })
                .ok();
            Headphones {
                shared,
                stop: Some(stop),
                thread,
            }
        }

        /// The last answer; `None` before the first (or when the OS never gave one).
        pub fn latest(&self) -> Option<bool> {
            match self.shared.reading.load(Ordering::Relaxed) {
                UNKNOWN => None,
                reading => Some(reading == ON),
            }
        }
    }

    impl Drop for Headphones {
        fn drop(&mut self) {
            #[cfg(target_os = "linux")]
            {
                self.shared.stopped.store(true, Ordering::SeqCst);
                if let Some(mut child) = self.shared.child.lock().ok().and_then(|mut c| c.take()) {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            // The thread's sleep or read ends: the channel is closed, the child is gone.
            drop(self.stop.take());
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn watch(shared: &Shared, wait: &mpsc::Receiver<()>) {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        use std::sync::mpsc::RecvTimeoutError;
        use std::time::{Duration, Instant};

        /// The default sink's answer now; `None` if `pactl` doesn't give one.
        fn read() -> Option<bool> {
            let run = |args: &[&str]| {
                let out = Command::new("pactl")
                    .env("LC_ALL", "C")
                    .args(args)
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output()
                    .ok()?;
                out.status
                    .success()
                    .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
            };
            let sinks = run(&["--format=json", "list", "sinks"])?;
            let default = run(&["get-default-sink"])?;
            Some(super::pactl_on(&sinks, default.trim()))
        }

        // If `pactl subscribe` ends on its own (the sound server restarted), it is started
        // again after a rest that doubles up to a minute, so a server that is gone is asked
        // about once a minute and a loop never spins; the last answer stays meanwhile.
        let mut rest = Duration::from_secs(5);
        loop {
            if shared.stopped.load(Ordering::SeqCst) {
                return;
            }
            let started = Instant::now();
            let child = Command::new("pactl")
                .env("LC_ALL", "C")
                .arg("subscribe")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn();
            if let Ok(mut child) = child {
                let out = child.stdout.take();
                {
                    let Ok(mut slot) = shared.child.lock() else {
                        return;
                    };
                    if shared.stopped.load(Ordering::SeqCst) {
                        let _ = child.kill();
                        let _ = child.wait();
                        return;
                    }
                    *slot = Some(child);
                }
                // Subscribed first, then read, so no change falls between.
                if let Some(on) = read() {
                    shared.publish(on);
                }
                if let Some(out) = out {
                    for line in BufReader::new(out).lines() {
                        let Ok(line) = line else { break };
                        if super::is_sink_or_server_event(&line)
                            && let Some(on) = read()
                        {
                            shared.publish(on);
                        }
                    }
                }
                if let Some(mut child) = shared.child.lock().ok().and_then(|mut c| c.take()) {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            } else if let Some(on) = read() {
                shared.publish(on);
            }
            if started.elapsed() > Duration::from_secs(30) {
                rest = Duration::from_secs(5);
            }
            match wait.recv_timeout(rest) {
                Err(RecvTimeoutError::Timeout) => rest = (rest * 2).min(Duration::from_secs(60)),
                _ => return,
            }
        }
    }

    #[cfg(windows)]
    fn watch(shared: &Shared, wait: &mpsc::Receiver<()>) {
        use std::sync::mpsc::RecvTimeoutError;
        use std::time::Duration;
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

        // SAFETY: COM is joined on this thread, which leaves it below after every COM object
        // `read` made is dropped.
        if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
            return;
        }
        loop {
            if let Some(on) = read() {
                shared.publish(on);
            }
            // Polled, not notified: one cheap read every 2 s.
            if !matches!(
                wait.recv_timeout(Duration::from_secs(2)),
                Err(RecvTimeoutError::Timeout)
            ) {
                break;
            }
        }
        // SAFETY: balances the call above.
        unsafe { CoUninitialize() };
    }

    /// The default render endpoint's answer now; `None` if it can't be read (no endpoint).
    #[cfg(windows)]
    fn read() -> Option<bool> {
        use windows::Win32::Devices::FunctionDiscovery::{
            PKEY_Device_EnumeratorName, PKEY_Device_FriendlyName,
        };
        use windows::Win32::Foundation::PROPERTYKEY;
        use windows::Win32::Media::Audio::{
            IMMDeviceEnumerator, MMDeviceEnumerator, PKEY_AudioEndpoint_FormFactor, eMultimedia,
            eRender,
        };
        use windows::Win32::System::Com::StructuredStorage::{
            PropVariantToStringAlloc, PropVariantToUInt32,
        };
        use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
        use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

        // SAFETY: COM is initialized on this thread; the objects are used and dropped here, the
        // strings freed after copying.
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .ok()?;
            let store: IPropertyStore = device.OpenPropertyStore(STGM_READ).ok()?;
            let text = |key: &PROPERTYKEY| -> String {
                let Ok(value) = store.GetValue(key) else {
                    return String::new();
                };
                let Ok(s) = PropVariantToStringAlloc(&value) else {
                    return String::new();
                };
                let out = s.to_string().unwrap_or_default();
                CoTaskMemFree(Some(s.0 as *const _));
                out
            };
            let form_factor = store
                .GetValue(&PKEY_AudioEndpoint_FormFactor)
                .ok()
                .and_then(|v| PropVariantToUInt32(&v).ok());
            Some(super::endpoint_on(
                form_factor,
                &text(&PKEY_Device_EnumeratorName),
                &text(&PKEY_Device_FriendlyName),
            ))
        }
    }
}
