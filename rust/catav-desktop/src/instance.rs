//! One cat a person (Review Focus 5): the first launch claims a name of the user's and listens
//! on it; a second launch finds it taken, asks the first for Settings (which shows the cat too:
//! on desktops without a tray, launching the app again is the way in) and ends with 0.
//!
//! - **Linux:** an abstract Unix socket, `\0catav-<uid>` ([`instance_name`]): it goes with the
//!   process, so a crash leaves nothing stale. Abstract names aren't guarded by file
//!   permissions, so each side checks the other's uid (`SO_PEERCRED`): the first takes requests
//!   only from its own user, and a second launch that finds the name held by another user runs
//!   as a first without it ([`Claim::Unavailable`]) rather than not at all.
//! - **Windows:** a named mutex, `Local\Catav-<user SID>` (the session's namespace), says
//!   whether a first is running; the first has a message-only window on a thread of its own,
//!   class `CatavInstance`, titled with the name, and the second sends it `WM_COPYDATA`
//!   ([`to_copydata`]). The window lets `WM_COPYDATA` through from a lower integrity level, and
//!   a mutex that can't be opened (access denied: an elevated first launch made it) counts as a
//!   first running too, so an elevated cat and a normal one don't both run.
//!
//! The request is a word, "settings"; nothing else is read or sent.

/// What a second launch asks of the first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request {
    /// Open Settings (or bring it to the front) and show the cat.
    Settings,
}

impl Request {
    /// The request as sent: its word.
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Request::Settings => b"settings",
        }
    }

    /// The request in `bytes` (a trailing newline allowed); nothing else is one.
    pub fn parse(bytes: &[u8]) -> Option<Request> {
        let word = bytes.strip_suffix(b"\n").unwrap_or(bytes);
        (word == Request::Settings.bytes()).then_some(Request::Settings)
    }
}

/// `WM_COPYDATA`'s tag (`dwData`) for a Catav request.
pub const COPYDATA_TAG: usize = 0xCA7A_5701;

/// The request as `WM_COPYDATA`'s tag and data.
pub fn to_copydata(request: Request) -> (usize, &'static [u8]) {
    (COPYDATA_TAG, request.bytes())
}

/// The request in a `WM_COPYDATA`; `None` for another tag or other data.
pub fn from_copydata(tag: usize, bytes: &[u8]) -> Option<Request> {
    (tag == COPYDATA_TAG).then(|| Request::parse(bytes))?
}

/// The instance name for the user `user` (Linux: the uid; Windows: the SID, else the user name):
/// `catav-<uid>`, or `Local\Catav-<user>` in the session's namespace (a backslash in `user`
/// would leave it, so it is replaced).
pub fn instance_name(user: &str, windows: bool) -> String {
    if windows {
        format!("Local\\Catav-{}", user.replace('\\', "_"))
    } else {
        format!("catav-{user}")
    }
}

/// What claiming the name found.
pub enum Claim {
    /// This is the first launch: listen ([`Listener::spawn`]).
    First(Listener),
    /// Another launch has the name and was asked for Settings: end with 0.
    Signalled,
    /// No single instance (the name couldn't be claimed nor its holder reached): run anyway.
    Unavailable(String),
}

/// How long a second launch tries to reach a first that is still starting.
pub const REACH_FOR: std::time::Duration = std::time::Duration::from_secs(3);

#[cfg(target_os = "linux")]
pub use linux::{Listener, claim, user_name};
#[cfg(windows)]
pub use windows::{Listener, claim, user_name};

/// Off Windows and Linux there is no single instance (the app doesn't run there).
#[cfg(not(any(windows, target_os = "linux")))]
pub struct Listener;

#[cfg(not(any(windows, target_os = "linux")))]
impl Listener {
    pub fn spawn(
        self,
        _notify: impl FnMut(Request) -> bool + Send + 'static,
    ) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn claim(_name: &str) -> Claim {
    Claim::Unavailable("not on this OS".to_string())
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{Claim, REACH_FOR, Request};
    use std::io::{self, Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
    use std::time::{Duration, Instant};

    /// The longest request read or written: a word.
    const MAX_REQUEST: usize = 64;
    const IO_TIMEOUT: Duration = Duration::from_secs(1);

    /// The user's uid, for the name.
    pub fn user_name() -> String {
        // SAFETY: a plain query.
        unsafe { libc::getuid() }.to_string()
    }

    /// The first launch's socket.
    pub struct Listener(UnixListener);

    /// The uid at the other end of `stream` (`SO_PEERCRED`).
    fn peer_uid(stream: &UnixStream) -> Option<u32> {
        let mut cred = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: our socket; `cred` and `len` are sized for SO_PEERCRED.
        let ok = unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&raw mut cred).cast(),
                &mut len,
            )
        } == 0;
        ok.then_some(cred.uid)
    }

    fn own_uid() -> u32 {
        // SAFETY: a plain query.
        unsafe { libc::getuid() }
    }

    /// Claims the abstract socket `name`, or asks its holder for Settings.
    pub fn claim(name: &str) -> Claim {
        let addr = match SocketAddr::from_abstract_name(name.as_bytes()) {
            Ok(addr) => addr,
            Err(e) => return Claim::Unavailable(format!("the socket's name: {e}")),
        };
        let until = Instant::now() + REACH_FOR;
        loop {
            match UnixListener::bind_addr(&addr) {
                Ok(listener) => return Claim::First(Listener(listener)),
                Err(e) if e.kind() == io::ErrorKind::AddrInUse => {}
                Err(e) => return Claim::Unavailable(format!("the socket: {e}")),
            }
            match signal(&addr) {
                Ok(()) => return Claim::Signalled,
                Err(Some(why)) => return Claim::Unavailable(why),
                // The holder is gone (or going) between the two calls: claim again, a while.
                Err(None) if Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(50))
                }
                Err(None) => {
                    return Claim::Unavailable("the name's holder doesn't answer".to_string());
                }
            }
        }
    }

    /// Sends "settings" to the holder of `addr`. `Err(None)`: nobody to reach; `Err(Some(why))`:
    /// a holder that isn't ours.
    fn signal(addr: &SocketAddr) -> Result<(), Option<String>> {
        let mut stream = UnixStream::connect_addr(addr).map_err(|_| None)?;
        if peer_uid(&stream) != Some(own_uid()) {
            return Err(Some("another user holds the instance name".to_string()));
        }
        let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
        let mut request = Request::Settings.bytes().to_vec();
        request.push(b'\n');
        stream.write_all(&request).map_err(|_| None)?;
        Ok(())
    }

    impl Listener {
        /// Takes requests on a thread of its own ("catav-instance"), each handed to `notify`
        /// until it says the loop is gone. Only the user's own processes are heard.
        pub fn spawn(
            self,
            mut notify: impl FnMut(Request) -> bool + Send + 'static,
        ) -> io::Result<()> {
            let listener = self.0;
            std::thread::Builder::new()
                .name("catav-instance".into())
                .spawn(move || {
                    for stream in listener.incoming() {
                        let Ok(mut stream) = stream else {
                            continue;
                        };
                        if peer_uid(&stream) != Some(own_uid()) {
                            continue;
                        }
                        let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
                        let mut buffer = Vec::with_capacity(MAX_REQUEST);
                        let read = (&mut stream)
                            .take(MAX_REQUEST as u64 + 1)
                            .read_to_end(&mut buffer);
                        if read.is_err() || buffer.len() > MAX_REQUEST {
                            continue;
                        }
                        if let Some(request) = Request::parse(&buffer)
                            && !notify(request)
                        {
                            return;
                        }
                    }
                })
                .map(drop)
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::{Claim, REACH_FOR, Request, from_copydata, to_copydata};
    use std::cell::RefCell;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HLOCAL, HWND, LPARAM,
        LRESULT, LocalFree, WPARAM,
    };
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken};
    use windows::Win32::System::WindowsProgramming::GetUserNameW;
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW,
        DispatchMessageW, FindWindowExW, GetMessageW, GetWindowThreadProcessId, HWND_MESSAGE, MSG,
        MSGFLT_ALLOW, RegisterClassExW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_COPYDATA, WNDCLASSEXW,
    };
    use windows::core::{HSTRING, PCWSTR, PWSTR, w};

    /// The user's SID (`S-1-5-21-…`), else the user name, else "user".
    pub fn user_name() -> String {
        sid().or_else(login).unwrap_or_else(|| "user".to_string())
    }

    fn sid() -> Option<String> {
        // SAFETY: our own process's token, closed when done; buffers sized by the first call;
        // the SID string freed with LocalFree.
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
            let mut len = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
            // u64s: TOKEN_USER (pointers inside) is read in place, so the buffer is aligned.
            let mut buffer = vec![0u64; (len as usize).div_ceil(8)];
            let got = GetTokenInformation(
                token,
                TokenUser,
                Some(buffer.as_mut_ptr().cast()),
                len,
                &mut len,
            );
            let _ = windows::Win32::Foundation::CloseHandle(token);
            got.ok()?;
            let user = &*(buffer.as_ptr() as *const TOKEN_USER);
            let mut text = PWSTR::null();
            ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
            let sid = text.to_string().ok();
            let _ = LocalFree(Some(HLOCAL(text.0.cast())));
            sid
        }
    }

    fn login() -> Option<String> {
        let mut buffer = [0u16; 257];
        let mut len = buffer.len() as u32;
        // SAFETY: the buffer and its length.
        unsafe { GetUserNameW(Some(PWSTR(buffer.as_mut_ptr())), &mut len) }.ok()?;
        String::from_utf16(&buffer[..len.saturating_sub(1) as usize]).ok()
    }

    /// The first launch's mutex (held for the process's life) and the name its window takes.
    pub struct Listener {
        mutex: HANDLE,
        name: String,
    }

    // SAFETY: the mutex handle is only kept (never used) and may live on any thread.
    unsafe impl Send for Listener {}

    /// Claims the mutex `name`, or asks the first launch's window for Settings.
    pub fn claim(name: &str) -> Claim {
        let wide = HSTRING::from(name);
        // SAFETY: a named mutex of ours; the handle is kept for the process's life (Windows
        // closes it at exit).
        match unsafe { CreateMutexW(None, false, &wide) } {
            // SAFETY: read right after the call that set it.
            Ok(mutex) if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS => {
                return Claim::First(Listener {
                    mutex,
                    name: name.to_string(),
                });
            }
            Ok(mutex) => {
                // SAFETY: our handle to the first launch's mutex, no longer needed.
                let _ = unsafe { windows::Win32::Foundation::CloseHandle(mutex) };
            }
            // A first launch at a higher integrity level (elevated) made it: it exists, and its
            // window takes our message (its filter lets WM_COPYDATA in).
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => {}
            Err(e) => return Claim::Unavailable(format!("CreateMutexW: {e}")),
        }
        // The first launch may still be making its window.
        let until = Instant::now() + REACH_FOR;
        loop {
            // SAFETY: looks for a message-only window by class and title.
            let found = unsafe { FindWindowExW(Some(HWND_MESSAGE), None, CLASS, &wide) };
            if let Ok(hwnd) = found
                && send(hwnd, Request::Settings)
            {
                return Claim::Signalled;
            }
            if Instant::now() >= until {
                // It's there (the mutex says so) but can't be reached: no second cat either way.
                return Claim::Signalled;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    const CLASS: PCWSTR = w!("CatavInstance");

    /// Sends `request` to the window `hwnd` as `WM_COPYDATA`; whether it was taken. The first
    /// launch's process may then bring Settings to the front: this launch, which the person
    /// just started, has the foreground right and hands it over.
    fn send(hwnd: HWND, request: Request) -> bool {
        let mut pid = 0u32;
        // SAFETY: a query on a window; writes the process id it is given.
        if unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) } != 0 {
            // SAFETY: a plain call; failing (no right to hand over) changes nothing.
            let _ = unsafe { AllowSetForegroundWindow(pid) };
        }
        let (tag, bytes) = to_copydata(request);
        let data = COPYDATASTRUCT {
            dwData: tag,
            cbData: bytes.len() as u32,
            lpData: bytes.as_ptr() as *mut _,
        };
        let mut result = 0usize;
        // SAFETY: `data` and the bytes outlive the call, which copies them across.
        let sent = unsafe {
            SendMessageTimeoutW(
                hwnd,
                WM_COPYDATA,
                WPARAM(0),
                LPARAM(&data as *const COPYDATASTRUCT as isize),
                SMTO_ABORTIFHUNG,
                2_000,
                Some(&mut result),
            )
        };
        sent.0 != 0 && result == 1
    }

    /// The listener thread's way to the loop.
    type Notify = Box<dyn FnMut(Request) -> bool>;

    thread_local! {
        static NOTIFY: RefCell<Option<Notify>> = RefCell::new(None);
    }

    extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_COPYDATA && lparam.0 != 0 {
            // SAFETY: WM_COPYDATA's lParam points at a COPYDATASTRUCT for the call's length.
            let data = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
            let len = (data.cbData as usize).min(64);
            let bytes = if data.lpData.is_null() || len == 0 {
                &[][..]
            } else {
                // SAFETY: `cbData` bytes at `lpData`, valid during the message.
                unsafe { std::slice::from_raw_parts(data.lpData as *const u8, len) }
            };
            if let Some(request) = from_copydata(data.dwData, bytes) {
                NOTIFY.with(|n| {
                    if let Some(notify) = n.borrow_mut().as_mut() {
                        notify(request);
                    }
                });
                return LRESULT(1);
            }
            return LRESULT(0);
        }
        // SAFETY: the default handling for our own window.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    impl Listener {
        /// Makes the message-only window on a thread of its own ("catav-instance"), which
        /// takes the requests and hands each to `notify`.
        pub fn spawn(
            self,
            notify: impl FnMut(Request) -> bool + Send + 'static,
        ) -> std::io::Result<()> {
            let Listener { mutex, name } = self;
            let mutex = mutex.0 as usize;
            std::thread::Builder::new()
                .name("catav-instance".into())
                .spawn(move || {
                    // The mutex stays open as long as the process (its handle is in `mutex`).
                    let _ = mutex;
                    NOTIFY.with(|n| *n.borrow_mut() = Some(Box::new(notify)));
                    let title = HSTRING::from(name.as_str());
                    // SAFETY: our class and window, on this thread, which pumps its messages.
                    unsafe {
                        let Ok(module) = GetModuleHandleW(None) else {
                            return;
                        };
                        let class = WNDCLASSEXW {
                            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                            lpfnWndProc: Some(wndproc),
                            hInstance: module.into(),
                            lpszClassName: CLASS,
                            ..Default::default()
                        };
                        RegisterClassExW(&class);
                        let Ok(hwnd) = CreateWindowExW(
                            WINDOW_EX_STYLE(0),
                            CLASS,
                            &title,
                            WINDOW_STYLE(0),
                            0,
                            0,
                            0,
                            0,
                            Some(HWND_MESSAGE),
                            None,
                            Some(module.into()),
                            None,
                        ) else {
                            return;
                        };
                        // A launch at a lower integrity level (UIPI) may still ask.
                        let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, None);
                        let mut msg = MSG::default();
                        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                            DispatchMessageW(&msg);
                        }
                    }
                })
                .map(drop)
        }
    }
}
