# Password fields on Windows and Linux: what the cat can tell

Written 2026-12-04 for phase 4a's Task 9 (ecosystem study §4, §11 risk 3). While a password field
has the focus, no key reaches the cat's brain, its statistics or its pop-ups, and the cat covers
its eyes, as it does for the Mac's Secure Input (spec §2, §4). The Mac knows exactly: the system's
Secure Input stops the keys. Windows and Linux have no such switch, so `catav-desktop` watches the
focus through the accessibility APIs and asks whether the focused element is a password field.
That is **best effort**: it works where an application reports its fields, and this note lists
where it does.

Each row is marked **verified** (seen in Docker, below) or **expected** (from the platform's docs
or sources, not run). Nothing here ran on Windows: the user can't test now (2026-12-04), so every
Windows row is expected.

## How it works

- **Windows:** UI Automation. A thread of its own joins COM's multithreaded apartment, registers a
  focus handler (`IUIAutomation::AddFocusChangedEventHandler`) with a cache request for
  `UIA_IsPasswordPropertyId` (30019), and reads the focused element once at the start. An element
  whose `IsPassword` is true is a password field. If COM or UI Automation fails, the app can't tell
  ("not detectable"): keys then always pass. Before each loop turn's key-downs, the app also asks
  the OS synchronously whether the window with the focus is a Win32 password edit. It takes the
  foreground thread's focus window (`GetGUIThreadInfo`), and checks that its class is an edit
  (`Edit`, WinForms' `WindowsForms10.EDIT.…`, `RichEdit…`) with the `ES_PASSWORD` style. A hit
  counts as a focused field at once, before UI Automation's event, until the watcher's next word.
  No COM is needed. The class name is read only for the check and isn't kept.
- **Linux:** AT-SPI. A thread of its own asks the session bus for the accessibility bus
  (`org.a11y.Bus.GetAddress`), registers one event with the registry
  (`object:state-changed:focused`), and asks each newly focused object for its role. Role
  `PASSWORD_TEXT` is a password field. The field loses the focus when it says so, when another
  object takes it, or when its application leaves the bus. It never sets `org.a11y.Status.IsEnabled`.
  When the registry restarts (its name gets a new owner), the event is registered again. Without a
  session or accessibility bus, or once the bus closes, the app can't tell. It looks again after
  2 s, then doubles the wait each time, up to once a minute.
- **In the app:** `KeyRoute` runs every key through `KeyGate`. When a field takes the focus, the
  keys held are let go in the cat (no paw stays down) and it gets `SecureInputChanged`. The field's
  keys stop at the gate: the statistics, the brain and the pop-ups never see them. The brain hears
  only that the keyboard is in use (an `ActivityReport`, at most every 0.5 s). That is what the
  Mac's idle poll tells it under Secure Input, and it keeps the eyes covered while the person types.
  While the gate is shut (a field, the lock screen) the keys' text isn't made at all:
  `ToUnicodeEx` and xkbcommon's UTF-8 aren't asked. xkbcommon still sees every key, so Shift or
  Caps Lock pressed in a field still applies after it. The key flow (`rust/catav-desktop/src/flow.rs`)
  takes the keys and the watchers' messages in their order; the tests drive it without a window.
- **Privacy:** only booleans leave the watchers. No application, window or element name, and no
  value or text, is read into the app, logged or kept. When detection fails, stderr gets one line
  with a fixed reason of the app's own.

## Windows (UI Automation): expected

| App or prompt | Reported? | Notes |
|---|---|---|
| Win32 edit control with `ES_PASSWORD` (classic dialogs, WinForms `UseSystemPasswordChar`/`PasswordChar`, installers, KeePass) | yes | UI Automation's Win32 edit proxy maps the style to `IsPassword`. The synchronous `ES_PASSWORD` check sees these fields before the event. |
| WPF `PasswordBox` | yes | |
| UWP / WinUI `PasswordBox` (Settings, Store apps, the Windows Security credential dialog on the normal desktop) | yes | The credential dialog's process wasn't checked for integrity level |
| Chrome, Edge and Electron apps (VS Code, Slack, Teams): `<input type=password>` | yes | **Side effect:** Chromium turns its accessibility tree on when it detects a UI Automation client ([Eric Lawrence](https://textslashplain.com/2021/10/12/accessibility-uia-troubleshooting/)). That costs the browser memory and CPU while the cat runs. Not measured. |
| Firefox: `<input type=password>` | yes | Through its MSAA/IAccessible2 bridge (the protected state). Firefox likely starts its own accessibility engine too (unverified). |
| UAC prompts, the sign-in and lock screens, Ctrl+Alt+Del (the secure desktop) | not seen | Their keys don't reach the app either (another desktop), and the session's lock already lets go of every key (Task 8) |
| Elevated (administrator) windows | not seen | UIPI keeps a normal-integrity client from their events. Their keys don't reach a normal-integrity app either (ecosystem study §4, expected). |
| Console prompts (`runas`, `ssh`, `git` credentials in cmd, PowerShell, Windows Terminal) | no | Turning echo off is a console mode, not an element. Keys reach the cat (pop-ups are off by default). |
| Java Swing `JPasswordField` | no | Only with the Java Access Bridge on |
| Games and custom-drawn UI | no | |

## Linux (AT-SPI)

| App or prompt | Reported? | Status |
|---|---|---|
| GTK 3 `GtkEntry` with visibility off (Python GTK 3.24) | yes | **verified**: Tab into and out of the field, switching to another window, the app closing, the app killed (`SIGKILL`) |
| zenity 3.44 `--password`, `--forms --add-password` (GTK 3) | yes | **verified** |
| GTK 4 `GtkPasswordEntry` (GTK 4.8) | yes | **verified** |
| GTK 4 `GtkEntry` with visibility off | **no** | **verified**: GTK 4 keeps its role a text box. GTK 4 apps that hide text in a plain entry aren't detected. |
| Qt 5 `QLineEdit` with `EchoMode::Password` under X11 (Qt 5.15) | yes | **verified**, with `IsEnabled` and `ScreenReaderEnabled` false. Qt on X11 connects when the accessibility bus has put its address on the root window, which at-spi-bus-launcher does on X11. Also verified with `QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1`. |
| Qt apps on native Wayland (Plasma 6) | only with a screen reader or accessibility on | expected (Qt's own check). Qt apps under XWayland behave as on X11. |
| GTK 3 polkit agents, pinentry-gtk, LibreOffice (gtk3 backend) dialogs | yes | expected (GTK 3) |
| GNOME Shell's own prompts (polkit, keyring unlock, the lock screen) | unknown | expected only if GNOME Shell's accessibility bridge is loaded. Not checked. |
| Chrome, Chromium, Electron apps, Firefox | no | expected: they build their accessibility tree only when the session's accessibility is on (`IsEnabled`) or a screen reader runs, read at start-up (ecosystem study §4). The app doesn't switch it on. |
| Terminals: `sudo`, `ssh`, `passwd` prompts (GNOME Terminal, Konsole, xterm) | no | expected: turning echo off is invisible to AT-SPI |
| Java apps | no | Only with the ATK wrapper set up |

In Docker, the message reached the watcher about 10 ms after the focus moved (an `xdotool` Tab).

## Gaps and side effects

- **The first keys can win the race.** The gate closes when the watcher's message reaches the
  loop.
  - **The window:** the event's latency (about 10 ms in Docker, from the focus moving to the
    message). On Linux, add the watcher's own `GetRole` call, which waits up to its 2 s timeout for
    an application that is slow to answer.
  - **Who loses:** a person who Tabs into a field and types at once might lose one key. Auto-type
    tools (KeePass, password managers typing the password a few ms after focusing the field) can
    slip the first 1–3 characters.
  - **What leaks** for those keys: they are counted in the statistics; with pop-ups on (off by
    default) a pop-up shows the character; and the cat's paw moves to the key's position, which
    anyone watching can see.
  - **The Windows mitigation:** the synchronous `ES_PASSWORD` check (How it works). It runs before
    each turn's key-downs, so for classic Win32, WinForms and rich edits no key slips through.
    XAML/WPF `PasswordBox`, browsers and every Linux field still depend on the event.
- **Windows: the last keys as the focus leaves (fixed in the final review's fix wave).** The
  watcher's "focus left" reaches the loop as a posted message, and Windows hands a thread posted
  messages before the input still pending. So the field's last keys could be judged after the gate
  had opened: Raw Input records already queued for the loop's turn, and `WM_INPUT` messages still
  in Windows' queue behind the message. An auto-typed password and its Tab (KeePass
  `{PASSWORD}{TAB}`), or a loop stalled for a few ms, would have counted those characters, moved
  the paws and shown them as pop-ups. Now the records waiting when a watcher's message comes are
  taken with the gate shut whenever it is shut before or after the message, and the gate opens only
  150 ms after a field loses the focus (`EXIT_HOLD`). The records behind the message come at once
  after it, however long the loop stalled. The cost: a key typed within 150 ms of leaving a field
  is dropped like the field's (its key-up too), and the eyes uncover 150 ms later. Linux has no such
  gap: its keys and the watcher's messages come through one channel, in the order they were sent.
  Tested in `rust/catav-desktop/tests/flow.rs`
  (`keys_queued_before_a_focus_left_message_are_dropped`).
- **The focus at start-up:** Windows reads the focused element when the watcher starts. Linux has
  no cheap AT-SPI call for the current focus, so a field focused before the app starts counts only
  from the next focus change.
- **A field that changes its role while focused** (a "show password" toggle) isn't followed until
  the focus moves.
- **Not detectable means keys pass.** When the watcher can't tell, or its bus closes, no field
  counts as focused. Failing closed would leave the cat ignoring every key until the next launch.
  The tray (Task 10) can show the state: `KeyRoute::detection()`.
- **Windows: Chromium and Edge accessibility.** Listening for focus events turns Chromium's
  accessibility tree on (memory and CPU in the browser). The ecosystem study wants a ruling if the
  cost is visible. It can't be measured here: it goes on the user's Windows try checklist (Edge's
  memory and CPU with and without the cat running).
- **Linux: starting the accessibility bus.** `GetAddress` D-Bus-activates at-spi-bus-launcher when
  the session hasn't started it. GNOME, KDE Plasma, Cinnamon and Xfce start it at login, so on
  those desktops nothing changes. Where the app does start it under X11, the launcher publishes the
  bus on the root window, and Qt apps started later then switch their accessibility on (seen in
  Docker). `IsEnabled` and `ScreenReaderEnabled` were read back false after the runs.
- **Linux: the lock screen.** The key reader (evdev, Task 8) reads every key of the active session,
  including the ones typed into a lock screen that runs in the same session (GNOME Shell's, KDE's).
  Whether AT-SPI reports that field is unknown (see the GNOME Shell row). Since Task 10 the gate
  doesn't depend on that: while the session is locked (logind's `LockedHint` on the session's
  object, or any screen saver's `ActiveChanged`: freedesktop, GNOME, Cinnamon, MATE, Xfce) every
  key stops at the password gate, the held keys are let go and the eyes covered. The session's
  object is the real one, `…/session/_3<id>`, even when the app knows neither its session id nor
  logind its process (an app in a `systemd --user` scope): logind's `auto` alias is asked its
  `Id`, since `PropertiesChanged` comes only from the real object. A screen saver whose bus name
  goes away counts as inactive
  (`rust/catav-desktop/src/secure/lock.rs`, `KeyRoute::set_locked`; tested against a fake logind
  and screen saver on a live bus). Gaps: the lock's D-Bus signal and the key reader's keys reach
  the loop on different threads, so a key typed within milliseconds of the lock can pass; without
  logind (or elogind) and without a screen saver service on the bus the lock isn't seen (one
  stderr line says so); a locker that switches to another VT (light-locker, the display manager's
  greeter) takes the devices' ACL instead, which Task 8 already handles.
- **Windows: the lock screen** is the secure desktop, where Raw Input doesn't reach. The session's
  `WTS_SESSION_LOCK` also shuts the same gate until `WTS_SESSION_UNLOCK` (Task 10), besides
  letting go of the held keys (Task 8).

## What was run (Docker, arm64, Debian bookworm)

- A session bus (`dbus-run-session`), with at-spi2-core 2.46 D-Bus-activated (the bus launcher,
  then the registry on the accessibility bus), under Xvfb with openbox, apps focused with `xdotool`.
- `atspi_reports_password_text_focus` (`rust/catav-desktop/tests/secure.rs`): a fake application
  on the real accessibility bus, with a `PASSWORD_TEXT` object and a `TEXT` object, sends focus
  events. The watcher reports a focused field, a field losing focus, another object taking focus,
  and the application leaving the bus. In CI (no session bus) it is skipped, and it says so.
- A scratch watcher binary (outside the repo) printing the watcher's booleans, run beside real
  apps: GTK 3 and GTK 4 Python windows (an entry and a password entry, Tab between them), zenity,
  and a Qt 5 window. The rows marked verified above come from this.
- The app itself: `catav-desktop --probe idle` beside a GTK 3 window whose password entry took and
  lost the focus twice printed `PROBE idle password fields: watched, 4 focus changes`. The Xvfb
  smoke run without a session bus prints `password fields: not detectable, 0 focus changes`.

## For the README (Task 11)

The cat covers its eyes and ignores the keyboard while a password field has the focus, wherever
the app can tell: on Windows most apps and browsers, on Linux GTK and (under X11) Qt apps, but
not browsers or terminals. Key pop-ups are off by default for this reason.
