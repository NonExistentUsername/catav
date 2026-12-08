# Catav

<p align="center">
  <img src="docs/images/catav.gif" width="400" alt="A black cat wakes up, presses each key of 'hello catav' on its own little keyboard as it is typed, taps Return, and dozes off again">
</p>

<p align="center"><b>A tiny cat that types along with you.</b><br>
Every key you press, on its own keyboard. For Mac, Windows and Linux. Free, open source, and it never sends anything anywhere.</p>

Catav sits in a corner of your screen, above your windows, and mirrors your typing key for key, in your keyboard's layout. When you stop, it behaves like a real cat: it breathes, blinks, washes a paw, stretches, and eventually curls up for a nap. It wakes up when you come back.

- **Exact keys.** The keys you press light up on its keyboard as its paws hit them. A shortcut takes both paws, Return gets a firm tap, and a run of Backspace flattens its ears.
- **A real cat in the quiet moments.** Grooming, yawns and naps, a hat and snow at Christmas, popcorn while you watch a video (on the Mac), and more, each with its own switch in Settings.
- **Private.** Keys move the paws in the moment and are never stored, logged or sent. No network access, no telemetry, no account. The statistics are daily counts only.
- **Light and native.** On the Mac, a SwiftUI menu bar app drawn with Core Animation: about 0.7% CPU asleep, 1.4% idle and under 5% while you type fast, with roughly 22 MB of memory on Apple silicon. On Windows and Linux, one small program (under 10 MB) that draws the cat itself: no web views, no GPU stack.

## Install

Catav is free and open source (MIT). Every release is on the Releases page, with one file per platform. Replace `<version>` below with the release's number.

| You have | Download |
|---|---|
| A Mac (macOS 26 or newer, Apple silicon) | `Catav-<version>.dmg` |
| Windows 10 or 11 (x86-64) | `Catav-<version>-windows-x86_64.msi`, or the portable `Catav-<version>-windows-x86_64.zip` |
| Ubuntu, Debian or Linux Mint (x86-64) | `catav_<version>-1_amd64.deb` |
| Fedora (x86-64) | `catav-<version>-1.x86_64.rpm` |
| Arch Linux (x86-64) | `catav-bin` from the AUR |
| Another Linux (x86-64) | `catav-<version>-linux-x86_64.tar.gz` |

**It hasn't been tried on a real Windows PC or a real Linux machine yet.** The Windows and Linux builds are tested by CI, on a virtual display on Linux, and each package is installed and removed there, but expect rough edges.

### Mac

1. Download `Catav-<version>.dmg` from the Releases page and open it.
2. Drag **Catav** to **Applications**, then open it from there.
3. macOS will say it can't verify the app. Catav isn't notarized: that needs Apple's paid developer program, and this is a free project. Open **System Settings › Privacy & Security**, scroll to **Security**, and click **Open Anyway** next to Catav (the button shows for about an hour after you tried to open it). You do this once for each version you download.
4. Allow **Input Monitoring** when asked, so the cat can see which keys you press (see "Privacy, precisely" below). Every release is signed with the same certificate, so the permission stays through updates.

### Windows

Either file works; neither is signed, so SmartScreen says "Windows protected your PC" the first time. Click **More info**, then **Run anyway**.

- **The installer, `Catav-<version>-windows-x86_64.msi`:** double-click it. It installs for all users into `Program Files\Catav` (Windows asks for an administrator once) and adds a Start Menu shortcut: start Catav from the Start menu when the installer finishes. Installing a newer release's `.msi` upgrades in place. Uninstalling it (Settings › Apps) removes the app and the **Open at login** entry of the user who runs the uninstall. Your settings stay in `%APPDATA%\Catav`; delete that folder if you want them gone.
- **The portable zip, `Catav-<version>-windows-x86_64.zip`:** unzip it anywhere and run `catav-desktop.exe`. Nothing is installed. To remove it, first turn off **Open at login** in Settings (or delete the `Catav` value under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`), then delete the folder, and delete `%APPDATA%\Catav` if you want the settings gone too.

Catav needs no permission on Windows to see the keyboard.

### Ubuntu, Debian and Linux Mint

```sh
sudo apt install ./catav_<version>-1_amd64.deb
```

Then start **Catav** from the application menu, or run `catav-desktop`. To remove it: `sudo apt remove catav`.

### Fedora

```sh
sudo dnf install ./catav-<version>-1.x86_64.rpm
```

Then start **Catav** from the application menu, or run `catav-desktop`. To remove it: `sudo dnf remove catav`.

### Arch Linux

`catav-bin` is on the AUR. It installs the binary the release's CI built and tested, so it needs no Rust toolchain. (The release's `catav-bin-<version>-aur.tar.gz` is the package's recipe, for whoever publishes it to the AUR; you don't need it.)

```sh
yay -S catav-bin
# or, without a helper:
git clone https://aur.archlinux.org/catav-bin.git && cd catav-bin && makepkg -si
```

Then start **Catav** from the application menu, or run `catav-desktop`. To remove it: `sudo pacman -R catav-bin`.

### Other Linux

Download `catav-<version>-linux-x86_64.tar.gz`, run `tar -xzf catav-<version>-linux-x86_64.tar.gz`, then `catav-desktop/catav-desktop`. The folder has the app, its keyboard rule, `catav.desktop`, icons, the licenses and `THIRD-PARTY-NOTICES.txt`. The keyboard rule needs installing by hand (see "Linux: let the cat see the keyboard" below).

### What the Linux packages and the tarball need

Catav runs on X11 or XWayland, which GNOME, KDE Plasma 6, Cinnamon and Xfce all have. The packages ask for the X libraries it loads at run time (libxkbcommon-x11 and the rest), so your package manager fetches them; with the tarball, install libxkbcommon-x11 yourself if your desktop doesn't have it. The Linux build is for x86-64, and for glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 38).

### What the Linux packages grant

Each package installs `/usr/bin/catav-desktop`, a desktop entry and an icon named `catav`, and a udev rule, `/usr/lib/udev/rules.d/70-catav-input.rules`. The package reloads udev when it is installed or removed (on Arch, pacman's own hook does it). **Be aware what that rule grants:** it gives the person at the computer read **and write** access to every keyboard: every program you run, not only Catav, every key you type in every app, and inject keystrokes as if you typed them. Catav opens the keyboards read-only, counts keys, mirrors them on the cat, and stores, logs and sends nothing typed. **Removing the package removes the rule, but access already granted lasts until you restart the computer (or unplug and replug the keyboard).** If you copied the rule to `/etc/udev/rules.d/` by hand, delete that copy too: `sudo rm /etc/udev/rules.d/70-catav-input.rules`.

If the rule hasn't taken effect when Catav starts (its tray menu says **Keyboard not readable**), run `sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=input`, or log out and in. Settings › Privacy and the first-run window say so too. Until the cat can read the keyboard it doesn't type along (it still breathes, naps and can be petted).

### Checking a download

`SHA256SUMS.txt` on the Releases page lists the checksum of every file. Put it next to the files you downloaded, then:

- Linux: `sha256sum -c SHA256SUMS.txt --ignore-missing`
- Mac: `shasum -a 256 -c SHA256SUMS.txt --ignore-missing`, or for the DMG alone `shasum -a 256 -c Catav-<version>.dmg.sha256`
- Windows (PowerShell): `Get-FileHash .\Catav-<version>-windows-x86_64.msi -Algorithm SHA256`, and compare the hash with its line in `SHA256SUMS.txt`.

### Building it yourself

To build the Windows or Linux app, run `cd rust && cargo build --release -p catav-desktop`. Linux also needs `pkg-config`, `libxkbcommon-dev` and `libxkbcommon-x11-dev`. For the Mac, see "Build from source" below.

### Using it on Windows and Linux

It sits in a corner of the screen and types along, and it has Settings, statistics and a shortcut to hide it.

Hold **Alt** and drag the cat to move it; it remembers its corner. Stroke its head to pet it. A left click on the tray icon opens the **statistics** (keys today, speed, the streak, the week, and Nap Now, Settings… and Quit Catav); a right click opens its menu, which also has **Show Cat** and **Pause Typing Along**. Starting the app again brings a hidden cat back and opens Settings, so it also works where the desktop has no tray. **Ctrl+Alt+Win+C** (**Ctrl+Alt+Super+C** on Linux) hides and shows the cat; **Settings › General** has **Open at login** and the shortcut's recorder, and the cat's size. The rest of **Settings** (Cat, Behavior, Privacy and About) is the Mac's: the cat's fur, eyes and accessory, each feature's switch and options with a ▶ preview, and where your typing stays. The keycaps follow your keyboard's layout. The **first-run window** shows at start until you press **Start** on its last step: it says what the cat reads and keeps (nothing typed is saved or sent), shows how to let the cat read the keyboard on Linux (the commands below, with a Copy button) or the SmartScreen warning on Windows, lets you pick a size and gives three tips. Closing it early shows it again at the next launch. The app keeps its settings and daily key counts in `%APPDATA%\Catav` (Windows) or `~/.config/catav` (Linux). Nothing typed is stored, logged or sent, and the app never goes online.

**Key pop-ups are off.** The Mac shows a little pop-up of each key you type. Windows and Linux can't always tell when you're typing into a password field (below), so the pop-ups are off there; **Settings › General** has the switch if you want them.

**Linux: let the cat see the keyboard.** The cat reads key presses from the keyboard devices (`/dev/input/event*`): on Wayland that's the only way an app can see keys typed into other apps. Only root (and the `input` group) can read them by default. The packages install the rule that changes this (above). With the tarball you install it by hand: `70-catav-input.rules` is in the `catav-desktop/` folder, and it gives the person at the computer that access:

```sh
sudo cp catav-desktop/70-catav-input.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=input
```

Then log out and back in. The rule tags each keyboard `uaccess`. systemd-logind then gives the user of the active session read and write access to the keyboards, and takes it back while another user's session is active; what that grants is described under "What the Linux packages grant". To take the access back, delete `/etc/udev/rules.d/70-catav-input.rules` and run the two commands again; access already granted lasts until you restart the computer (or unplug and replug the keyboard).

The other way is to join the `input` group (`sudo usermod -aG input $USER`, then log out and in). It grants the same access without the rule, but to every input device (mice and touchpads too), and in every session of yours, even while someone else is using the computer. The rule is the narrower choice.

On Windows the cat needs no permission; if the tray still says the keyboard isn't readable, quit Catav and start it again.

**GNOME: the tray icon.** GNOME has no tray of its own. Ubuntu turns on its AppIndicator extension; on Fedora and other GNOME desktops, install the "AppIndicator and KStatusNotifierItem Support" extension to see Catav's icon. Without it, start Catav again to bring a hidden cat back, and quit it with `pkill catav-desktop`. KDE Plasma, Cinnamon and Xfce show the icon in their panels.

**Password fields.** While a password field has the focus, the cat covers its eyes, and the keys you type there don't reach it: no paws, no counting, no pop-ups. It ignores the keyboard the same way while the screen is locked. Windows and Linux have nothing like the Mac's Secure Input, so Catav asks the accessibility interface (UI Automation on Windows, AT-SPI on Linux) whether the focused field is a password field. That works in most Windows apps and browsers, and on Linux in GTK apps and (on X11 or XWayland) Qt apps. It doesn't work in Linux browsers and terminals, or in console password prompts anywhere, and a key typed the instant a field takes the focus can slip through. On Windows, Chrome and Edge turn on their accessibility support when Catav watches the focus, which may cost them some memory and CPU. Details: [docs/superpowers/notes/2026-12-04-password-fields.md](docs/superpowers/notes/2026-12-04-password-fields.md).

If the tray menu says **Password fields: detection unavailable**, Catav couldn't reach that interface (on Linux, the session's accessibility bus, which GNOME, KDE Plasma, Cinnamon and Xfce start at login). Keys typed into password fields then reach the cat like any others. Choose **Pause Typing Along** while you type a password, or quit the cat.

**Not there yet:** music, the keyboard backlight and the popcorn bucket are Mac-only for now (Settings says "Not available on this system"), and the purr has no sound yet.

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

For the maintainer. One version tag makes GitHub Actions (`.github/workflows/release.yml`) run CI, which builds and install-tests every package, build and sign the Mac DMG, and then publish them all on the repository's Releases page: `Catav-<version>.dmg` (with its `.dmg.sha256`), `Catav-<version>-windows-x86_64.msi` and `.zip`, `catav_<version>-1_amd64.deb`, `catav-<version>-1.x86_64.rpm`, `catav-<version>-linux-x86_64.tar.gz`, `catav-bin-<version>-aur.tar.gz` and `SHA256SUMS.txt`. A tag runs the whole of CI first, so expect about 45 minutes. CI doesn't run on ordinary pushes: it runs inside a release or a rehearsal (below), or by hand (`gh workflow run CI --ref <branch>`, or **Run workflow** on the Actions tab).

**Once, for the Mac:**

1. Run `scripts/setup-release-signing.sh`. It creates the "Catav Release" signing identity (self-signed, 10 years) in your login keychain and a password-protected backup in `~/Catav-Release-Signing`, and writes the certificate's public fingerprint to `scripts/release-certificate.txt`: commit that file, and `make dmg` will refuse any release signed with another certificate. **Back the `.p12` and its password up somewhere safe.** Every release must be signed with this same identity: that's what keeps people's Input Monitoring permission across updates. Lose it, and everyone has to allow keyboard access again after the next release. (The script refuses to make a second identity.)
2. In GitHub › Settings › Secrets and variables › Actions, add `RELEASE_P12_BASE64` (the contents of `~/Catav-Release-Signing/RELEASE_P12_BASE64.txt`) and `RELEASE_P12_PASSWORD` (the password the script printed).

**Once, for the AUR:** make an account on aur.archlinux.org and add an SSH public key to it.

**For each release:**

1. Run `scripts/set-version.sh X.Y.Z`. It writes the version into `project.yml` (`CFBundleShortVersionString`), `rust/catav-desktop/Cargo.toml` and `rust/Cargo.lock`. Commit.
2. Optionally rehearse: push the commit to a branch named `release-test/<name>` (`git push origin HEAD:release-test/<name>`). It runs everything a release does, including the files and their `SHA256SUMS.txt`, and publishes nothing. Delete the branch afterwards (`git push origin --delete release-test/<name>`).
3. Tag and push the tag: `git tag vX.Y.Z && git push origin vX.Y.Z`. `scripts/check-version.sh` stops the run if the tag and the files' versions disagree.
4. Publish to the AUR. Download `catav-bin-<version>-aur.tar.gz` from the release, then:

   ```sh
   git clone ssh://aur@aur.archlinux.org/catav-bin.git
   tar -xzf catav-bin-<version>-aur.tar.gz --strip-components=1 -C catav-bin
   cd catav-bin && git add PKGBUILD .SRCINFO && git commit -m "catav-bin <version>" && git push
   ```

   The tarball holds `catav-bin/PKGBUILD` and `catav-bin/.SRCINFO`. The PKGBUILD's checksum is that of the release's own `catav-<version>-linux-x86_64.tar.gz`.

To build the Mac DMG on your own Mac: `make dmg` (it signs with "Catav Release" from your keychain), then find `build/Catav-<version>.dmg`.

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
| `rust/catav-core/` | The cat's logic, in Rust: keyboard geometry (ANSI/ISO/JIS), arm IK and springs, the behavior "brain" (modes, activities, reactions, senses), the animator, `Cat` and `CatSession` (the two wired together), stats, placement math |
| `Catav/` | The app shell: event tap, permission flow, floating panel, menu bar, Settings, onboarding, purr synth |
| `rust/catav-core/src/modules/` | Feature modules: one folder per feature (`sleep`, `idle_life`, `petting`, `reactions`, `break_reminders`, `popcorn`, `headphones`, `christmas`, `new_year`, `dozing`, `keyboard_backlight`, `routines`, and the smaller `battery`, `music`, `night_eyes`, `welcome_back`), holding everything it needs and one `BehaviorModule` that registers it. `popcorn/` is the biggest example. `core_module.rs` is the cat itself, always on. `BehaviorCatalog::standard_modules` lists them all |
| `rust/catav-draw/` | The renderer: the cat, its keyboard and props as a display list, rasterized by tiny-skia |
| `rust/catav-ffi/` | The C bridge the Mac app calls (`catav.h`) |
| `MacShell/` | The Mac app's Swift side on the Rust core: the bridge, the Core Animation backend, settings, stats and senses |
| `rust/catav-snap/` | Command-line renderer: `make snap SCENARIO=typing` writes the scene's frames as PNGs to `build/snaps/` (`catav-snap --list` names every scene: `idle`, `fallAsleep`, `popcorn`, `christmas`, `newYearFinale`, `action:groom`, `preview:<module>.<id>`, …). Its frames are frozen by `tests/snap_hashes.txt`, and `make ca-parity` holds the Mac's drawing to them |
| `rust/catav-core/tests/fixtures/golden/` | Recorded tick-by-tick traces of the cat's behavior; any change to them is a behavior change (`make golden-record` re-records, only on purpose) |
| `docs/superpowers/specs/` | The product and behavior-tree design specs |

### Adding a behavior

A behavior is a module: a folder under `rust/catav-core/src/modules/` (declared in its `mod.rs`) with one `BehaviorModule` that registers its parts. `rust/catav-core/tests/extensibility.rs` builds a whole one, `ZoomiesModule`, in a few dozen lines; `modules/break_reminders/` is a small real one and `modules/popcorn/` a big one. A module gives an `id`, a `title` and `summary` for Settings, its `settings`, and a `register` that adds its modes, activities, projections, reaction rules and props to a `CatalogBuilder`.

Add the module to `BehaviorCatalog::standard_modules` and, if it has a switch, give it a place in `SETTINGS_RANKING` (Settings › Behavior's order; a test fails without one), both in `rust/catav-core/src/behavior/standard_catalog.rs`. Parts can be registered in any order. `CatalogBuilder::build` checks them all at once and reports every problem together (`CatalogBuilder::problems` lists them): moods in a band left unordered, missing clips, unknown parents, a layer anchored to a layer that isn't there. The parts, each one declaration:

- **A mode** (a state the cat is in): `catalog.add_mode(ModeSpec::new(MY_MODE).with_parent(Mode::AWAKE).with_traits(…).with_entries(…))`. Traits (`UsesPose`, `UsesGaze`, `UsesActivities`, `StatusText`, `FrameRatePreference`, …) are listed only where they differ from the parent. Each `Entry::ranked(when, rank)` says when the cat moves into the mode, and where it ranks among the moods it competes with (`Rank::REST.above(&[Mode::ASLEEP])`; see the bands below); `with_from(&[…])` limits the modes it enters from.
- **A condition**: `When::new("Name", |facts, t| …)`, a pure read of the facts, or a type of its own that implements `Condition`.
- **An activity** (something the cat does by itself) or **a gesture** (a one-off reaction): `Activity::new(name, weight, sleepy_weight, clip)` (`.with_wakes(true)` to wake the cat) or `Gesture::new(name, clip)` owns its clip, `ClipSpec::new("name", mirrors_randomly, |anchors| Clip::new(duration, keys))`, its keys `ClipKey::new(t, &[(PoseChannel::EarL, -0.3)])`, with `.looping()` and `.with_markers(…)`. Weighted activities are picked at random while resting, so a new one changes every later draw and the golden traces: check, then `make golden-record`, and say so in the commit. Activities with weight 0 only play when a mode's strategy or a request picks them.
- **A sense**: a `Stimulus`, a `Fact` (with an `initial` value, read as `facts.fact::<MyFact>()` and kept with `facts.set_fact(…)`) and a `Projection` that keeps it (`catalog.add_projection`). A module keeps its own state this way, and projections also hear `ActivityStarted`, the cat's own actions. The app sends a stimulus with `catView.receive(…)`, by the name it has in `rust/catav-ffi/src/stimulus.rs` (its Swift mirror is in `MacShell/Model/Stimuli.swift`); a sensor the app polls is declared once as a `PolledSense` on its `SenseLoop` (`AppModel.makeSenses()`: when it's wanted, how often to read, what to send on a change and when it stops being wanted). Random choices come from `facts.random(module, draw, range)` with a draw counter kept in your fact, never from the time, so a cat with a given seed behaves the same whenever its clock started.
- **A reaction rule**: a `ReactionRule`, added with `catalog.add_reaction(…)`; it reads facts and returns a gesture.
- **A prop** (anything the scene shows because of the facts: an object, weather, light): a `Prop`, added with `catalog.add_prop(…)`, whose `state(facts, t)` returns how full it is, or `None` while it's hidden, and whose `variant(facts, t)` picks a look (a color set, a light mode; 0 by default). Its drawing is a `PropArt` under `rust/catav-draw/src/props/`, registered by its `PropID` in `PropArtRegistry::standard()` (`render/prop_layers.rs`; a test fails for a prop without one). It is made from a `PropScene` (the layout, the keyboard's outline and each key's rect; made again when the keyboard layout changes), and each `draw` returns its parts, each on a `PropAnchor`:
  - `Backdrop`: behind the whole cat.
  - `Scene`: beside it, under the keyboard.
  - `OnKeyboard`: on the keyboard, under the paws.
  - `Head`, `LeftEar`, `RightEar`: following the head and ears.
  - `Neck`: in place of the theme's scarf or bow tie.
  - `LeftPaw`, `RightPaw`.
  - `Foreground`: over everything.

  A drawing animates from `PropPose::clock`, returns the same parts at the same anchors every frame, and may light the keyboard by returning `lighting` (a backlight level and keys lit in a color).
- **Waking the cat**: a module that needs a sleeping cat (a routine, a countdown) adds its id to `facts.wake_calls` from its projection, while it's on, and lets its own mode (in the `REST` band, ranked above `Mode::ASLEEP`) take over. Nap Now outranks every call.
- **Hiding**: the pose channel `duck` (0…1; `PoseChannel::Duck` in a clip) lowers the cat behind the keyboard, cutting it off at the keyboard's top edge.
- **A layer** (a new kind of motion): an `AnimationLayer`, added as a `LayerSpec` with `catalog.add_layer_before(spec, "paws")` or `add_layer_after`, naming the layer it goes beside. A layer hears clip starts, markers and ends in `clip_event`; a clip lists `ClipMarker`s (named moments) for it.
- **A preview**: return `previews()` from the module, each a `BehaviorPreview` (a setup on top of the person's options, scripted `PreviewStep`s, a skip over the wait and the `PreviewTarget`s the scene shows). Settings adds its ▶ with no UI code, `make snap SCENARIO=preview:<module>.<id>` renders it, and `rust/catav-core/tests/preview_contract.rs` holds it to what it shows. The preview's cat runs only its own feature, with a fixed seed.
- **An option**: a `SettingKey<bool>` or `SettingKey<f64>` with a default, listed in `settings()` as a `SettingSpec` (`toggle`, or `number` with a `SettingKind`: a choice, a slider, a time of day), shown always, only while a toggle is on (`with_shown_when`), or only for one choice (`with_shown_when_equals`). It appears in Settings › Behavior under the module's switch with no UI code, and is stored under `catav.<module>.<key>` (the switch under `catav.<module>.on`; only values the person changed are stored). Read it in a condition or strategy as `facts.config.modules.get(MyModule::FAST)`; the example's strategy pauses between zooms unless `FAST` is on, and `a_module_reads_its_option` sets it with `config.modules.set(ZoomiesModule::FAST, true)`.

Switches are filters. A module's switch (`BrainConfig::modules`, on by default unless its `enabled_by_default` is false) hides its modes' entries, activities, rules and props while it is off, and the cat goes on without it; its facts stay as they were, so turning it back on resumes. Only `CoreModule` can't be switched off.

Bands (`Priority`, and `Rank` to order within one), from the top: `PHYSICAL` 900 (being carried), `SAFETY` 800 (eyes covered at a password), `COMMAND` 750 (Nap Now, a command from the person), `ATTENTION` 700 (petting), `WELLBEING` 600 (break nudge), `WORK` 500 (typing), `REST` 400 (sleep), `AMBIENT` 300 (drowsy and other moods), `FALLBACK` 100 (idle). Within a band, an entry says which moods it beats and which it yields to, `Rank::REST.above(&[Mode::ASLEEP]).below(&[Mode::WATCHING_VIDEO])`, and the tree numbers each band's entries from its base upward (+10, +20 …, never past +40). Two entries in one band with no order between them are reported when the catalog is built ("routine and watchingVideo (band 400): say which wins"), so a new mood's author is told exactly which moods to weigh it against; name every mood in the band you compete with directly, so a catalog without one of them (its module left out) still orders the rest. A relation to a mood the catalog doesn't have is moot. Tests and benchmarks may still give a fixed number (`Entry::new(when, Priority::AMBIENT - 40)`), outside a band's ranked range (the base to +40); one inside it is reported, since it would move whenever the band's numbering changes.

Reactions in the ambient band (`AMBIENT` ± 50) or lower are rate-limited by the attention budget: none while the person types, at most three in a burst, then one every 20 s. So a large set of behaviors can't make the cat needy.

Behavior tests read best with `TestCat` (`rust/catav-core/tests/support/test_cat.rs`): say what happens and when (`press`, `r#type`, `stroke`, `pointer`, `send`, `nap`, `play`), `run(end)`, then check `mode`, `gestures`, `started_activities` or `pose`.

## Developer switches

- `-CatavDemo typing`: the app types a pangram loop at about 80 WPM through the real input path. Use it to check animation and energy.
- `-CatavDemo sleep`: the cat falls asleep after 20 s of no input.
- `-CatavSnapshotUI <dir>`: renders the menu, Settings and onboarding screens to PNGs (light and dark), then quits.

```sh
build/DerivedData/Build/Products/Debug/Catav.app/Contents/MacOS/Catav -CatavDemo typing
```

### Debugging behavior

- `Cat::set_tracing(true)` (or `tracing` on a `Cat` in a test) records why the cat did what it did, frame by frame, in each frame's `output.decisions`: for example `mode idle → typing (500 KeyedRecently)`, `started groom`, or `held back nudge (by NudgeRule): budget`.
- `make ca-parity` checks the Mac's Core Animation drawing against catav-snap's own frames (`SIZES="140 240"`, `ONLY=<glob>`). `make rust-test` runs clippy and the Rust tests, `make draw-bench` times the renderer per frame, and `make golden-record` re-records the golden traces with Rust (only on purpose).
- `make energy` measures real use (at the Large size, so a little above the headline figures, which are for the default size): the Release app shows the cat in a floating panel (Large, bottom-left) for 40 s per preset and prints its own CPU and WindowServer's, without touching the installed app or any setting. Last run (MacBook Pro M4, two runs each): idle 2.0 % → 2.2 % with Christmas (hat and snow), asleep 0.8 % → 1.0 %. WindowServer was busy with other apps (≈45 %), too noisy to show the snow's share. The New Year garland at its busiest light mode (waves) with the scarf: idle 1.7 % → 2.3 %; the keyboard backlight at full: 1.7 % → 1.9 %. `make energy PRESETS="idle idle-backlight"` runs a subset. Those figures are from 1.0.0's Swift app; the Rust core's side by side with it, within the run-to-run noise, is in `docs/superpowers/notes/2026-12-03-mac-energy.md`, and `make energy-ab` repeats that comparison against the `v1.0.0` tag. `make icon` draws the app icon (`scripts/make-icon.swift`).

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

The Windows and Linux app bundles subsets of the Noto Sans and Noto Sans JP fonts, under the SIL Open Font License 1.1 ([rust/catav-draw/assets/fonts/OFL.txt](rust/catav-draw/assets/fonts/OFL.txt)). On Windows it also carries a table of Windows time zone names from the Unicode CLDR, under the Unicode License v3 ([rust/catav-desktop/data/windows_zones.tsv](rust/catav-desktop/data/windows_zones.tsv)). Its downloads carry `THIRD-PARTY-NOTICES.txt`, which lists the Rust crates it's built from with their licenses; `scripts/third-party-notices.py` writes it.
