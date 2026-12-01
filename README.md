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
| `catsnap/` | Command-line renderer: `make snap SCENARIO=typing` writes frame-by-frame contact sheets to `build/snaps/` (also `idle`, `fallAsleep`, `wake`, `petting`, `secure`, `gallery`, `action:groom`, …, and `icon`) |
| `docs/superpowers/` | Design spec and implementation plan |

## Developer switches

- `-CatavDemo typing`: the app types a pangram loop at about 80 WPM through the real input path. Use it to check animation and energy.
- `-CatavDemo sleep`: the cat falls asleep after 20 s of no input.
- `-CatavSnapshotUI <dir>`: renders the menu, Settings and onboarding screens to PNGs (light and dark), then quits.

```sh
build/DerivedData/Build/Products/Debug/Catav.app/Contents/MacOS/Catav -CatavDemo typing
```

## Illustrated art pipeline

The cat can be drawn by an illustrator as rig-ready SVG parts; the app animates them with its own
skeleton. The package to send them is in `docs/art/` (`illustrator-brief.md`, `catav-template.svg`,
`references/`).

```sh
make art-template                       # regenerate docs/art/catav-template.svg from the layout
make catart                             # build the art tool
build/DerivedData/Build/Products/Debug/catart import art.svg --out Catav/Resources/CatArt
make review ART=Catav/Resources/CatArt  # pose sheet + videos of every behavior in build/review/
```

`catart import` lists every problem in the file at once (missing layers or pivots, forbidden SVG
features, colors outside the palette) and writes nothing until there are none. While
`Catav/Resources/CatArt` has no `manifest.json`, the app draws the built-in code-drawn cat.
`make art-placeholder` builds plain stand-in art in `build/` for development; it must never be copied
into `Catav/Resources/CatArt` for a release. Coats and accessories without art are hidden in Settings;
a saved choice returns once its art is imported.

## Privacy, precisely

- Catav uses a **listen-only** event tap for key down, key up and modifier changes. It can't change or block your typing.
- A keystroke's character is held in memory for at most 0.3 s, and only while the cat is visible and mirroring, to show the little key pop-up. It is then dropped. Keys typed while the cat is hidden or paused are never queued or replayed.
- The only file written is `~/Library/Application Support/Catav/stats.json`. It holds per-day key counts, active typing seconds and words-per-minute averages. Settings → Privacy can reset it.
- macOS hides keys typed into password fields (Secure Input), so the cat never sees them. A few password prompts aren't protected this way, such as some command-line ones. Use **Pause Typing Along** if you want the cat to keep still.
