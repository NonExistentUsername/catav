# Catav

A little black cat that sits in the corner of your Mac's screen and types along with you, pressing the exact keys you press on its own tiny keyboard. When you stop typing it acts like a real cat: it breathes, blinks, washes a paw, stretches, and eventually curls up for a nap. It wakes up when you come back.

- **Native.** Swift 6, AppKit + SwiftUI, Core Animation. No web views, no network access, no telemetry.
- **Light.** About 0.7% CPU asleep, about 1.4% idle, under 5% while you type fast, and roughly 22 MB of memory on Apple silicon.
- **Private.** Keys are used in the moment to move the paws and are never stored, logged or sent anywhere. Statistics are daily counts only.

## Requirements

- macOS 26 or newer, Apple silicon.
- Xcode 27.2, plus [XcodeGen](https://github.com/yonaskolb/XcodeGen) (`brew install xcodegen`).

## Build and run

```sh
make sign-setup   # once: creates a local "Catav Local Signing" identity (macOS may ask to allow keychain access)
make test         # unit tests (logic, geometry, rig, brain, animator, renderer, stats, input)
make run          # debug build, launches the app
make install      # release build into ~/Applications/Catav.app
```

On first launch a short welcome window asks for **Input Monitoring** (System Settings → Privacy & Security → Input Monitoring). If the cat doesn't start typing right after you allow it, quit and reopen Catav; some macOS versions only deliver keys to apps launched after permission was granted.

The signing identity matters: macOS ties the Input Monitoring permission to the app's signature. With `make sign-setup` done, rebuilds keep the permission. Without it, builds are ad-hoc signed and you have to allow access again after each rebuild.

## Using it

- **Move the cat:** hold **⌥ Option** and drag it. It remembers its corner on each display.
- **Pet the cat:** move the pointer back and forth over its head. Turn on *Purr when petted* in Settings for sound.
- **Show or hide:** press **⌃⌥⌘C** (you can change it in Settings), or use the menu bar.
- **Menu bar:** today's keys, typing speed, streak, the week's chart, and a short summary of last week on Mondays. It also has Pause Typing Along, Nap Now, Settings and Quit.
- **Password fields:** macOS hides your keys from every app. The cat covers its eyes while you type there.

## Project layout

| Path | What's there |
|---|---|
| `CatKit/` | Everything testable and renderable: keyboard geometry (ANSI/ISO/JIS), arm IK and springs, the behavior "brain", the animator, the Core Animation renderer, `CatView`, stats, placement math |
| `Catav/` | The app shell: event tap, permission flow, floating panel, menu bar, Settings, onboarding, purr synth |
| `catsnap/` | Command-line renderer: `make snap SCENARIO=typing` writes frame-by-frame contact sheets to `build/snaps/` (`SNAPARGS=--video` adds an MP4; also `idle`, `fallAsleep`, `wake`, `petting`, `secure`, `gallery`, `action:groom`, …, and `icon`) |
| `CatKit/Behavior/States/` | The cat's behavior as a tree of states: one file per state (its pose, procedural life, gaze, idle actions, entry/exit effects, frame rate and menu text), the transition guards, and `StandardTree.swift` (the tree and its ordered transition table) |
| `CatKitTests/BehaviorGolden/` | Recorded tick-by-tick traces of the cat's behavior; any change to them is a behavior change (`make golden-record` re-records, only on purpose) |
| `docs/superpowers/specs/` | The product and behavior-tree design specs |

### Adding a behavior

1. Name it: `extension CatMood { static let watching = CatMood("watching") }`.
2. Describe it in its own file under `CatKit/Behavior/States/`: a `StateSpec` with a parent in the tree, plus only the strategies that differ from the parent (a `PoseStrategy`, a `LifeProfile`, a gaze, a status text, …).
3. Write the condition as a `TransitionGuard` in `Guards.swift`.
4. In `StandardTree.swift`, add the spec to `states` and a `Transition` at the right priority (earlier entries win).
5. Run `make test`. The golden traces show whether the existing states still behave exactly as before.

## Developer switches

- `-CatavDemo typing`: the app types a pangram loop at about 80 WPM through the real input path. Use it to check animation and energy.
- `-CatavDemo sleep`: the cat falls asleep after 20 s of no input.
- `-CatavSnapshotUI <dir>`: renders the menu, Settings and onboarding screens to PNGs (light and dark), then quits.

```sh
build/DerivedData/Build/Products/Debug/Catav.app/Contents/MacOS/Catav -CatavDemo typing
```

## Privacy, precisely

- Catav uses a **listen-only** event tap for key down, key up and modifier changes. It can't change or block your typing.
- A keystroke's character is held in memory for at most 0.3 s, and only while the cat is visible and mirroring, to show the little key pop-up. It is then dropped. Keys typed while the cat is hidden or paused are never queued or replayed.
- The only file written is `~/Library/Application Support/Catav/stats.json`. It holds per-day key counts, active typing seconds and words-per-minute averages. Settings → Privacy can reset it.
- macOS hides keys typed into password fields (Secure Input), so the cat never sees them. A few password prompts aren't protected this way, such as some command-line ones. Use **Pause Typing Along** if you want the cat to keep still.
