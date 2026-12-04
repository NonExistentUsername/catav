# The Windows build under Wine wakes 8,000 times a second (2026-12-04)

Phase 4a ran the Windows build under Wine 10 in Docker, since no Windows PC was at hand. There the
idle probe drew at 20 fps as it should, but its event loop woke about 8,000 times a second and
the app used about 35 % of a core. This note is the investigation (trimmed). In short, **it is
Wine's bug, not ours, and real Windows doesn't have it**. Wine-based CPU and wake-up figures are
meaningless without the workaround below. CI checks the wake-up count on a real Windows runner.

## The cause

It needs nothing of ours. A bare winit 0.30.13 loop with no window, tray, UI Automation or Raw
Input spins the same way under Wine (9,030 wake-ups a second).

1. **winit asks for an internal paint at every message.** Its hidden "thread event target"
   window calls `RedrawWindow(window, NULL, 0, RDW_INTERNALPAINT)` on every message other than
   `WM_PAINT` it handles (`winit-0.30.13/src/platform_impl/windows/event_loop.rs:2490-2492`).
2. **Wine 10.0's server never counts that paint down.** `find_window_to_repaint()`
   (`server/window.c:1115-1135`) clears `PAINT_INTERNAL` when it hands out the internal
   `WM_PAINT`, but doesn't call `inc_window_paint_count(win, -1)`. Every other place that clears
   the flag does: `validate_whole_window`, `RDW_NOINTERNALPAINT` and window destruction.
   `BeginPaint` then finds the flag already cleared and doesn't count it down either. So the
   queue's `paint_count` stays at 1 or more, and `QS_PAINT` stays set for good
   (`server/queue.c:2804-2815`). It survives `ValidateRect`, `UpdateWindow`,
   `RDW_NOINTERNALPAINT` and even `DestroyWindow`, and no window ever gets a `WM_PAINT` for it.
3. **winit's wait returns at once.** It waits with `MsgWaitForMultipleObjectsEx(…, QS_ALLINPUT,
   MWMO_INPUTAVAILABLE)` (`event_loop.rs:751-757`). `MWMO_INPUTAVAILABLE` returns while *any* input
   bit is set, not only for new input. With `QS_PAINT` stuck, every wait returns at once:
   `NewEvents(WaitCancelled)`, nothing to dispatch, `AboutToWait`, wait, and so on.

**Why Windows is fine.** Windows sends an internal `WM_PAINT` once and clears the flag when
`GetMessage` or `PeekMessage` returns it. Microsoft's `WM_PAINT` documentation says: "The system
sends an internal WM_PAINT message only once." `QS_PAINT` then clears, and winit's wait blocks
until the deadline. If it didn't, every idle winit app on Windows would spin at 100 %.

**Our pacing is right.** Across every run, no deadline set in `about_to_wait` was in the past.
Each was 0–50 ms ahead, and the frame and the senses' deadlines advanced correctly.

## The evidence (Wine 10.0, Debian trixie amd64 in Docker, Xvfb)

`catav-desktop.exe --probe idle --seconds 10`: `ENERGY idle catav 34.29%`, `frames 200 (20.0
fps)`, `loop wake-ups 84386`. Repeat runs gave 86,693, 64,818 and 66,137. The frames are paced
right; the loop spins between them.

An instrumented build (counts only, no key content), idle for 10 s:

| | |
|---|---|
| Wake-ups | 66,137 |
| Why the loop woke (`StartCause`) | `WaitCancelled` 65,963; `ResumeTimeReached` 174 |
| Messages dispatched per wake-up | **none: 65,937**; one: 200; more: 0 |
| Messages seen | `WM_PAINT` to the cat's window: 200 (Wine sends one after each `UpdateLayeredWindowIndirect`; Windows doesn't) |
| Queue bits at `about_to_wait` | **`QS_PAINT` (0x0020) at 66,137 of 66,137** |
| Deadlines in the past | **0** |

Bisecting under Wine (wake-ups in 10 s):

| Run | Wake-ups |
|---|---|
| The app, everything on | 64,818–86,693 |
| Without UI Automation, Raw Input, the tray and the pointer poll | 64,264 (`QS_PAINT` every time) |
| … and the cat's window never shown | 67,286 (no messages at all) |
| `ControlFlow::Wait`, no timer | 77,496 (and still 20 fps: something besides the deadline wakes the loop) |
| A bare winit loop, `WaitUntil(+50 ms)`, no window of ours | 90,303 |
| The bare loop with `ValidateRect`, `UpdateWindow`, `RDW_NOINTERNALPAINT` or a filtered `PeekMessage(WM_PAINT)` on winit's window | 88,000–90,000 (`QS_PAINT` still set after each) |

Plain Win32 under Wine, no winit: a window like winit's target, then
`RedrawWindow(RDW_INTERNALPAINT)`.

```
RedrawWindow(RDW_INTERNALPAINT): queue bits 0x0020 (QS_PAINT)
drain: peeked 1 messages, 1 WM_PAINT          <- the internal paint is delivered…
after drain: queue bits 0x0020 (QS_PAINT)     <- …but QS_PAINT stays
MsgWaitForMultipleObjectsEx(50 ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE): 22631 returns in 2 s
MsgWaitForMultipleObjectsEx(50 ms, QS_ALLINPUT, flags 0): 38 returns in 2 s
destroyed: queue bits 0x0020 (QS_PAINT)        <- survives DestroyWindow
```

Without the `RedrawWindow` call it returns 38 times in 2 s with either flag.

## The workaround, for anyone measuring under Wine

**Ruling (2026-12-04): not shipped.** Wine isn't a target, the package stays small and simple,
and real Windows clears the internal paint as Microsoft documents. The cost if that's wrong: CI's
`Loop wake-ups (Windows)` step fails (below).

To get real wake-up and CPU figures under Wine, save this patch and `git apply` it (written
against `f24a568`; it applies to `8f5bbb7` with offsets). Under Wine only, the loop
does its own wait first. It uses `MsgWaitForMultipleObjectsEx` with flags `0`, which wakes for
input that came since the queue was last looked at (winit's last `PeekMessageW` just did that),
until the deadline, rounded up to whole milliseconds. winit's own wait then finds the deadline
passed, or the new message queued. Wine is detected by `ntdll!wine_get_version`. On Windows the
patch costs one `OnceLock` read per loop turn, and Linux compiles none of it. If Wine fixes its
bug, the patch stays correct: it never waits past the deadline and always returns on new input.

```diff
diff --git a/rust/catav-desktop/src/app.rs b/rust/catav-desktop/src/app.rs
index 976d5e7..903ce09 100644
--- a/rust/catav-desktop/src/app.rs
+++ b/rust/catav-desktop/src/app.rs
@@ -231,6 +231,9 @@ impl ApplicationHandler<UserEvent> for App {
                 }
             }
         }
+        // Under Wine, the wait itself (winit's returns at once there: `wine`).
+        #[cfg(windows)]
+        wine::wait_until(wake);
         event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
     }
 }
@@ -1001,6 +1004,64 @@ impl Cat {
     }
 }
 
+/// Wine: winit's wait returns at once, thousands of times a second, and the loop would spin.
+/// winit's hidden window asks for an internal `WM_PAINT` at each of its messages
+/// (`RedrawWindow(RDW_INTERNALPAINT)`); Wine 10's server hands it out without counting the
+/// thread's paints down (`find_window_to_repaint` clears the flag, `paint_count` stays), so
+/// `QS_PAINT` stays set for good, and winit waits with `MWMO_INPUTAVAILABLE`, which returns while
+/// any input is queued. So under Wine the loop waits here first, for new input only (no
+/// `MWMO_INPUTAVAILABLE`), until `wake`; winit then finds the deadline passed or the message
+/// queued, and doesn't wait. Windows sends an internal `WM_PAINT` once and clears the flag:
+/// nothing is done there.
+#[cfg(windows)]
+mod wine {
+    use std::sync::OnceLock;
+    use std::time::Instant;
+    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
+    use windows::Win32::UI::WindowsAndMessaging::{
+        MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS, MsgWaitForMultipleObjectsEx, QS_ALLINPUT,
+    };
+    use windows::core::{s, w};
+
+    /// Whether the app runs under Wine (its ntdll exports `wine_get_version`), asked once.
+    fn running() -> bool {
+        static WINE: OnceLock<bool> = OnceLock::new();
+        *WINE.get_or_init(|| {
+            // SAFETY: lookups in ntdll, which every process has loaded.
+            unsafe {
+                GetModuleHandleW(w!("ntdll.dll"))
+                    .is_ok_and(|ntdll| GetProcAddress(ntdll, s!("wine_get_version")).is_some())
+            }
+        })
+    }
+
+    /// Under Wine: waits until `wake`, or until a message comes that the loop hasn't looked at
+    /// (winit's last `PeekMessageW` looked at the queue just before `about_to_wait`).
+    pub fn wait_until(wake: Instant) {
+        if !running() {
+            return;
+        }
+        let left = wake.saturating_duration_since(Instant::now());
+        if left.is_zero() {
+            return;
+        }
+        // Whole milliseconds, rounded up, so winit then finds the deadline passed (never
+        // INFINITE: the senses' tick is at most half a second away).
+        let ms = u32::try_from(left.as_micros().div_ceil(1000))
+            .unwrap_or(u32::MAX)
+            .min(u32::MAX - 1);
+        // SAFETY: no handles; flags 0: input that came since the queue was last looked at.
+        unsafe {
+            MsgWaitForMultipleObjectsEx(
+                None,
+                ms,
+                QS_ALLINPUT,
+                MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS(0),
+            )
+        };
+    }
+}
+
 /// The system's UI font over the bundled Noto Sans, or the bundled fonts alone; and which.
 fn load_fonts() -> (Arc<dyn Fonts + Send + Sync>, &'static str) {
     #[cfg(windows)]
```

With it, under Wine (10 s probes; CPU under amd64 emulation on an arm64 Mac is noisy, so the
wake-ups are the measure):

| Preset | Wake-ups without | With | CPU without | With | fps |
|---|---|---|---|---|---|
| idle | 86,693 | **427** | 35.5 % | 14.5 % (5.5 % in another run) | 20.0 |
| typing | 81,184 | **791** | 36.5 % | 20.3 % | 30.0 |
| asleep | 84,592 | **220** | 33.7 % | 8.7 % | 10.0 |

The idle run's 427 wake-ups are 201 frames plus about one more per frame, to dispatch the
`WM_PAINT` Wine sends the cat's window after each update (Windows sends none). Input stays prompt:
with notepad focused and 43 characters typed by xdotool, the app read all 86 key events, with a
mean latency of 0.5 ms and a maximum of 4 ms (`GetTickCount`'s granularity). The password watcher
and the tray still came up. On Linux the release binaries with and without the patch are
byte-identical.

## How CI tells

The Windows desktop job runs `catav-desktop.exe --probe idle --seconds 3`. On Windows a healthy
run reads about `PROBE idle frames 60 (20.0 fps), presented 60, present failures 0, loop wake-ups
60-75`: one wake-up a frame, the senses' half-second tick (on frame deadlines, since both are
scheduled from the start), the probe's end and the odd tray or UI Automation message. There's no
`WM_PAINT` per frame, since `UpdateLayeredWindowIndirect` doesn't send one on Windows. The step
`Loop wake-ups (Windows)` fails above 300. If it fails with thousands (the spin gives about 25,000
in 3 s), real Windows spins too and this note's verdict is wrong. The patch's own wait, without
its Wine check, is then the first fix to try. On Linux the smoke run reads about 200 in 5 s.

The step was tried on the Windows build's own output under Wine (Task 11's release build):
`PROBE idle frames 60 (20.0 fps), presented 60, present failures 0, loop wake-ups 29712`, and the
step failed, as it should there. Under Wine the `ENERGY` line's `cycles` part reads 0.00 % (Wine's
`QueryProcessCycleTime` doesn't advance); `GetProcessTimes`' figure is the one the spin inflates.

The upstream fix is one line in Wine: count the internal paint down where
`find_window_to_repaint` clears it. Wine's bug tracker and newer Wine versions weren't checked.
