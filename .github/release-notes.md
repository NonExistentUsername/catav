**Install**

Pick the file for your system below, and replace `<version>` with this release's number. Catav is free and open source; none of the files is signed by a paid certificate, so Windows and macOS warn you once.

**Mac** (macOS 26 or newer, Apple silicon): `Catav-<version>.dmg`

1. Download it and open it, then drag **Catav** to **Applications** and open it from there.
2. macOS will say it can't verify the app: Catav isn't notarized (that needs Apple's paid developer program). Open **System Settings › Privacy & Security**, scroll to **Security**, and click **Open Anyway** next to Catav (the button shows for about an hour after you tried). You do this once for each version you download.
3. When asked, allow **Input Monitoring** so the cat can see which keys you press. Catav never stores or sends what you type. The permission stays through updates.

**Windows 10 or 11** (x86-64): `Catav-<version>-windows-x86_64.msi`, or the portable `Catav-<version>-windows-x86_64.zip`

SmartScreen says "Windows protected your PC": click **More info**, then **Run anyway**. The `.msi` installs for all users into `Program Files\Catav` (one administrator prompt) and adds a Start Menu shortcut. A newer `.msi` upgrades it in place, and uninstalling it removes **Open at login**. The `.zip` is portable: unzip it and run `catav-desktop.exe`.

**Linux** (x86-64; X11 or XWayland, which GNOME, KDE Plasma 6, Cinnamon and Xfce have):

- Ubuntu, Debian, Linux Mint: `sudo apt install ./catav_<version>-1_amd64.deb`
- Fedora: `sudo dnf install ./catav-<version>-1.x86_64.rpm`
- Arch: `yay -S catav-bin` from the AUR (built from `catav-bin-<version>-aur.tar.gz`, which is for the person publishing the release)
- Any other distribution: `catav-<version>-linux-x86_64.tar.gz`, which needs its keyboard rule copied by hand (see the README's "Keyboard access on Linux").

The packages install `catav-desktop` and a udev rule that lets the person at the computer read **and write** every keyboard, for every program they run, not only Catav. Removing the package removes the rule; access already granted ends fully after a restart (or unplugging and replugging the keyboard). A rule copied by hand to `/etc/udev/rules.d/` is not removed by the package: delete it too.

**It hasn't been tried on a real Windows PC or Linux machine yet.**

**Checking a download.** Put `SHA256SUMS.txt` next to the files, then `sha256sum -c SHA256SUMS.txt --ignore-missing` (Linux), `shasum -a 256 -c SHA256SUMS.txt --ignore-missing` (Mac) or `Get-FileHash <file>` in PowerShell (compare with the file's line). For the DMG alone: `shasum -a 256 -c Catav-<version>.dmg.sha256`.
