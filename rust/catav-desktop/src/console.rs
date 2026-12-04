//! Where the app's text goes on Windows. The app is a Windows-subsystem program (no console
//! window of its own, as a desktop app should be), so what it prints (the probe's lines, the
//! usage, an error) goes to the console it was started from: [`attach_parent_console`] attaches
//! to it, unless the output already goes somewhere (a pipe or a file: CI, a redirection), which
//! is left alone. Started from Explorer, there is no console and the text goes nowhere.
//!
//! A console's prompt doesn't wait for a Windows-subsystem program: run the probe with
//! `start /wait catav-desktop.exe --probe idle` (cmd) or `catav-desktop.exe --probe idle |
//! Out-Default` (PowerShell), or its lines arrive after the prompt has come back.
//!
//! Elsewhere it does nothing: the app has its terminal's output.

/// Sends stdout and stderr to the parent process's console, where they go nowhere yet.
#[cfg(windows)]
pub fn attach_parent_console() {
    use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_UNKNOWN,
        GetFileType, OPEN_EXISTING,
    };
    use windows::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE,
        STD_OUTPUT_HANDLE, SetStdHandle,
    };
    use windows::core::w;

    // SAFETY: queries of the process's standard handles.
    let goes_somewhere = |which: STD_HANDLE| unsafe {
        GetStdHandle(which)
            .ok()
            .filter(|h: &HANDLE| !h.is_invalid())
            .is_some_and(|h| GetFileType(h) != FILE_TYPE_UNKNOWN)
    };
    let (out, err) = (
        goes_somewhere(STD_OUTPUT_HANDLE),
        goes_somewhere(STD_ERROR_HANDLE),
    );
    if out && err {
        return;
    }
    // SAFETY: attaches this process (which has no console) to its parent's, if it has one, and
    // points the standard handles that went nowhere at it. Rust's stdio asks for the handles
    // at each write, so later prints go there.
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS).is_err() {
            return;
        }
        let Ok(console) = CreateFileW(
            w!("CONOUT$"),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        ) else {
            return;
        };
        if !out {
            let _ = SetStdHandle(STD_OUTPUT_HANDLE, console);
        }
        if !err {
            let _ = SetStdHandle(STD_ERROR_HANDLE, console);
        }
    }
}

/// Off Windows: nothing to do.
#[cfg(not(windows))]
pub fn attach_parent_console() {}
