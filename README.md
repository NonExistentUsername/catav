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
| Arch Linux (x86-64) | `catav-bin-<version>-aur.tar.gz` (a package recipe for `makepkg`) |
| Another Linux (x86-64) | `catav-<version>-linux-x86_64.tar.gz` |

**It hasn't been tried on a real Windows PC or a real Linux machine yet.** The Windows and Linux builds are tested by CI, on a virtual display on Linux, and each package is installed and removed there, but expect rough edges.

### Mac

1. Download `Catav-<version>.dmg` from the Releases page and open it.
2. Drag **Catav** to **Applications**, then open it from there.
3. macOS will say it can't verify the app. Catav isn't notarized: that needs Apple's paid developer program, and this is a free project. Open **System Settings › Privacy & Security**, scroll to **Security**, and click **Open Anyway** next to Catav (the button shows for about an hour after you tried to open it). You do this once for each version you download.
4. Allow **Input Monitoring** when asked, so the cat can see which keys you press. Every release is signed with the same certificate, so the permission stays through updates.

If the cat doesn't type along after you allow it, quit Catav and open it again: some macOS versions only deliver keys to apps opened after the permission was given. If you ran a Catav you built yourself before, macOS may keep the permission for that build. Remove Catav from **System Settings › Privacy & Security › Input Monitoring** (select it, then click **−**), or run `tccutil reset ListenEvent app.catav.Catav`, then open Catav and allow it again.

### Windows

Either file works. Neither is signed, so SmartScreen says "Windows protected your PC" the first time: click **More info**, then **Run anyway**. Catav needs no permission to see the keyboard.

- **The installer, `Catav-<version>-windows-x86_64.msi`:** double-click it. It installs for all users into `Program Files\Catav` (Windows asks for an administrator once) and adds a Start Menu shortcut: start Catav from the Start menu when the installer finishes. Installing a newer release's `.msi` upgrades in place. Uninstalling it (Settings › Apps) removes the app and the **Open at login** entry of the user who runs the uninstall. Your settings stay in `%APPDATA%\Catav`; delete that folder if you want them gone.
- **The portable zip, `Catav-<version>-windows-x86_64.zip`:** unzip it anywhere and run `catav-desktop.exe`. Nothing is installed. To remove it, first turn off **Open at login** in Settings (or delete the `Catav` value under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`), then delete the folder, and delete `%APPDATA%\Catav` if you want the settings gone too.

If the tray says the keyboard isn't readable, quit Catav and start it again.

### Linux

Catav runs on X11 or XWayland, which GNOME, KDE Plasma 6, Cinnamon and Xfce all have. It is built for x86-64 and glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 38).

| You have | Install | Remove |
|---|---|---|
| Ubuntu, Debian or Linux Mint | `sudo apt install ./catav_<version>-1_amd64.deb` | `sudo apt remove catav` |
| Fedora | `sudo dnf install ./catav-<version>-1.x86_64.rpm` | `sudo dnf remove catav` |
| Arch Linux | `tar -xzf catav-bin-<version>-aur.tar.gz && cd catav-bin && makepkg -si` | `sudo pacman -R catav-bin` |

On Arch, `catav-bin-<version>-aur.tar.gz` holds the package's recipe (a `PKGBUILD`). `makepkg` downloads the release's `catav-<version>-linux-x86_64.tar.gz`, checks it against the recipe's checksum and builds a pacman package from it: the binary the release's CI built and tested, so no Rust toolchain is needed. Catav isn't on the AUR yet.

Then start **Catav** from the application menu, or run `catav-desktop`. Each package installs `/usr/bin/catav-desktop`, a desktop entry and an icon named `catav`, and the keyboard rule (below). It also asks for the X libraries the app loads at run time (libxkbcommon-x11 and the rest), so your package manager fetches them.

**Another Linux:** download `catav-<version>-linux-x86_64.tar.gz`, then:

```sh
tar -xzf catav-<version>-linux-x86_64.tar.gz
catav-desktop/catav-desktop
```

The `catav-desktop/` folder holds the app, its keyboard rule, `catav.desktop`, icons, the licenses and `THIRD-PARTY-NOTICES.txt`. Install libxkbcommon-x11 if your desktop doesn't have it, and install the keyboard rule by hand (below).

### Keyboard access on Linux

The cat reads key presses from the keyboard devices (`/dev/input/event*`): on Wayland that's the only way an app can see keys typed into other apps. By default only root and the `input` group can read them. Catav comes with a udev rule, `70-catav-input.rules`, that tags each keyboard `uaccess`. systemd-logind then gives the user of the active session read and write access to the keyboards, and takes it back while another user's session is active.

- **The packages** install the rule as `/usr/lib/udev/rules.d/70-catav-input.rules`, and reload udev when they're installed or removed (on Arch, pacman's own hook does it).
- **With the tarball,** copy the rule from the `catav-desktop/` folder and reload udev, then log out and back in:

  ```sh
  sudo cp catav-desktop/70-catav-input.rules /etc/udev/rules.d/
  sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=input
  ```

If the rule hasn't taken effect when Catav starts (its tray menu says **Keyboard not readable**), run `sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=input`, or log out and in. The first-run window (with a Copy button) and Settings › Privacy show the commands too. Until the cat can read the keyboard it doesn't type along; it still breathes, naps and can be petted.

**Be aware what that grants.** The first-run window and Settings › Privacy say it in one line: "Every program you run can then read and type keys, not only Catav. The README says more." In full: the rule gives read **and write** access to every keyboard, so every program you run, not only Catav, can read every key you type in every app, and inject keystrokes as if you typed them. Catav opens the keyboards read-only, counts keys, mirrors them on the cat, and stores, logs and sends nothing typed.

To take the access back, remove the package, which removes its rule. If you copied the rule by hand, delete that copy too (`sudo rm /etc/udev/rules.d/70-catav-input.rules`) and reload udev as above. Either way, access already granted lasts until you restart the computer (or unplug and replug the keyboard).

The other way is to join the `input` group (`sudo usermod -aG input $USER`, then log out and in). It grants the same access without the rule, but to every input device (mice and touchpads too), and in every session of yours, even while someone else is using the computer. The rule is the narrower choice.

### Checking a download

`SHA256SUMS.txt` on the Releases page lists the checksum of every file. Put it next to the files you downloaded, then:

- Linux: `sha256sum -c SHA256SUMS.txt --ignore-missing`
- Mac: `shasum -a 256 -c SHA256SUMS.txt --ignore-missing`, or for the DMG alone `shasum -a 256 -c Catav-<version>.dmg.sha256`
- Windows (PowerShell): `Get-FileHash .\Catav-<version>-windows-x86_64.msi -Algorithm SHA256`, and compare the hash with its line in `SHA256SUMS.txt`.

## Using it

Catav lives in the menu bar on the Mac, and in the tray on Windows and Linux. A **first-run window** shows at each start until you press **Start** on its last step. It says what the cat reads and keeps, asks for Input Monitoring on the Mac, shows how to let the cat read the keyboard on Linux (or the SmartScreen warning on Windows), and lets you pick the cat's size.

- **Move the cat:** hold **⌥ Option** (Mac) or **Alt** (Windows, Linux) and drag it. It remembers its corner on each display.
- **Pet the cat:** move the pointer back and forth over its head. On the Mac, turn on *Purr when petted* in Settings for sound; on Windows and Linux the purr has no sound yet.
- **Show or hide it:** press **⌃⌥⌘C** on the Mac, **Ctrl+Alt+Win+C** on Windows or **Ctrl+Alt+Super+C** on Linux (Settings › General records another), or use the menu bar or tray menu. On Windows and Linux, starting the app again brings a hidden cat back and opens Settings, so that works where the desktop has no tray.
- **Statistics:** click the menu bar icon (Mac), or left-click the tray icon (Windows, Linux): today's keys, typing speed, your streak, the week's chart and, on Mondays, last week's summary, with **Pause Typing Along**, **Nap Now**, **Settings** and **Quit**. On Windows and Linux a right click on the tray icon opens a menu with these and **Show Cat**.
- **Settings:** **General** (Open at login, the cat's size, the shortcut, key pop-ups; on the Mac also the display and hiding in full screen), **Cat** (fur, eyes, keyboard, accessory), **Behavior** (each feature's switch and options), **Privacy** and **About**. The keycaps follow your keyboard's layout.
- **Key pop-ups:** a little pop-up of each key you type, above its keycap. They're on by default on the Mac. Windows and Linux can't always tell when you're typing into a password field (see Privacy), so there they're off until you turn them on in Settings › General.
- **GNOME and the tray:** GNOME has no tray of its own. Ubuntu turns on its AppIndicator extension; on Fedora and other GNOME desktops, install the "AppIndicator and KStatusNotifierItem Support" extension to see Catav's icon. Without it, start Catav again to bring a hidden cat back, and quit it with `pkill catav-desktop`. KDE Plasma, Cinnamon and Xfce show the icon in their panels.

What the cat does, each with its switch and options in **Settings › Behavior**, where ▶ beside a feature plays it in a small cat of your own, without waiting for the moment:

- **Idle life and sleep:** it grooms, stretches, yawns and watches your pointer, gets sleepy when you're away and naps, sleepier at bedtime. **Nap Now** in the menu sends it to sleep.
- **Reactions to typing:** ears forward when you're in the zone, flattened after a run of deletes. It carries a little glowing chip from Copy or Cut to Paste, stamps a paw on Save, leans on a key you hold down, and startles at Caps Lock shouting (its Caps Lock key shows a small green light while Caps Lock is on). It only ever sees the shortcut, never what you copy or save.
- **Break reminders:** after a long stretch of continuous typing (25 or 50 minutes, or 1 hour 30), it stretches and looks at you.
- **Dozing off while typing:** after a long stretch of typing (45 minutes by default, half that at bedtime) it nods off at the keys, its paws still typing every key, then jerks awake. Choose 20, 45 or 90 minutes.
- **Routines while you're away:** after a minute and a half on its own, the cat now and then eats from a little bowl, has a thorough wash, hops down to its litter box, or bats a paper clip off the keyboard's edge. Anything you do ends a routine at once.
- **Welcome back:** come back after hours away (1, 2 or 4, your choice) and it greets you: ears up, a little hop, a slow blink.
- **Headphones:** plug in or connect headphones and the cat puts on its own pair; disconnect them and they lift off. On Linux this needs `pactl`.
- **Battery:** on a laptop, below 20 % the cat droops while you're not typing, and below 10 % it flops flat on the keyboard's edge; plug in the charger and it perks up.
- **Night eyes:** after sunset the cat and its keyboard dim, and only its glowing eyes and the lit keys stay bright. Sunset is estimated from your time zone's own city, so no location is needed. On the Mac, **Use My Location** gives an exact sunset (**Clear** forgets it). Choose *Always* for a night cat all day.
- **Christmas:** from December 20 to 26 the cat wears a Santa hat and gentle snow falls around it. Set When to *Holiday season* (December 1 – January 15) or *Always* to see it longer.
- **New Year:** from December 27 to January 7 a string of lights runs around the keyboard and the cat wears a knitted scarf; choose the lights' colors and mode. On New Year's Eve, from 6 pm, fireworks burst beside the cat, the number row counts down the last ten seconds, and at midnight it holds up a sparkler.
- **Mac only, for now:** **popcorn** while you watch a video (a few seconds in, a bucket pops up and the cat snacks along; tea from a steaming mug in winter; calls, presentations and keep-awake tools don't count), **music** (it bobs its head along when a music app or browser plays, with no video or call), and the **keyboard backlight** (the cat's keyboard glows like a MacBook's, following your Mac's own backlight or at a brightness you choose). Windows and Linux Settings show them as "Not available on this system".

## Privacy

Catav never goes online: no network access, no telemetry, no account.

- **Keys.** Catav only listens: on the Mac through a listen-only event tap (key down, key up and modifier changes), on Windows through Raw Input, and on Linux by reading the keyboard devices read-only. It can't change or block your typing. Keys move the paws and count toward the day's statistics; what you type is never stored, logged or sent. Keys typed while the cat is hidden or paused are never queued or replayed.
- **Key pop-ups.** A key's character is kept in memory only to draw its pop-up: until a paw lands on the key (at most 0.3 s), then while the pop-up shows (under a second). With pop-ups off it isn't kept at all.
- **Files.** The statistics hold per-day key counts, active typing seconds and words-per-minute averages; Settings › Privacy can reset them. On the Mac they're in `~/Library/Application Support/Catav/stats.json`, the only file Catav writes. On Windows and Linux they sit beside the settings and preferences in `%APPDATA%\Catav` (Windows) or `~/.config/catav` (Linux).
- **Password fields on the Mac.** macOS hides keys typed into password fields (Secure Input) from every app, so the cat never sees them; it covers its eyes. A few password prompts aren't protected this way, such as some command-line ones: use **Pause Typing Along** there.
- **Password fields on Windows and Linux.** They have nothing like Secure Input, so Catav asks the accessibility interface (UI Automation on Windows, AT-SPI on Linux) whether the focused field is a password field. While one has the focus, the cat covers its eyes and the keys don't reach it: no paws, no counting, no pop-ups. It ignores the keyboard the same way while the screen is locked. This works in most Windows apps and browsers, and on Linux in GTK apps and (on X11 or XWayland) Qt apps. It doesn't work in Linux browsers and terminals, or in console password prompts anywhere, and a key typed the instant a field takes the focus can slip through. On Windows, Chrome and Edge turn on their accessibility support when Catav watches the focus, which may cost them some memory and CPU. If the tray menu says **Password fields: detection unavailable**, Catav couldn't reach that interface (on Linux, the session's accessibility bus, which GNOME, KDE Plasma, Cinnamon and Xfce start at login), and keys typed into password fields reach the cat like any others. Choose **Pause Typing Along** while you type a password, or quit the cat.
- **Date, time and place.** For the seasons and night, the cat is told the local date and time as plain numbers (month, day, time of day, the UTC offset and whether daylight saving is on), whether your region is south of the equator, and the coordinates of your time zone's own city from the time zone database (Amsterdam for Europe/Amsterdam, say). Your location is used only if you press **Use My Location** on the Mac: Catav asks macOS once, rounds it to 0.1° (about 10 km), and keeps it only in its own settings. **Clear** stops using it.
- **Headphones and battery.** Catav reads the sound output's kind and name to recognise headphones (Core Audio on the Mac, the default output's form factor on Windows, `pactl` on Linux), and the battery's level and whether the charger is in, every 30 s while Battery is on. Only "headphones: yes or no" and those two numbers reach the cat; a device's name is never kept or sent. On the Mac a Bluetooth speaker counts as headphones (telling them apart would need Bluetooth permission).
- **Video, music and the backlight (Mac).** For popcorn, Catav checks every 2 s, while the cat is on screen, which apps ask macOS to keep the display awake; for music, which apps are playing sound and whether any uses the microphone. It reads only those apps' identifiers, never window titles, screen content or audio. For the backlight's **Sync**, it reads your keyboard backlight's level about once a second through a macOS framework Apple doesn't document (CoreBrightness); it only reads, never changes it. Only yes-or-no answers and that level reach the cat; nothing is kept or sent.

## License

MIT. See [LICENSE](LICENSE).

The Windows and Linux app bundles subsets of the Noto Sans and Noto Sans JP fonts, under the SIL Open Font License 1.1 ([rust/catav-draw/assets/fonts/OFL.txt](rust/catav-draw/assets/fonts/OFL.txt)). On Windows it also carries a table of Windows time zone names from the Unicode CLDR, under the Unicode License v3 ([rust/catav-desktop/data/windows_zones.tsv](rust/catav-desktop/data/windows_zones.tsv)). Its downloads carry `THIRD-PARTY-NOTICES.txt`, which lists the Rust crates it's built from with their licenses; `scripts/third-party-notices.py` writes it.

## Contributing

Catav is a Rust core shared by every platform, a SwiftUI app on the Mac, and one Rust program on Windows and Linux. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build it from source, run the tests and add a behavior; [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) shows how the pieces fit.
