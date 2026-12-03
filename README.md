# Catav

A little black cat that sits in the corner of your Mac's screen and types along with you, pressing the exact keys you press on its own tiny keyboard. When you stop typing it acts like a real cat: it breathes, blinks, washes a paw, stretches, and eventually curls up for a nap. It wakes up when you come back.

- **Native.** Swift 6, AppKit + SwiftUI, Core Animation. No web views, no network access, no telemetry.
- **Light.** About 0.7% CPU asleep, about 1.4% idle, under 5% while you type fast, and roughly 22 MB of memory on Apple silicon.
- **Private.** Keys are used in the moment to move the paws and are never stored, logged or sent anywhere. Statistics are daily counts only.

## Install

Catav is free and open source (MIT). It runs on macOS 26 or newer, on Apple silicon.

1. Download `Catav-<version>.dmg` from the Releases page and open it.
2. Drag **Catav** to **Applications**, then open it from there.
3. macOS will say it can't verify the app. Catav isn't notarized: that needs Apple's paid developer program, and this is a free project. Open **System Settings › Privacy & Security**, scroll to **Security**, and click **Open Anyway** next to Catav (the button shows for about an hour after you tried to open it). You do this once for each version you download.
4. Allow **Input Monitoring** when asked, so the cat can see which keys you press (see "Privacy, precisely" below). Every release is signed with the same certificate, so the permission stays through updates.

To check a download: `shasum -a 256 -c Catav-<version>.dmg.sha256` next to the DMG.

## Build from source

You need Xcode 27.2, [XcodeGen](https://github.com/yonaskolb/XcodeGen) (`brew install xcodegen`) and Rust through rustup (`brew install rustup`; Homebrew's rustup isn't on your `PATH`, and the build finds it anyway). The cat's logic and drawing are a Rust library, built with the toolchain pinned in `rust/rust-toolchain.toml` (Rust 1.92.0): run `cd rust && "$(brew --prefix rustup)/bin/rustup" toolchain install` once. An app you build yourself isn't blocked by macOS at all.

```sh
make sign-setup   # once: creates a local "Catav Local Signing" identity (macOS may ask to allow keychain access)
make test         # unit tests (the Mac shell and the Rust core, with clippy)
make run          # debug build, launches the app
make install      # release build into ~/Applications/Catav.app
```

On first launch a short welcome window asks for **Input Monitoring** (System Settings → Privacy & Security → Input Monitoring). If the cat doesn't start typing right after you allow it, quit and reopen Catav; some macOS versions only deliver keys to apps launched after permission was granted.

The signing identity matters: macOS ties the Input Monitoring permission to the app's signature. With `make sign-setup` done, rebuilds keep the permission. Without it, builds are ad-hoc signed and you have to allow access again after each rebuild.

## Releasing

For the maintainer. A release is a signed DMG on the repository's Releases page, built by GitHub Actions (`.github/workflows/release.yml`) when a version tag is pushed.

1. Once: run `scripts/setup-release-signing.sh`. It creates the "Catav Release" signing identity (self-signed, 10 years) in your login keychain and a password-protected backup in `~/Catav-Release-Signing`, and writes the certificate's public fingerprint to `scripts/release-certificate.txt`: commit that file, and `make dmg` will refuse any release signed with another certificate. **Back the `.p12` and its password up somewhere safe.** Every release must be signed with this same identity: that's what keeps people's Input Monitoring permission across updates. Lose it, and everyone has to allow keyboard access again after the next release. (The script refuses to make a second identity.)
2. Once: in GitHub › Settings › Secrets and variables › Actions, add `RELEASE_P12_BASE64` (the contents of `~/Catav-Release-Signing/RELEASE_P12_BASE64.txt`) and `RELEASE_P12_PASSWORD` (the password the script printed).
3. For each release: set the new version in `project.yml` (`CFBundleShortVersionString`), commit, then tag and push the tag: `git tag v1.0.1 && git push origin v1.0.1`. The workflow checks the tag matches the version, runs the tests, builds and signs the DMG (`make dmg`) and publishes the release with its checksum and install notes (`.github/release-notes.md`).

To build the DMG on your own Mac: `make dmg` (it signs with "Catav Release" from your keychain), then find `build/Catav-<version>.dmg`.

## Using it

- **Move the cat:** hold **⌥ Option** and drag it. It remembers its corner on each display.
- **Pet the cat:** move the pointer back and forth over its head. Turn on *Purr when petted* in Settings for sound.
- **Shortcuts:** the cat carries a little glowing chip from ⌘C (or ⌘X) to ⌘V, stamps a paw on ⌘S, leans on a key you hold down, and startles at Caps Lock shouting (its keyboard's Caps Lock key shows a small green light while Caps Lock is on). Each has its own switch under Settings › Behavior › Reactions to typing; it only ever sees the shortcut, never what you copy or save.
- **Show or hide:** press **⌃⌥⌘C** (you can change it in Settings), or use the menu bar.
- **Menu bar:** today's keys, typing speed, streak, the week's chart, and a short summary of last week on Mondays. It also has Pause Typing Along, Nap Now, Settings and Quit.
- **Password fields:** macOS hides your keys from every app. The cat covers its eyes while you type there.
- **Watching a video:** a few seconds in, a popcorn bucket pops up beside the keyboard and the cat settles in to watch with you, wide awake. After 30 s it starts snacking, slower as the video goes on, and refills the bucket when it runs out. Calls, presentations and keep-awake tools don't count. In winter (December–February, or June–August if your Mac's region is south of the equator) the cat sips tea from a steaming mug instead; choose in Settings › Behavior › Snack.
- **Headphones:** plug in headphones or connect AirPods, and the cat puts on its own pair: paws to the ears, a snap and a content blink (or they simply pop on while you type). Disconnect, and they lift off.
- **Christmas:** from December 20 to 26 the cat wears a Santa hat and gentle snow falls around it, settling on the keyboard's edge and the cat's ears; now and then, while it rests, the cat shakes the snow off. To see it early or keep it longer, set Settings › Behavior › Christmas › When to *Holiday season* (December 1 – January 15) or *Always*. The hat and the snow each have their own switch.
- **Dozing off while typing:** after a long stretch of typing (45 minutes by default, half that at bedtime; pauses under 2 minutes don't break the stretch) the cat nods off at the keys: eyes shut, head bobbing, a little Zzz, its paws still typing every key. After half a minute or so it jerks awake and types attentively for 1–3 minutes; when you pause, it's caught napping and stays awake a while. Choose 20, 45 or 90 minutes in Settings › Behavior.
- **Routines while you're away:** after a minute and a half on its own, the cat doesn't only get sleepy and nap: now and then it eats from a little bowl on the keyboard's edge, has a thorough wash, or hops down behind the keyboard to its litter box (puffs of litter fly up; it pops back looking proud); once in a long while it bats a paper clip on the keyboard's edge while looking at you, and nudges it off. Between long naps it may wake for one, then naps again; at bedtime it mostly sleeps through. Each routine has a rest of its own (a meal at most every 2 hours, the litter box every 3). A video, Nap Now and New Year's midnight come first, and anything you do (a key, the pointer, a stroke) ends a routine at once. Choose how often and which ones in Settings › Behavior.
- **Welcome back:** come back after hours away (1, 2 or 4, your choice) and the cat greets you: ears up, a little hop, a slow blink. If it slept through your absence, the greeting replaces its usual startle.
- **Night eyes:** after sunset the cat and its keyboard dim, and only its glowing eyes and the lit keys stay bright; it fades over about forty minutes at dusk and dawn. Sunset is estimated from your time zone's own city, so no location is needed; for an exact sunset, press **Use My Location** in Settings › Behavior › Night eyes (Clear forgets it). Choose *Always* for a night cat all day.
- **Battery:** on a laptop, below 20 % the cat droops (ears down, heavy lids) while you're not typing, and below 10 % it flops flat on the keyboard's edge; plug in the charger and it perks up, with a little lightning bolt. Nothing happens on a Mac without a battery.
- **Music:** while music plays in a music app (Music, Spotify and the like) or a web browser, with no video playing and no call (the microphone isn't in use), the cat bobs its head along after a few seconds, when you're not typing; with headphones on, it closes its eyes and sways. It can't hear the music, so it keeps a steady beat.
- **Keyboard backlight:** the cat's keyboard can glow like a MacBook's: its legends light up and a soft light spills between the keys. By default it follows your Mac's own keyboard backlight (including dimming when you're away); choose Off or Custom (with a Brightness slider) in Settings › Behavior. The glow shows on the Space Gray and Midnight keyboards; on Silver (Settings › Cat › Keyboard), as on a real silver keyboard, it hardly shows. Reading the Mac's level costs well under a millisecond a second.
- **New Year:** from December 27 to January 7 a string of lights runs around the keyboard and the cat wears a knitted holiday scarf (in place of its own scarf or bow tie). Choose the lights' colors (classic multicolor, warm white, cool white, red & green, blue & silver, gold) and light mode (steady, twinkle, slow fade, chase, waves, alternating flash, random sparkle, or a combination of all) in Settings › Behavior › New Year. On New Year's Eve, from 6 pm, fireworks burst in the sky beside the cat and it glances up at them; in the last ten seconds the number row counts down 0, 9 … 1 in white-gold, and at midnight there's a finale with confetti while the cat holds up a sparkler (it wakes for it, unless you chose Nap Now; while you type, the fireworks play and the cat keeps typing with you). To see it early, set When to *Holiday season* (December 1 – January 15) or *Always* (the fireworks then come every evening).
- **Previews:** in Settings › Behavior, ▶ beside a feature plays what it does — a meal, nodding off at the keys, midnight on New Year's Eve — in a small cat of your own, without waiting for the moment. Pick a scene, change the feature's options and watch them apply, ↻ to replay. The preview is a cat of its own: your desktop cat doesn't notice.
- **Settings › Behavior:** one section per feature (Sleep, Idle life, Petting, Reactions to typing, Break reminders, Popcorn, Headphones, Christmas, New Year, Dozing off while typing, Keyboard backlight, Routines while you're away), each with its switch and, while it's on, its options. A feature that's off takes its effects with it: no Nap Now in the menu without Sleep, no purr without Petting, no video check without Popcorn.

## Project layout

| Path | What's there |
|---|---|
| `CatKit/` | Everything testable and renderable: keyboard geometry (ANSI/ISO/JIS), arm IK and springs, the behavior "brain", the animator, `Cat` (the two wired together), the Core Animation renderer, `CatView`, stats, placement math |
| `Catav/` | The app shell: event tap, permission flow, floating panel, menu bar, Settings, onboarding, purr synth |
| `catsnap/` | Command-line renderer: `make snap SCENARIO=typing` writes frame-by-frame contact sheets to `build/snaps/` (`SNAPARGS=--video` adds an MP4; also `idle`, `fallAsleep`, `wake`, `petting`, `secure`, `popcorn`, `popcornRefill`, `popcornEnd`, `christmas`, `christmasShake`, `newYearGarland`, `newYearGarlandWarm`, `newYearFireworks`, `newYearFinale`, `newYearMidnight`, `dozing`, `backlight`, `backlightLow`, `routineEat`, `routineWash`, `routineLitter`, `holidaySeason`, `gallery`, `action:groom`, …, and `icon`) |
| `CatKit/Behavior/Modes/` | The mode tree's machinery: `ModeSpec` and entries, traits, strategies, the common conditions, and the priority bands (`Priority.swift`) |
| `CatKit/Animation/Layers/` | The animator as a pipeline of layers, one file per kind of motion (the mode's pose, breathing, blinking, tail, paws, purr, …). `CatAnimator` runs them in the order the catalog lists them |
| `CatKit/Behavior/Activities/`, `Gestures/` | The core's own activity (`wave`) and gesture (landing). A feature's activities and gestures (groom, yawn, the startle, the Return nod, …: each one declaration with its clip) live in its module's folder under `CatKit/Modules/` |
| `CatKit/Behavior/Senses/`, `Reactions/` | The core senses (stimuli and the projections that keep facts from them), the `ReactionRule` protocol, the attention budget and the landing rule; a feature's own senses and rules live in its module |
| `CatKit/Cat.swift` | `Cat`: the brain and the animator, wired once; `CatView`, `TestCat` and the golden runner all hold one |
| `CatKit/Modules/` | Feature modules: one folder per feature (`Sleep`, `IdleLife`, `Petting`, `Reactions`, `BreakReminders`, `Popcorn`, `Headphones`, `Christmas`, `NewYear`, `Dozing`, `Backlight`, `Routines`), holding everything it needs and one `BehaviorModule` that registers it. `Popcorn/` is the biggest example. `CoreModule` (`CatKit/Behavior/CoreModule.swift`) is the cat itself, always on. `BehaviorCatalog.standardModules` lists them all |
| `CatKitTests/BehaviorGolden/` | Recorded tick-by-tick traces of the cat's behavior; any change to them is a behavior change (`make golden-record` re-records, only on purpose) |
| `docs/superpowers/specs/` | The product and behavior-tree design specs |

### Adding a behavior

A behavior is a module: a folder under `CatKit/Modules/` with one `BehaviorModule` that registers its parts. `ExtensibilityTests.aCompleteModuleInOneFile` is a whole one in about 50 lines; `Modules/BreakReminders/` is a small real one and `Modules/Popcorn/` a big one.

```swift
struct ZoomiesModule: BehaviorModule {
    var id: ModuleID { .zoomies }
    var title: String { "Zoomies" }          // shown in Settings
    var summary: String { "The cat dashes about when you shake the pointer." }
    var settings: [SettingSpec] { [SettingSpec(Self.fast, title: "Faster")] }   // its options

    func register(into catalog: inout CatalogBuilder) {
        catalog.add(ModeSpec(id: .zoomies, parent: .awake, traits: [UsesActivities(ZoomStrategy())],
                             entries: [Entry(when: When("PointerShaken") { f, t in … }, rank: .ambient.below(.drowsy).above(.batteryLow))]))
        catalog.add(Self.zoom)                              // an activity brings its clip
        catalog.add(projection: ShakeProjection())
    }
}
```

Add the module to `BehaviorCatalog.standardModules` and, if it has a switch, give it a place in `BehaviorCatalog.settingsRanking` (Settings › Behavior's order; a test fails without one), both in `StandardCatalog.swift`. Parts can be registered in any order. `CatalogBuilder.build` checks them all at once and reports every problem together: moods in a band left unordered, missing clips, unknown parents, a layer anchored to a layer that isn't there. The parts, each one declaration:

- **A mode** (a state the cat is in): `ModeSpec(id:parent:traits:entries:)`. Traits (pose, gaze, activity strategy, status text, frame rate) are listed only where they differ from the parent. Each `Entry(from:when:rank:)` says when the cat moves into the mode, and where it ranks among the moods it competes with (`rank: .rest.above(.asleep)`; see the bands below).
- **A condition**: `When("Name") { facts, t in … }`, a pure read of the facts.
- **An activity** (something the cat does by itself) or **a gesture** (a one-off reaction): `Activity(name:weight:sleepyWeight:wakes:clip:)` owns its clip, `ClipSpec("name") { a in Clip(duration:keys:loops:markers:) }`. Weighted activities are picked at random while resting, so a new one changes every later draw and the golden traces: check, then `make golden-record`, and say so in the commit. Activities with weight 0 only play when a mode's strategy or a request picks them.
- **A sense**: a `Stimulus`, a `Fact` (with an `initial` value, read as `facts[MyFact.self]`) and a `Projection` that keeps it. A module keeps its own state this way, and projections also hear `ActivityStarted`, the cat's own actions. The app sends a stimulus with `catView.receive(…)`; a sensor the app polls is declared once as a `PolledSense` on its `SenseLoop` (`AppModel.makeSenses()`: when it's wanted, how often to read, what to send on a change and when it stops being wanted). Random choices come from `facts.random(module, draw:in:)` with a draw counter kept in your fact, never from the time, so a cat with a given seed behaves the same whenever its clock started.
- **A reaction rule**: `catalog.add(reaction:)`; it reads facts and returns a gesture.
- **A prop** (anything the scene shows because of the facts: an object, weather, light): a `Prop` whose `state(facts, at:)` returns how full it is, or nil while it's hidden, and whose `variant(facts, at:)` picks a look (a color set, a light mode; 0 by default). Its `PropDrawing` is made from a `PropScene` (the layout, the keyboard's outline and each key's rect; made again when the keyboard layout changes) and has `parts`, each on a `PropAnchor`:
  - `.backdrop`: behind the whole cat.
  - `.scene`: beside it, under the keyboard.
  - `.onKeyboard`: on the keyboard, under the paws.
  - `.head`, `.leftEar`, `.rightEar`: following the head and ears.
  - `.neck`: in place of the theme's scarf or bow tie.
  - `.leftPaw`, `.rightPaw`.
  - `.foreground`: over everything.

  A drawing animates from `PropPose.clock`, and may light the keyboard by returning `lighting` (a backlight level and keys lit in a color). Add it with `add(prop:)`.
- **Waking the cat**: a module that needs a sleeping cat (a routine, a countdown) adds its id to `facts.wakeCalls` from its projection, while it's on, and lets its own mode (in the `.rest` band, ranked above `.asleep`) take over. Nap Now outranks every call.
- **Hiding**: the pose channel `duck` (0…1; also a clip channel) lowers the cat behind the keyboard, cutting it off at the keyboard's top edge.
- **A layer** (a new kind of motion): an `AnimationLayer`, added with `add(layer:before:)` or `add(layer:after:)`, naming the layer it goes beside. A layer hears clip starts, markers and ends in `clipEvent(_:_:)`; a clip lists `ClipMarker`s (named moments) for it.
- **A preview**: declare `previews` on the module, each a `BehaviorPreview` (a setup on top of the person's options, scripted `PreviewStep`s, a skip over the wait and the `PreviewTarget`s the scene shows). Settings adds its ▶ with no UI code, `make snap SCENARIO=preview:<module>.<id>` renders it, and `PreviewContractTests` holds it to what it shows. The preview's cat runs only its own feature, with a fixed seed.
- **An option**: a `SettingKey<Bool>` or `SettingKey<Double>` with a default, listed in `settings` as a `SettingSpec` (toggle, choice, slider, time of day), shown always, only while a toggle is on (`shownWhen:`), or only for one choice (`shownWhen:equals:`). It appears in Settings › Behavior under the module's switch with no UI code, and is stored under `catav.<module>.<key>` (the switch under `catav.<module>.on`; only values the person changed are stored). Read it in a condition or strategy as `facts.config.modules[MyModule.fast]`; the example's strategy pauses between zooms unless `fast` is on, and `aModuleReadsItsOption` sets it with `config.modules[ZoomiesModule.fast] = true`.

Switches are filters. A module's switch (`BrainConfig.modules`, on by default unless `enabledByDefault` is false) hides its modes' entries, activities, rules and props while it is off, and the cat goes on without it; its facts stay as they were, so turning it back on resumes. Only `CoreModule` can't be switched off.

Bands, from the top: `.physical` 900 (being carried), `.safety` 800 (eyes covered at a password), `.command` 750 (Nap Now, a command from the person), `.attention` 700 (petting), `.wellbeing` 600 (break nudge), `.work` 500 (typing), `.rest` 400 (sleep), `.ambient` 300 (drowsy and other moods), `.fallback` 100 (idle). Within a band, an entry says which moods it beats and which it yields to, `rank: .rest.above(.asleep).below(.watchingVideo)`, and the tree numbers each band's entries from its base upward (+10, +20 …, never past +40). Two entries in one band with no order between them are reported when the catalog is built ("routine and watchingVideo (band 400): say which wins"), so a new mood's author is told exactly which moods to weigh it against; name every mood in the band you compete with directly, so a catalog without one of them (its module left out) still orders the rest. A relation to a mood the catalog doesn't have is moot. Tests and benchmarks may still give a fixed number (`priority: .ambient - 40`), outside a band's ranked range (the base to +40); one inside it is reported, since it would move whenever the band's numbering changes.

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
- `make bench` runs the Release benchmark: the standard cat against one with 500 extra modes, transitions and reaction rules (budget: under 100 µs per frame), and prints a third line for the standard cat with every module setting set explicitly, as the app does. It also times the renderer for an idle cat with and without the Christmas hat and snow (budget: the Christmas props add under 333 µs per frame, one percentage point of a core at 30 fps). Last run on Apple silicon: 17.8 µs per frame without, 21.6 µs with (+3.9 µs). It also times New Year at its busiest (the countdown, the finale's bursts and confetti, with the garland chasing, fading or in waves): +34 to +44 µs per frame. That counts the app's drawing work, not the system's compositing of the layers.
- `make energy` measures real use (at the Large size, so a little above the headline figures, which are for the default size): the Release app shows the cat in a floating panel (Large, bottom-left) for 40 s per preset and prints its own CPU and WindowServer's, without touching the installed app or any setting. Last run (MacBook Pro M4, two runs each): idle 2.0 % → 2.2 % with Christmas (hat and snow), asleep 0.8 % → 1.0 %. WindowServer was busy with other apps (≈45 %), too noisy to show the snow's share. The New Year garland at its busiest light mode (waves) with the scarf: idle 1.7 % → 2.3 %; the keyboard backlight at full: 1.7 % → 1.9 %. `make energy PRESETS="idle idle-backlight"` runs a subset. Those figures are from 1.0.0's Swift app; the Rust core's side by side with it, within the run-to-run noise, is in `docs/superpowers/notes/2026-12-03-mac-energy.md`, and `make energy-ab` repeats that comparison.

## Privacy, precisely

- Catav uses a **listen-only** event tap for key down, key up and modifier changes. It can't change or block your typing.
- A keystroke's character is held in memory for at most 0.3 s, and only while the cat is visible and mirroring, to show the little key pop-up. It is then dropped. Keys typed while the cat is hidden or paused are never queued or replayed.
- The only file written is `~/Library/Application Support/Catav/stats.json`. It holds per-day key counts, active typing seconds and words-per-minute averages. Settings → Privacy can reset it.
- For seasonal touches and night, the cat is told the local date and time as plain numbers (month, day, time of day, the UTC offset and whether daylight saving is on), whether your region is south of the equator, and the coordinates of your time zone's own city from macOS's time-zone table (Amsterdam for Europe/Amsterdam, say). Nothing else about the date or your region reaches it, and nothing is stored.
- Your location is used only if you press **Use My Location** in Night eyes: Catav asks macOS once, rounds it to 0.1° (about 10 km), and keeps it only in its own settings, to work out sunset. It's never sent anywhere; **Clear** stops using it.
- To notice headphones, Catav listens for changes to the Mac's sound output and reads the output device's kind (built-in jack, Bluetooth, USB) and its name, which is used only to recognise headsets and the headphone jack. Only "headphones: yes or no" reaches the cat; the name is never kept or sent, and no permission is needed. A Bluetooth speaker counts as headphones (telling them apart would need Bluetooth permission).
- To notice a video, Catav checks every 2 s, while the cat is on screen, which apps ask macOS to keep the display awake (video players and browsers do while a video plays). It looks at those apps' identifiers only to leave out calls, presentations and keep-awake tools. Only "a video is playing: yes or no" reaches the cat. No window titles or screen content are read, and nothing is kept or sent.
- For **Sync** in Keyboard backlight, Catav reads your keyboard backlight's level about once a second, while that option is chosen and the feature is on, through a macOS framework Apple doesn't document (CoreBrightness). It only reads the level (a number), never changes it, and nothing is kept or sent. If a macOS update removes that framework, Sync simply shows no backlight.
- For Battery, Catav reads the internal battery's level and whether the Mac is on the charger (public IOKit calls) every 30 s while the feature is on. Only those two numbers reach the cat; nothing is kept or sent.
- For Music, Catav asks CoreAudio every 2 s, while the feature is on and the cat is on screen, which apps are playing sound and whether any is using the microphone. It reads only those apps' identifiers, to match them against a short list of music players and web browsers; only "music app / browser / microphone: yes or no" reaches the cat. No audio is ever read, and nothing is kept or sent.
- macOS hides keys typed into password fields (Secure Input), so the cat never sees them. A few password prompts aren't protected this way, such as some command-line ones. Use **Pause Typing Along** if you want the cat to keep still.

## License

MIT. See [LICENSE](LICENSE).
