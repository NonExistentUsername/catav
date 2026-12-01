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
- **Watching a video:** a few seconds in, a popcorn bucket pops up beside the keyboard and the cat settles in to watch with you, wide awake. After 30 s it starts snacking, slower as the video goes on, and refills the bucket when it runs out. Calls, presentations and keep-awake tools don't count. Turn it off in Settings › Behavior.

## Project layout

| Path | What's there |
|---|---|
| `CatKit/` | Everything testable and renderable: keyboard geometry (ANSI/ISO/JIS), arm IK and springs, the behavior "brain", the animator, `Cat` (the two wired together), the Core Animation renderer, `CatView`, stats, placement math |
| `Catav/` | The app shell: event tap, permission flow, floating panel, menu bar, Settings, onboarding, purr synth |
| `catsnap/` | Command-line renderer: `make snap SCENARIO=typing` writes frame-by-frame contact sheets to `build/snaps/` (`SNAPARGS=--video` adds an MP4; also `idle`, `fallAsleep`, `wake`, `petting`, `secure`, `popcorn`, `popcornRefill`, `popcornEnd`, `gallery`, `action:groom`, …, and `icon`) |
| `CatKit/Behavior/Modes/` | The cat's behavior as a tree of modes: one file per mode (its pose, procedural life, gaze, activities, entry/exit effects, frame rate and menu text), the transition conditions (`Conditions.swift`), and `StandardTree.swift` (the tree and its transition table, ordered by priority bands from `Priority.swift`) |
| `CatKit/Animation/Layers/` | The animator as a pipeline of layers, one file per kind of motion (the mode's pose, breathing, blinking, tail, paws, purr, …). `CatAnimator` runs them in the order the catalog lists them |
| `CatKit/Behavior/Activities/`, `Gestures/` | One file per activity (groom, yawn, …: its weights, duration and animation clip) and per gesture (startle, Return nod, …: its clip). `StandardCatalog.swift` lists everything the cat can do |
| `CatKit/Behavior/Senses/`, `Reactions/` | What the cat senses (stimuli and the projections that keep facts from them) and the reaction rules that turn a stimulus into a gesture |
| `CatKit/Cat.swift` | `Cat`: the brain and the animator, wired once; `CatView`, `TestCat` and the golden runner all hold one |
| `CatKit/Modules/` | Feature modules: one folder per situation, everything it needs in one place. `Popcorn/` is the worked example: its stimulus, fact and projection, condition, mode, activities and clips, activity strategy, the bucket prop and its motion, and `PopcornModule.adding(to:)`, the one place it plugs into the catalog. `BehaviorCatalog.standard` is `.core` plus the modules |
| `CatKitTests/BehaviorGolden/` | Recorded tick-by-tick traces of the cat's behavior; any change to them is a behavior change (`make golden-record` re-records, only on purpose) |
| `docs/superpowers/specs/` | The product and behavior-tree design specs |

### Adding a behavior

Each kind of behavior is one new file plus a few list entries. Run `make test` afterwards: `BehaviorCatalog` rejects broken references when it is built, and the golden traces show whether anything that already existed behaves differently.

- **A mode** (a state the cat is in):
  1. Add a file under `CatKit/Behavior/Modes/`: `extension Mode { static let watching = Mode("watching") }`, plus a `ModeSpec` with a parent in the tree. A mode lists traits, for example `traits: [UsesPose(TypingPose()), Breathing(scale: 1.25, period: 4.3, sighs: true), UsesGaze(LookAtLastKey()), StatusText(String(localized: "…"))]`, and only the ones that differ from its parent go in the list.
  2. Write its condition as a `Condition` in `Conditions.swift`.
  3. In `StandardTree.swift`, add the spec to `specs` and a `Transition` with a priority: a band such as `.ambient`, plus an offset if needed (`.ambient + 20`). Higher wins, and no two transitions may share a priority. A module adds its mode with `ModeTree.adding(_:)` and `adding(transition:)`; there are no list positions to count.
- **A kind of motion** (something new in how the cat moves): add an `AnimationLayer` under `CatKit/Animation/Layers/`. If it varies by mode, give it its own `Trait` with a `standard` value, and read it from the mode in the layer's `enter`. Add the layer to the catalog with `adding(layer:before:)`, naming the layer it should run before; its place in the list is its place in the pipeline. A built-in layer is listed in `LayerSpec.standard` (`CatKit/Animation/AnimationLayer.swift`). `ExtensibilityTests` shows a new layer and trait plugged in this way.
- **An activity** (something the cat does by itself): add a file under `CatKit/Behavior/Activities/` with an `Activity` (name, duration, weights, clip) and its `ClipSpec`, then add the activity to `activities` and the clip to `clips` in `StandardCatalog.swift`. Any activity that can be picked at random changes which activity every later random draw picks, so the golden traces will change: check the new behavior, then re-record them on purpose with `make golden-record` and say so in the commit.
- **A gesture** (a short one-off reaction): add a file under `CatKit/Behavior/Gestures/` with a `Gesture` and its `ClipSpec`, and list the clip in `StandardCatalog.swift`. Listing it in a reaction rule's (or a mode lifecycle's) `gestures` gets its clip checked when the catalog is built; it plays when the rule's `react` or `tick` (or the mode's entry or exit) returns it.
- **A new sense** (something new the cat notices): a `Stimulus` type, a `Projection` that keeps its fact (a `Fact` with an `initial` value, read as `facts[MyFact.self]`), `Condition`s over that fact, and `ReactionRule`s (they only read facts). Add the projection with `adding(projection:)`, each rule with `adding(reaction:clips:)` (the clips of any new gestures it plays), and new modes and transitions with `with(modes:)`. The app's sensor sends the stimulus with `catView.receive(…)`. `ExtensibilityTests.aNewSensePlugsIn` plugs one in end to end.

- **A whole situation** (a new sense with its mood, activities and art): put it in its own folder under `CatKit/Modules/`, with an `enum MyModule { static func adding(to: BehaviorCatalog) -> BehaviorCatalog }` that chains the pieces above, and add it to `BehaviorCatalog.standard` in `StandardCatalog.swift`. `Modules/Popcorn/` is the worked example.
- **A prop** (an object beside the cat, like the popcorn bucket): a `PropID`, a `PropSpec` whose `make` returns a `PropDrawing` (a `back` layer between the cat's body and the keyboard, an optional `front` layer above the paws, and `apply(_ pose:)` each frame), and a `PropSource`, a pure function of the facts that says when it's there and how full. Add them with `adding(prop:)` then `adding(propSource:)`. `PropsLayer` pops props in and slides them away behind the keyboard; motion of your own goes in a layer added with `adding(layer:after: "props")`.

Reactions in the ambient band (`.ambient` ± 50) or lower are rate-limited by the attention budget: none while the person types, at most three in a burst, then one every 20 s. So a large set of behaviors can't make the cat needy.

Behavior tests read best with `TestCat` (`CatKitTests/Support/`): say what happens and when (`press`, `type`, `stroke`, `pointer`, `nap`, `play`), `run(until:)`, then check `mode`, `gestures`, `startedActivities` or `pose`.

## Developer switches

- `-CatavDemo typing`: the app types a pangram loop at about 80 WPM through the real input path. Use it to check animation and energy.
- `-CatavDemo sleep`: the cat falls asleep after 20 s of no input.
- `-CatavSnapshotUI <dir>`: renders the menu, Settings and onboarding screens to PNGs (light and dark), then quits.

```sh
build/DerivedData/Build/Products/Debug/Catav.app/Contents/MacOS/Catav -CatavDemo typing
```

### Debugging behavior

- `make snap SCENARIO=typing SNAPARGS=--trace` prints why the cat did what it did, frame by frame. For example `0.52s  mode idle → typing (500 KeyedRecently)`, `started groom`, or `held back nudge (by NudgeRule): budget`. In code, set `tracing = true` on a `Cat` or `CatView` and read each frame's `output.decisions`.
- `make bench` runs the Release benchmark: the standard cat against one with 500 extra modes, transitions and reaction rules (budget: under 50 µs per frame).

## Privacy, precisely

- Catav uses a **listen-only** event tap for key down, key up and modifier changes. It can't change or block your typing.
- A keystroke's character is held in memory for at most 0.3 s, and only while the cat is visible and mirroring, to show the little key pop-up. It is then dropped. Keys typed while the cat is hidden or paused are never queued or replayed.
- The only file written is `~/Library/Application Support/Catav/stats.json`. It holds per-day key counts, active typing seconds and words-per-minute averages. Settings → Privacy can reset it.
- To notice a video, Catav checks every 2 s, while the cat is on screen, which apps ask macOS to keep the display awake (video players and browsers do while a video plays). It looks at those apps' identifiers only to leave out calls, presentations and keep-awake tools. Only "a video is playing: yes or no" reaches the cat. No window titles or screen content are read, and nothing is kept or sent.
- macOS hides keys typed into password fields (Secure Input), so the cat never sees them. A few password prompts aren't protected this way, such as some command-line ones. Use **Pause Typing Along** if you want the cat to keep still.
