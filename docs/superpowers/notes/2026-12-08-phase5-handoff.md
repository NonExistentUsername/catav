# Phase 5 handoff: packaging, CI and releases (2026-12-08)

Phase 5 (`docs/superpowers/plans/2026-12-08-packaging.md`, branch `feature/packaging`) turned the
Rust desktop app into things people install. One `v*` tag now makes the Release workflow run CI
(which builds every package and install-tests it) plus the signed Mac DMG, then publish them all;
a push to `release-test/**` rehearses the whole run and publishes nothing. The README's Install
section and the release notes say how to install each package, and "Releasing" how to release.

**The big caveat, as in phases 4a and 4b.** Catav has not been tried on a real Windows PC or a real
Linux machine. CI installs, upgrades and removes each package (the MSI on a Windows runner; the
.deb on Ubuntu, the .rpm on Fedora and catav-bin on Arch, in containers under a virtual display),
which is not a person at a desk. The README keeps its honest line until the user has tried it. The
try checklists below are what only real machines can settle.

## Where it ended

**Commits** (`main..feature/packaging`; the first is the plan, `5ffea99`): see `git log --oneline
main..feature/packaging`. The tasks, in order: 1 CI made green on all three systems (notices,
Windows fixtures, the stats refresh timed from the given time); 2 one version in one place
(`scripts/set-version.sh`, `scripts/check-version.sh`, the test harness `scripts/tests/run.sh`);
3 the Linux tarball, .deb and the package test; 4 the .rpm; 5 the AUR package `catav-bin`;
6 the Windows .msi and .zip (WiX 5.0.2), the exe's icon and version, a static C runtime;
7 the Release workflow (CI, then publish; size checks; `SHA256SUMS.txt`); 8 the README, release
notes and this note.

**Release assets** (`<version>` = 2.0.0): `Catav-<version>.dmg` (+ `.dmg.sha256`),
`Catav-<version>-windows-x86_64.msi`, `Catav-<version>-windows-x86_64.zip`,
`catav_<version>-1_amd64.deb`, `catav-<version>-1.x86_64.rpm`,
`catav-<version>-linux-x86_64.tar.gz`, `catav-bin-<version>-aur.tar.gz`, `SHA256SUMS.txt`.

## Sizes

| What | Size | Budget | Source |
|---|---|---|---|
| v1.0.0's Catav.app (regular files, summed) | 5,484,428 B | — | Measured from the published v1.0.0 DMG (Task 7's report) |
| Catav.app 2.0.0 | 6,596,022 B (+1,111,594 B) | 8,630,156 B (v1.0.0 + 3 MiB) | The final rehearsal, run 48064196128 |
| Catav-2.0.0.dmg | 3,074,086 B | — | The final rehearsal |
| Linux x86-64 binary | 9,855,168 B | 10,485,760 B | The final rehearsal |
| catav-2.0.0-linux-x86_64.tar.gz | 4,452,035 B | 6,291,456 B | The final rehearsal |
| catav_2.0.0-1_amd64.deb | 3,338,956 B | 6,291,456 B | The final rehearsal |
| catav-2.0.0-1.x86_64.rpm | 3,579,366 B | 6,291,456 B | The final rehearsal |
| Windows exe (MSVC, static C runtime, icon) | 5,636,608 B | 8,388,608 B | The final rehearsal |
| Catav-2.0.0-windows-x86_64.msi | 2,400,256 B | 6,291,456 B | The final rehearsal |
| Catav-2.0.0-windows-x86_64.zip | 2,754,953 B | 6,291,456 B | The final rehearsal |

## The checkpoint runs

| Run | Id | Result |
|---|---|---|
| A-1 | 48020887560 | Red: Package x2 (the notices script), test on Windows (a `:` in a fixture's file name), test on macOS (SF Pro advances on the runner's font). Windows smoke, UI goldens, Linux smoke, deny green |
| A-2 | 48026352937 | Red: one Windows test, a second fixture with `:` |
| A-3 | 48028086823 | Red: the stats refresh test on Ubuntu and macOS (a production bug: `StatsView::ui` timed from `Instant::now()`) |
| A-4 | 48032411349 | **First all green** (test x3, desktop x2 with the Windows smoke and wake-up gate, deny, bench x2) |
| B-1 | 48051800747 | The Windows job fully green on its first run (MSI build with WiX 5.0.2, the install, upgrade and uninstall test, smoke); test x3, deny, bench green. The Linux job failed at checkout (git "dubious ownership" in the container), so linux-packages and aur were skipped. Fixed in `d37797d` |
| C-1 (the rehearsal, `release-test/packaging`) | 48054920403 | The whole called CI green, including every package job for the first time (linux in ubuntu:22.04, the .deb on Ubuntu 22.04 and Debian 12, the .rpm on Fedora, catav-bin on Arch) and the Windows MSI test; `publish` skipped because `mac` failed at the DMG: dyld refused a stripped proc-macro dylib (`mis-aligned LINKEDIT string pool`). Fixed in `313003c` (`[profile.release.build-override] strip = false`; it reproduced on this Mac too, so local release builds were failing the same way) |
| C-2 (the final rehearsal) | 48064196128 | **All green**, `publish` included (rehearsal mode: no release). The nine assets downloaded and checked by hand: exact names; `shasum -a 256 -c SHA256SUMS.txt` all OK; the DMG's `.sha256` OK; the DMG holds `Catav.app` 2.0.0, signature valid, signed by the release certificate in `scripts/release-certificate.txt`, and `THIRD-PARTY-NOTICES.txt` (catav-ffi, 22 crates); the AUR tarball's PKGBUILD carries the published tarball's sha256 |

## Rulings

The plan's own (the plan, "Rulings made in this plan"). **P1 was revised by the user's decision
(2026-12-08): WiX 5.0.2 with no extensions, not WiX v6**, because every WiX 6.x and 7.x is under
the OSMF EULA (use is acceptance). 5.0.2 is MS-RL only, with no EULA to accept, but it is out of
community support; the .msi carries no WiX code, and a later move to v6/v7 is a one-line pin change.

- **P1: WiX v6 (the `wix` .NET tool) instead of cargo-wix.** cargo-wix 0.3.9 drives WiX v3 (candle/light), which has been out of community support since 2025-02-06. *Cost:* a hand-written `.wxs` (~60 lines).
- **P2: The AUR package is `catav-bin`, from the release's tarball**, not a source build. Arch users need no Rust toolchain and get the binary CI tested, and the checksum is known at release time. *Cost:* people who prefer source builds wait for a `catav` source PKGBUILD.
- **P3: Linux packages are built in `ubuntu:22.04`** (glibc 2.35), not on the newest runner. *Cost:* older build tools in that image.
- **P4: The `.tar.gz` stays for other distributions.** *Cost:* one more asset.
- **P5: The installed command stays `catav-desktop`; the package is `catav`.** *Cost:* the command and package names differ.
- **P6: The MSI is per-machine** (Program Files, one UAC prompt), the common default, cargo-wix's template's too. *Cost:* installing needs an administrator; a per-user MSI can come later.
- **P7: The release calls CI and attaches the files CI built and tested.** Rehearsals run on `release-test/**`. *Cost:* a tag runs the full CI (about 45 min) before publishing.
- **P8: The Linux binary budget is 10 MB**, the user's 4b decision; spec §4 says 8 MB. *Cost:* none; the packages' 6 MB budget still holds.

The ledger's, verbatim and in order:

- Ruling: package-test.sh (T3, used by T4/T5) also checks the installed package's declared dependencies name the six run-time-loaded X libraries (dpkg-query/rpm -qR/pacman -Qi) — xvfb itself pulls libX11/libxcb, so the probe alone could pass on a package missing libXcursor/libXrandr/libXi (Review Focus 3) — cost if wrong: one extra check per package test.
- Ruling: Task 2 starts while CI run A-3 runs (Task 1's code is reviewed; only the external CI result is pending) — avoids a 40-min idle; one implementer at a time still holds — cost if wrong: a red A-3 is fixed after Task 2's commits, in Task 1's name.
- Ruling: the phase 3a handoff note (docs/superpowers/notes/2026-12-03-phase3a-handoff.md:58) holds the repository's releases URL with the owner's name; reword it to "the repository's Releases page, tag v1.0.0" and drop test_no_repository_is_committed's exclusion of docs/superpowers/notes — the plan's constraint is that the URL is never committed, and a test that skips a folder to tolerate it is weaker — cost if wrong: one doc line; git history keeps the old line (already public).
- Ruling: msi-test.ps1 step 3 checks the installed product's version (ARP DisplayVersion 2.0.1) instead of "the exe's version is 2.0.1" — the brief builds <msi-next> from the same exe, so the file can never be 2.0.1 — cost if wrong: none; the product upgrade is still proven.
- Ruling: checkpoint C checks the DMG's THIRD-PARTY-NOTICES.txt for its header and a third-party crate (e.g. tiny-skia), not `catav-core` — the notices script leaves the workspace's own crates out by design, so the plan's expectation was wrong — cost if wrong: none.
- Ruling: one push to release-test/packaging serves as checkpoints B-2 and C together — the Release run calls CI (workflow_call), so the same run proves every package job and the release jobs; ci.yml's push ignores release-test/** so nothing runs twice — cost if wrong: if the release-only jobs fail, CI's results are still in that run.

## The Windows try checklist

Carry it from phase 4b's handoff by reference: `2026-12-04-phase4b-handoff.md`, "The Windows try
checklist: additions" (which adds to phase 4a's list). On the same PC, now with the installed
packages:

- [ ] The `.msi`: double-click it; SmartScreen's "More info" then "Run anyway" appears and works; one administrator prompt; Catav is in `Program Files\Catav` and the Start Menu; it starts from there.
- [ ] Open at login on in Settings, sign out and in: the cat starts. Uninstall the `.msi`: the entry is gone (Task Manager's Startup tab, `HKCU\...\Run`).
- [ ] Upgrade: install the next release's `.msi` over this one; the version in Settings › About changes, settings stay.
- [ ] Uninstall from Settings › Apps: the folder and the shortcut are gone; `%APPDATA%\Catav` stays.
- [ ] The `.zip`: unzip anywhere, run the exe; SmartScreen the same; deleting the folder is a full removal.

## Linux desktops to try

Carry it from `2026-12-04-phase4b-handoff.md`, "Linux desktops to try" (GNOME, KDE Plasma 6,
Cinnamon, Xfce). And install each package on a real machine:

- [ ] The `.deb` on Ubuntu (22.04 and a newer one) and on Linux Mint: `sudo apt install ./catav_<version>-1_amd64.deb`; Catav is in the application menu with its icon; **the keyboard works right after the install, with no re-login** (the cat types along); `sudo apt remove catav`: the menu entry and the rule are gone (the cat may still read the keyboard until the restart below: the access already granted stays).
- [ ] The `.rpm` on Fedora (GNOME): `sudo dnf install ./catav-<version>-1.x86_64.rpm`; the same checks; `sudo dnf remove catav`.
- [ ] `catav-bin` on Arch: `yay -S catav-bin` (or `git clone` and `makepkg -si`); the same checks (pacman's hook reloads udev); `sudo pacman -R catav-bin`. The first AUR publish: unpack the release's `catav-bin-<version>-aur.tar.gz` into a clone of `ssh://aur@aur.archlinux.org/catav-bin.git`, commit, push.
- [ ] The tarball on another distribution: the rule copied by hand as the README says.
- [ ] In every case: right after the removal the rule file is gone (the keyboard may still be readable: `ls -l /dev/input/event*`, `getfacl`); after a restart (or unplugging and replugging the keyboard) `/dev/input/event*` is not readable by the user. For the tarball, the hand-copied rule in `/etc/udev/rules.d/` is deleted too. And Settings › Privacy and the first-run window say to reload udev or log out and in when the rule hasn't taken effect.

## Carries

From 4b's "Carries into phase 5", not done here:

- **AccessKit**, if wanted (+0.75 MB on Linux x86-64 with a patch to egui-winit; the Linux binary has about 0.6 MB of its 10 MB left).
- **The purr sound:** Petting's purr options stay hidden on the desktop until a sound exists.
- **A bold face for headings** (a Noto Sans Bold subset).
- **R3's 320 pt preview.**
- **R14's monospace commands** (a fontconfig `monospace` lookup).
- **d-CPU** (only with the user's OK), and **CPU on real hardware.**
- **R8's screenshot of a real German layout** (`setxkbmap de` on a Linux desktop).

New in this phase:

- The git history still holds the repository's URL in an older note (the phase 3a handoff, reworded on this branch). It is already public; rewriting history is the user's call.
- WiX 5.0.2 is out of community support. Moving to v6 or v7 needs the user to accept the OSMF EULA; the move is a one-line pin change.
- Delete `release-test/packaging` on GitHub after the merge.
- The first AUR publish is by hand (see the README's "Releasing"); it needs an AUR account with an SSH key.

## Deferred minor findings

Every task review's minor findings that were not fixed, verbatim from the ledger ("minor
(deferred)" lines).

- Task 1: minor (deferred): third-party-notices.py docstring's last sentence overlong — rewrap.
- Task 1: minor (deferred): third-party-notices.py crates() matches (name, version) only; two sources with the same pair would merge — worth a comment.
- Task 1: minor (deferred): catav-draw tests/support reads fonts from hard-coded /System/Library/Fonts/<file>; if macOS moves them every gated test skips even on the recording Mac — fail when absent, skip only when the id differs.
- Task 1: minor (deferred): scripts/licenses profiling listed at 1.0.18 sourced from tag v1.0.16 (disclosed; files unchanged since 2020).
- Task 1: minor (deferred): senses_power_audio.rs dir_of comment says the reader never looks at names' characters, but it picks the first in name order — reword.
- Task 2: minor (deferred): set-version.sh writes unchanged files and says "Version set" when a pattern doesn't match — end with check-version.sh.
- Task 2: minor (deferred): set-version.sh's final three writes are separate `cat >`, not renames — a mid-way failure can half-update.
- Task 2: minor (deferred): run.sh comment "setup/teardown-free helpers" is confusing.
- Task 2: minor (deferred): check-version.sh's "No version found" branch and a missing Cargo.lock entry are untested.
- Task 2: minor (deferred): version.test.sh fixtures leave their mktemp dirs behind.
- Task 2: minor (deferred): run.sh merges a test file's load-time stderr into the names list — a file that writes to stderr while loading gets a bogus FAIL (loud, not silent).
- Task 3: minor (deferred): ci.yml:117 comment and README:27,29 still name catav-desktop-linux-x86_64.tar.gz (README → Task 8; the ci.yml comment should be fixed).
- Task 3: minor (deferred): ci.yml cargo-deb version check `grep -q ' 3.8.0$'` may never match (dead check; cargo install is a no-op anyway).
- Task 3: minor (deferred): ui_settings.rs `udev_commands(true).lines().count() >= 1` is vacuous; the Privacy test doesn't check the installed note with rule_installed = true.
- Task 3: minor (deferred): ci.yml stray double blank line after "Loop wake-ups".
- Task 3: minor (deferred): package-test.sh printf|tr|grep -qx under pipefail could SIGPIPE in theory.
- Task 4: minor (deferred): ci.yml cargo-generate-rpm version check `grep -q '0.21.1'` is unanchored with regex dots — anchor and escape.
- Task 4: minor (deferred): ci.yml linux-packages comment line overlong.
- Task 4: minor (deferred): the `catav-*.rpm` download glob is looser than the deb's (fine while one rpm).
- Task 4: minor (deferred): package-test.sh doesn't assert the rpm carries its scriptlets (`rpm -q --scripts`).
- Task 5: minor (deferred): test_no_repository_is_committed only sees tracked files and names starting with `catav` (brief's wording) — a note could say so.
- Task 5: minor (deferred): package-test.sh aur builds the PKGBUILD extracted from the aur tarball, not CI's printed aur/PKGBUILD (identical by construction).
- Task 6: minor (deferred): build.rs prints no rerun-if-changed on non-Windows targets → cargo reruns it on any package file change (print rerun-if-changed=build.rs first).
- Task 6: minor (deferred): msi-test.ps1's full msiexec logs aren't uploaded on failure (write under RUNNER_TEMP, upload with if: failure()) — would save a push round on a Windows failure.
- Task 6: minor (deferred): msi-test.ps1 step 3 shows no direct evidence the upgrade re-copied the exe (print CreationTime before/after).
- Task 7: minor (deferred): SHA256SUMS.txt upload lacks if-no-files-found: error.
- Task 7: minor (deferred): publish could verify the DMG's .sha256 after the round trip.
- Task 7: minor (deferred): ci.yml header comment still says "every push and pull request".

## Not in this plan

Left for later, all with the user's OK: AccessKit; the purr sound; a bold heading face; R3's 320 pt
preview; R14's monospace commands; d-CPU; CPU on real hardware; R8's real German-layout
screenshot. The try checklists carry them. Also not here: signing the Windows files (SmartScreen
still warns), notarizing the Mac DMG, an AppImage or Flatpak, a Linux arm64 build, and a `catav`
source package on the AUR (P2).

## After the final review

The whole-branch review (b3476e3..75e8c16) said "ready to merge: with fixes", no Critical. One fix
wave, re-reviewed (every finding ADDRESSED), then the final rehearsal C-2 above:

- **F1** "Removing the package takes the access back" said more than udev and logind do: removing
  the package removes the rule; access already granted lasts until a restart or a replug, and a
  rule copied to `/etc/udev/rules.d/` by hand stays. Reworded everywhere (README, release notes,
  package descriptions, PKGBUILD, maintainer-script comments, this note's checklist, the plan's
  Review Focus 5). `289c6f7`
- **F2** `make dmg` on the Mac now finds Homebrew's keg-only cargo for the notices step. `55d104d`
- **F3** the AUR test's placeholder check really fails now (a `!`-negated command never trips
  `set -e`). `39964ab`
- **F4** `msi-test.ps1` asserts Catav quit by itself (exit code 0) after the upgrade and the
  uninstall. `07a9e1b`
- **F5** `package-test.sh` asserts the .deb and .rpm carry their udev scriptlets. `4c42ef2`
- **F6** `set-version.sh` checks every file took the version before writing, and reads an unquoted
  one. `d13e844`
- **F7** the .rpm's licence is `MIT AND OFL-1.1`; the .deb's copyright names the OFL fonts. `92f0280`
- **F8** the README's Windows section: start from the Start menu; removing the zip; Open at login
  is removed for the user who uninstalls. `59b0dd3`

Final: Ruling: declined-to-judge lines all stand — CFBundleVersion "1" (plan names only the short
version; drag-replace unaffected); the `com.dmytro.catav` fixture string in MacShellTests
(pre-existing, not a URL; the user's call); 4b preview Run/autostart leftovers (30-day CI artifacts,
not a release); the interactive MSI files-in-use prompt (real-PC try checklist); restarting after an
MSI upgrade (outside plan/spec); `catav-bin` name availability on the AUR (external; the user checks
at publish); actions pinned by tag, taiki cargo-deny unpinned (existing practice); the arm64-only Mac
app (existing); a partial `gh release create` failure (only a real tag exercises it); no `/run/udev`
guard (`|| true` keeps installs safe); static release notes with `<version>` placeholders (process
choice); the tray's "see README" text (4b) — cost if wrong: each resurfaces on a real-machine try or
the first real release.

Deferred minors from the final review and its re-review (verbatim from the ledger):

- Final: minor (deferred): Linux autostart entry outlives the package (add TryExec= in autostart::entry; 4b code).
- Final: minor (deferred): ci.yml:1-8 header comment stale ("preview packages", "every push and pull request").
- Final: minor (deferred): the SF font gate skips on macOS CI with only a println — a ::warning:: would make it visible.
- Final: minor (deferred): third-party-notices.py's licence fallback is keyed by crate name only (a version bump reuses old files).
- Final: minor (deferred): docs.test.sh comment says "up to the next ## heading" but the range ends at "## Build from source".
- Final: minor (deferred): plan:505 Task 8 text still says "how to take it back (remove the package)" (the plan's Review Focus 5 was corrected).
- Final: minor (deferred): packaging/linux/rpm/postun.sh:3 comment line overlong.

**The release, when the user is ready:** push `main`; tag `v2.0.0` and push the tag (the Release
workflow runs CI, builds the DMG and publishes the nine assets); then publish `catav-bin` to the AUR
from `catav-bin-2.0.0-aur.tar.gz` (README › Releasing); delete `release-test/packaging` on GitHub.
