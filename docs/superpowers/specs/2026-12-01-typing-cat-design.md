# Catav: a typing cat for your Mac (design)

*Status: approved by the user ("go on your own till done") · 2026-12-01*
*"Catav" is a working name, taken from the project folder.*

Items marked **[call]** are decisions Claude made and stated during brainstorming, without the user choosing them. Everything else was decided by the user.

---

## 1. What this is, and why

Catav is a native macOS desk companion. A small black cat sits behind a tiny keyboard in a corner of your screen, above every app. **It presses exactly the keys you press, as you press them.** When you stop typing, it acts like a real cat: it breathes, blinks, looks around, washes its paw and stretches. If you stay away long enough, it curls up and falls asleep. When you come back, it wakes up and starts typing with you again.

**Who it's for:** people who type all day, such as developers and writers. It is a desk companion, not a streaming overlay.

**Why:** the user wants a product good enough to sell, one that feels like Apple made it and could ship with macOS. Version 1 is **local only** (see Non-goals). The closest well-known product is Bongo Cat on Steam. Catav sets itself apart by being native, minimal, alive and exact: it copies the actual keys, not just "a key was pressed." The character must be an original design.

**What success looks like:** the user leaves it running all day, forgets it's an app, and smiles when it reaches for the far `Q` key or wakes up when they sit down.

## 2. Goals, non-goals, anti-goals

### Goals
1. **Exact key mirroring.** Each physical key maps to its spot on the cat's keyboard. The paw reaches it and the key lights up within about 90 ms of the real keypress. Modifier keys and shortcuts are mirrored as well.
2. **A natural cat.** The cat has a real bone skeleton, with procedural and keyframed motion layered together. Natural idle behavior, sleeping and waking. It never fades away.
3. **Feels native to macOS.** System typography, SF Symbols, Liquid Glass in the menu bar popover and Settings, standard macOS Settings layout, careful motion, and full support for light and dark mode.
4. **Light on the machine.** Targets on Apple silicon: under 1% CPU while asleep, under 5% while typing fast, under 80 MB of memory. The builder measures these.
5. **Private by design.** Nothing typed is stored or sent anywhere. Only counts are kept.

### Non-goals (v1)
- No App Store, payments, licensing, trials, "Pro" tier, auto-updates or website. Every feature is unlocked.
- No streamer or OBS mode, no window-perching, no glass-widget mode, no more than one cat, no iOS version.
- No network access of any kind. No telemetry or analytics.
- UI strings in English only, but stored in a String Catalog so translation is easy later. **[call]** The keyboard labels themselves work in every layout from day one.

### Anti-goals (failure even if it "works")
- **Needy.** No hunger, no begging, no guilt, and no system notifications at all.
- **In the way.** It never takes keyboard focus, never blocks a click, and never shows up in the Dock or ⌘-Tab.
- **Keylogger-like.** It never rebuilds or keeps typed text, not even in debug logs.
- **Cheap-looking.** No stutter, no pixelation, no off-brand UI, no "sticker on the screen" feel.
- **A copy.** It must not resemble Bongo Cat's art or poses.

## 3. Constraints

- **Platform:** macOS 26 (Tahoe) or newer, built with Xcode 27.2 and Swift 6 (strict concurrency) on Apple silicon. **[call]**, so it can use Liquid Glass.
- **Keyboard access needs the Input Monitoring permission.** The app uses a *listen-only* Quartz event tap (`CGEvent.tapCreate` with `.listenOnly`) for `keyDown`, `keyUp` and `flagsChanged`. It checks and requests permission with `CGPreflightListenEventAccess` / `CGRequestListenEventAccess`. Some macOS versions only deliver events after the app is relaunched once permission is granted. Onboarding must handle that case.
- **Password fields:** while Secure Event Input is on (password fields, some terminals), macOS doesn't deliver keystrokes to the tap. The cat simply won't see them. See "Covers its eyes" in section 6.6.
- **Human-only steps:** granting Input Monitoring in System Settings, and any keychain prompt for the signing certificate, need the user at the keyboard. Automated verification therefore relies on the demo switch (section 9) and unit tests; real-keystroke checks are a final manual step for the user. If the certificate can't be created/used without a prompt nobody answers, fall back to ad-hoc signing and document that the permission must be re-granted after rebuilds.
- **Code signing:** this Mac has **no code-signing identity**. macOS ties the Input Monitoring permission to the app's signature, so ad-hoc builds lose the permission on every rebuild. **[call]** A one-time script creates a local self-signed code-signing certificate ("Catav Local Signing") in the login keychain, and every build is signed with it so the permission sticks. Keychain or macOS may ask the user to approve once.
- **Existing folder contents:** the project folder has an empty Python/Poetry scaffold (`pyproject.toml`, `poetry.lock`, `src/catav/`, `tests/`). The Swift app goes alongside it. **[call]** Leave the Python files alone; the user can delete them later.
- **No outside services.** Third-party Swift packages are allowed only when they clearly save effort and are stable (see section 8).

## 4. Approaches considered

### How the cat is drawn and animated (the key technical decision)
| | Approach | Trade-off | Outcome |
|---|---|---|---|
| **1** | **Custom bone skeleton in Swift, drawn with Core Animation** (vector `CAShapeLayer` artwork on a `CALayer` tree that mirrors the bones). A small two-bone inverse-kinematics (IK) solver bends each arm to its key. Pose clips are keyframed in code and blended. Springs drive the tail, ears and whiskers. | Sharp at any size, low battery use, no dependencies, and fully writable in code. The cost: grooming, stretching and curl-up poses need hand-tuning in code. | **Chosen.** Claude recommended it; the user left this decision to Claude. |
| 2 | SpriteKit, using its built-in IK reach constraints | Arm-reaching comes for free, but SpriteKit is barely maintained, its vector shapes look rough at small sizes, and a game loop running all day costs battery. | Rejected |
| 3 | Rive (rig authored in the Rive editor, played by the Rive runtime) | The most lifelike motion, but the rig must be made by hand in a visual editor. Claude can't produce `.riv` files, so it would need a human animator. | Rejected for v1. The rig is designed so it could be swapped for this later. |
| 4 | Web view running the HTML/SVG mockup | Fastest to port, but WebKit takes 100+ MB and more energy, and doesn't feel native. | Rejected |
| 5 | Pre-drawn sprite sheets | Can't reach arbitrary keys naturally, needs large assets, and nobody is available to draw the frames. | Rejected |

### Look (user picked with interactive mockups)
"Line" (outline, SF-Symbol-like), "Soft" (warm ginger tabby) and **"Ink" (black cat, glowing eyes, space-gray keyboard)**. **The user picked Ink.**

### Placement (user picked with interactive mockups)
**A: a fixed corner of the desktop, draggable.** B: perched on the active window and hopping between windows. C: inside a frosted-glass widget tile. **The user picked A.**

### Distribution
Options were: App Store freemium, App Store paid, or direct sale with license keys. **The user chose: local app only for now.**

## 5. The character: "Ink"

The reference geometry is in the brainstorm mockups (`.superpowers/brainstorm/*/content/cat-style.html`, choice C, and `placement.html`). They use a 200 × 172 unit canvas. Treat that geometry as the starting point and refine it; don't trace it pixel for pixel.

- **Body:** front-facing seated cat behind the keyboard. Fur `#1F1F22` with a thin light rim (white at 10–12%) so it reads on dark wallpapers, plus a soft contact shadow under the keyboard. Ears have a dusky inner color (`#3B3036`).
- **Face:** large yellow eyes (`#E9D85A`) with vertical slit pupils that widen and narrow with mood, and a small white highlight. Nose `#4A3A40`, a subtle mouth, faint white whiskers at 30%.
- **Keyboard:** space-gray body (`#2C2C2E`), keys `#3A3A3C`, labels `#D1D1D6`. A pressed key **fills with the eye color** and gets a dark label, sinks about 0.7 units, and a small eye-colored **pop-up shows the character typed** above it (toggle in Settings).
- **Sizes:** Small 140 pt, **Medium 180 pt (default)**, Large 240 pt wide. **[call]**
- It looks the same in light and dark mode. Only the rim and shadow strength adapt, plus "Increase Contrast" support.
- **Customizing** (section 6.9) swaps colors and adds accessories while keeping the same minimal, flat Ink style.

### The cat's keyboard
- **[call]** A complete MacBook-style layout without the function row: number row, three letter rows, a modifier row (fn ⌃ ⌥ ⌘, space, ⌘ ⌥ and arrows), plus Tab, Caps Lock, Shift, Return, Delete and Escape. Function keys and Escape light a thin strip along the top edge.
- **Geometry follows the physical keyboard type** (ANSI, ISO or JIS, from `KBGetLayoutType(LMGetKbdType())`).
- **Labels follow the active input source.** They come from `UCKeyTranslate` on the current keyboard layout (`TISCopyCurrentKeyboardLayoutInputSource`) for each virtual key code, and refresh when the input source changes. A Ukrainian layout shows Cyrillic keycaps. At small sizes the labels are very small; the pop-up bubble is what you actually read.
- **Mapping is by physical key code.** The pop-up shows the character actually produced (from `CGEvent` keyboard Unicode), so dead keys and IME input don't break anything.

## 6. Behavior

### 6.1 Rig (skeleton)
Bones: `root → body → chest → neck → head → {ear L, ear R, eyelids, pupils, whiskers}`; `chest → shoulder L/R → upper arm → forearm → paw`; `body → tail (6–8 segments)`. The keyboard is static scenery with animated keys.

Animation is layered, from bottom to top:
1. **Pose clips:** keyframed full-body poses with easing, such as sit, stretch, yawn, groom paw, knead, curl-up sleep, wake-stretch, startle, Enter-tap and ears-flat. Clips cross-fade over 150–400 ms.
2. **Procedural motion:** breathing (slower and deeper when asleep), a blink scheduler with occasional double blinks, gaze, random ear twitches, and spring physics for tail, ears and whiskers.
3. **Typing IK:** while typing, a two-bone IK solver drives each arm to its target key, overriding the arm pose from the current clip. The elbow always bends outward. If a key is farther than the arm can reach, the body leans toward it (up to about 6% of the width), as in the mockup.

Frame rate: up to the display refresh rate while active, about 30 fps when idle or asleep, **fully paused** when the window is hidden or covered, the screen is locked, or the display is asleep.

### 6.2 Typing
- **Which paw:** keys left of the keyboard's center go to the left paw and the rest go to the right paw. If that paw is holding a modifier, the other paw takes the key, reaching across if needed. Space goes to whichever paw is free, alternating.
- **Never falls behind:** each new key retargets the paw immediately from wherever it is; nothing is queued. Paw travel is about 50–90 ms depending on distance. A press stays visible for at least 50 ms.
- **Modifiers and shortcuts:** a modifier key is held down by the paw on its side for as long as you hold it, and the other paw presses the letter. So ⌘C uses both paws.
- **Key repeat (holding a key down):** the paw stays on the key with a tiny tremble.
- **Gaze:** the head and eyes follow the active paw and key.

### 6.3 Reactions to how you type
- **In the zone** (rolling speed over about 70 WPM): ears forward, pupils narrow, slow focused tail lashing.
- **Deleting a lot** (5 or more deletes within 3 s): ears flatten briefly, whiskers pull back, a small huff.
- **Return:** a firm paw tap with a slight body bounce.
- **Startle:** typing while it's asleep wakes it with a quick ears-up and wide eyes, then it types right away. It never drops keys while waking.

### 6.4 Idle life (awake but you're not typing)
- **[call] What counts as "away":** any user input — keys, mouse movement, clicks, scrolling — keeps the cat awake. Idle time comes from `CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: kCGAnyInputEventType)` (no permission needed), so drowsy/asleep timers below mean *no input at all*, not just no typing. Someone reading or browsing keeps an awake cat that watches their pointer.
- **Wake triggers:** typing → startle wake (6.3); pointer movement → gentle wake (eyes open, wake-stretch, then watches the pointer); stroking → slow wake with purr (6.5).
- Eyes and head follow the **mouse pointer**, read from `NSEvent.mouseLocation`. No permission is needed for this.
- **Idle actions** every 8–25 s, chosen by weighted chance and never the same action twice in a row: look around, ear twitch, groom paw, stretch, yawn, tail curl, shift its sitting position, slow blink at you.
- **Drowsy** after 1 minute idle: slow blinks, head drooping, yawns.
- **Asleep** after 2 minutes idle by default (adjustable from 30 s to 15 min): **[call]** curled up with its head on its paws over the keyboard, slow breathing, a faint "z" every few seconds, the odd ear twitch in its sleep.
- **Bedtime:** between 23:00 and 06:00 (adjustable), all idle timings are halved and there are more yawns.

### 6.5 Petting (stroking, no click)
The cat window lets every click pass through (section 7), so **you pet it by stroking**. **[call]** This resolves a conflict between "pet it by clicking" and "clicks go through it", both of which the user accepted.
- Stroking means the pointer is over the cat's head or back and changes horizontal direction 3 or more times within 1.5 s.
- Response: eyes half-close, the head leans into the stroke, a subtle purr vibration, and after a few seconds the paws knead.
- **Purr sound** is optional (off by default) **[call]**. It's synthesized with `AVAudioEngine` (brown noise modulated at about 25 Hz with a soft envelope), so no audio files are needed.
- Stroking a sleeping cat wakes it slowly, with a stretch and a purr.

### 6.6 Covers its eyes for passwords **[call]**, a small addition
While Secure Event Input is on (`IsSecureEventInputEnabled()`, polled about twice a second) **and** there was keyboard activity in the last 3 s (`CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: .keyDown)`), the cat covers its eyes with both paws. When the keyboard goes quiet for 3 s it uncovers and returns to normal idle life, even if Secure Input stays on. So a terminal with "Secure Keyboard Entry" left on for hours gives a cat that politely looks away *while you type there*, not one stuck covering its eyes all day.
- Covering takes priority over typing and idle states, but not over asleep (a sleeping cat stays asleep; the keyboard activity wakes it with the startle, then it covers).
- Keyboard activity under Secure Input counts as activity for the sleep timer and the break-reminder timer.
- The menu bar popover shows one quiet line while Secure Input is on: "Not looking — secure input is on in <App>" (the app comes from `kCGSSessionSecureInputPID` in `CGSessionCopyCurrentDictionary()`; omit the app name if unavailable).

### 6.7 Break reminders (off by default)
After 50 minutes of continuous typing (gaps under 2 minutes still count as continuous; the interval is adjustable), the cat stops, does a big stretch and holds eye contact. It stops when you pause for 1 minute or after 30 s. There are never any notifications.

### 6.8 Being moved
- Holding **⌥** while the pointer is over the cat makes the window accept the mouse. The cat's ears perk up in anticipation.
- **Dragging:** the body hangs a little and the tail swings on its springs. **Dropping:** a small landing squash.
- **Where it goes:** it lands where you drop it, kept fully on screen. The position is saved as the nearest corner plus an offset for each display, so it survives resolution and display changes. **[call]**
- **Default spot:** bottom-right of the main display, just above the Dock.

### 6.9 Customizing
Fur colors: Ink (default), Smoke gray, Ginger, Snow, Calico. Eye colors: Gold (default), Green, Blue, Copper. Accessories: none, headphones, scarf, bow tie, round glasses. Keyboard finish: Space Gray (default), Silver, Midnight. **[call]** for the exact lists. Settings shows a live preview.

## 7. App shell (all native)

- **App type:** an agent app (`LSUIElement`), with no Dock icon and no ⌘-Tab entry.
- **The cat window:** a borderless, non-activating `NSPanel` with a clear background and no system shadow (the cat draws its own). It sits above normal and full-screen app windows but below system menus and alerts (e.g. `.statusBar` level). Collection behavior: `canJoinAllSpaces`, `fullScreenAuxiliary`, `stationary`, `ignoresCycle`. `ignoresMouseEvents = true` except while ⌥ is held with the pointer over the cat. It is hidden from accessibility, since it's purely decorative.
- **Hide and show:**
  - A global hotkey, customizable. **[call]** The builder picks a default that doesn't clash with common shortcuts.
  - "Hide when an app is in full screen" (off by default).
  - "Show Catav" in the menu.
  - Hiding animates: the cat ducks down and the panel slides away. Showing is the reverse.
- **Menu bar extra:** a monochrome cat template icon, opening a Liquid Glass popover with:
  - Today: keys typed, current and average WPM, streak (days with at least 500 keys **[call]**).
  - This week: a 7-day bar sparkline, plus a "Weekly recap" card shown on Mondays.
  - Show/hide cat, "Pause Key Mirroring", "Nap now", Settings…, Quit. Plus the Secure Input line from 6.6 when relevant.
- **Settings window:** standard macOS Settings with SF Symbol tabs:
  - **General:** launch at login (`SMAppService`), size, display, hide shortcut, hide in full screen, key pop-ups on or off.
  - **Cat:** fur, eyes, accessory, keyboard finish, live preview.
  - **Behavior:** fall-asleep delay, bedtime hours, reactions on or off, break reminders with interval, purr sound with volume.
  - **Privacy:** a plain-language promise, permission status with "Open System Settings", "Hide Catav in screenshots and screen sharing", the Secure Input explanation (section 8), "Reset statistics".
  - **About.**
- **First launch:** a short, Apple-style welcome window with the live cat in it:
  1. Hello: the cat waves.
  2. The privacy promise and the "Allow Keyboard Access" button. It watches for permission to be granted, moves on automatically, and offers "Restart Catav" if the tap needs a relaunch.
  3. Pick a size.
  4. "Hold ⌥ to move me. Stroke me to say hi."

  **Without permission,** the cat still lives, idles and sleeps, and the menu shows "Keyboard access needed."

## 8. Data and privacy

- **What is stored:** daily key count, active typing minutes, average and peak WPM per day, and the streak. Never which keys or what text.
- **How speed is measured:** WPM is characters ÷ 5 over a rolling 60 s window of active typing, counting only character-producing keys.
- **Storage:** a small local file in Application Support (JSON or SwiftData, builder's choice), kept for 365 days, with a reset option.
- **Network:** none. The app has no network code.
- **Logs:** no key data, ever.
- **[call] Limits of Secure Input, stated honestly:** some password prompts (e.g. `sudo` in terminals that don't enable Secure Input, some non-native apps) are not protected by macOS, so the cat would mirror those keys. Mitigations: (1) key pop-ups stay **on by default** (the user saw and liked them) but are one toggle away; (2) a Privacy setting **"Hide Catav in screenshots and screen sharing"** (off by default, so people can share their cat) sets the panel's `sharingType = .none` — best effort, as newer capture APIs may ignore it; the Privacy tab says so; (3) the Privacy tab says plainly which prompts macOS protects and which it may not; (4) the menu has **"Pause Key Mirroring"** (cat keeps living, keyboard stays still) in addition to hiding.
- **Dependencies:** Apple frameworks only, except possibly a small, well-known package for the hotkey recorder (e.g. sindresorhus/KeyboardShortcuts) if hand-rolling it isn't worth it. Builder's choice.

## 9. Project, build, verification

- **[call]** The Xcode project is generated with **XcodeGen** (installed via Homebrew, which is present) from a readable `project.yml`.
  - Targets: the app (`Catav`), a pure-Swift module for the rig, animation and behavior (`CatKit`), and unit tests.
- **Signing:** the local self-signed identity described in section 3. Builds are installed to `~/Applications/Catav.app`.
- **Unit tests** must cover the logic that doesn't need a screen: key-code-to-position mapping across ANSI, ISO and JIS; paw assignment including shortcuts; the IK solver (reach, clamping, elbow side); behavior-state transitions with a fake clock; WPM, streak and stats aggregation; stroke detection; corner-anchored placement.
- **Visual verification:** a debug-only "demo" switch that feeds scripted keystrokes, so animations can be checked with screenshots without real typing. Measure the CPU and memory targets (Instruments or `top`) while asleep and while typing fast.
- **Repo:** the folder is not a git repository yet. Claude doesn't commit unless asked.

## 10. Left to the builder
- Final art polish and exact path data.
- All timing and spring constants, and the idle-action weights.
- Internal architecture beyond the module split.
- Whether shapes are rebuilt or only transformed each frame, provided the performance targets are met.
- Exact panel level.
- The hotkey default.
- Stats storage format.
- How the menu bar icon is drawn.
- Order of building, as long as typing-mirroring and the natural idle and sleep cycle work end to end first. That is the heart of the product.
