# Packaging, CI and Releases (Phase 5) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** one version tag builds, tests and publishes Catav 2.0.0 for every platform:
- the Mac DMG;
- Windows `.msi` and `.zip`;
- Linux `.deb`, `.rpm`, an AUR package and a `.tar.gz`;

all within the size budgets, with README install sections per platform. CI is proven green on GitHub before the merge.

**Architecture:**
1. **CI builds and tests the packages on every push.** It installs each package into a clean system, runs the app, and uninstalls it:
   - Linux: in containers;
   - Windows: on the runner with `msiexec`.
2. **The release workflow calls CI** (`workflow_call`) and adds the signed DMG. A tag publishes exactly the files that CI built and tested. A push to `release-test/**` rehearses everything except the publish.
3. **Small, tested scripts** hold the logic, and the workflows only call them:
   - version;
   - sizes;
   - the Linux tarball;
   - the package install tests;
   - the icon;
   - the AUR files.

**Tech Stack:**
- Rust 1.92.0;
- `cargo-deb`, `cargo-generate-rpm`, WiX Toolset v6 (the `wix` .NET tool), `makepkg` (in an `archlinux` container);
- `embed-resource` (build-dependency: the exe's icon and version);
- bash, PowerShell, Python 3 (stdlib only);
- GitHub Actions, `gh` (read-only).

**Spec:** `docs/superpowers/specs/2026-12-02-rust-core-multiplatform-design.md`: §2 Goals and Non-goals; §4 "Packages and CI"; §5 phase 5; §6.

**Inputs every implementer reads for their task:**
- `docs/superpowers/notes/2026-12-04-phase4b-handoff.md`: "Carries into phase 5", the Windows and Linux try checklists, the sizes;
- `.github/workflows/ci.yml` and `release.yml`: the SHA-256 checkout step, which every job repeats, because actions/checkout can't fetch from this repository.

## Global Constraints

- **The user's decisions (2026-12-08):**
  - CI is proven by **pushing at checkpoints** (see "Checkpoints"). Pushes are branch-only, never `main` or a tag. The user types each push.
  - The first Windows/Linux release is **2.0.0**: one version for every platform, from one tag.
- **Earlier decisions that still hold:**
  - Settings lives inside the one desktop program (4b).
  - The Linux binary budget was raised (4b).
  - Frame rates and CPU targets are unchanged.
  - d-CPU only with the user's OK.
  - There's no Windows PC or Linux machine available: real-hardware checks go to the try checklists.
- **Size budgets (bytes), checked by `scripts/check-sizes.sh` on every push:**
  - Linux x86-64 binary ≤ **10,485,760** (user, 4b);
  - Windows binary ≤ **8,388,608**;
  - each Linux and Windows package (`.deb`, `.rpm`, `.tar.gz`, `.msi`, `.zip`) ≤ **6,291,456**;
  - `Catav.app` ≤ v1.0.0's `Catav.app` + **3,145,728** (spec §4).
- **Release profile unchanged** (`opt-level="s"`, LTO, `codegen-units=1`, `strip`, `panic="abort"`, and the per-package `opt-level = 3`).
- **Linux targets:**
  - glibc ≤ **2.35**: Ubuntu 22.04+, Debian 12+, Mint 21+, current Fedora and Arch;
  - x86-64 only;
  - an X11 client (XWayland on Wayland desktops);
  - desktops: GNOME, KDE Plasma 6, Cinnamon, Xfce.
- **Names:**
  - the package is `catav`; the AUR package is `catav-bin`;
  - the installed command stays `catav-desktop`;
  - the desktop entry and icon are named `catav`;
  - asset names are exactly the table in "Release assets".
- **No personal details in the repo:**
  - Maintainer and packager are **"Catav contributors"**, with no email.
  - The repository's GitHub URL is never committed. Release-time files take it from `$GITHUB_REPOSITORY`.
- **Never push, tag or publish.** The controller asks the user for each push, and the publish step runs only on a `v*` tag, which the user pushes. The AUR upload is the user's. `gh` calls are read-only (`run list/view/watch/download`, `release view/download`). Anything that changes GitHub state (`rerun`, `cancel`, `workflow run`) needs the user's OK first.
- **Unsigned on Windows and Linux** (spec non-goal "paid signing"). The Mac DMG is signed by the same certificate as v1.0.0 (`make-dmg.sh` checks it).
- **Privacy (spec §2):**
  - The app does no networking, and the installers send nothing.
  - The `.deb`, `.rpm` and AUR descriptions state the keyboard-access trade-off, as the udev rule's comment does.
- **Dependencies:**
  - Crates (build-dependencies included) must be MIT/Apache/BSD/zlib-compatible, with `cargo deny check` green.
  - Build tools aren't shipped, but each is pinned to an exact version in the workflow.
- **The Mac is unaffected:**
  - `make test` stays green;
  - `snap_hashes.txt`, the golden traces, the UI goldens and `make ca-parity` are unchanged;
  - the C ABI is unchanged.
- **Scripts:**
  - `#!/usr/bin/env bash` scripts must run on macOS's bash 3.2 and Linux's bash 5;
  - Python is stdlib only;
  - each script's logic is tested in `scripts/tests/` (Task 2's harness), which `make test` and CI's Linux test job run.
- **Docker:**
  - Stop below 15 GiB free.
  - Never prune or delete other projects' images, volumes or cache; only `catav-*` volumes may be cleaned.
  - Never stop or restart Docker Desktop; the user does that.
  - Docker can serve stale files: checksum the sources and force a rebuild of edited crates.
  - The images' recipes are in `.superpowers/desktop-verify/`.
  - The local images are arm64: local package tests build aarch64 packages, and x86-64 is proven at the checkpoints.
- **Commits:**
  - run `cd rust && cargo fmt` first;
  - lint the workflows with actionlint (`docker run --rm -v "$PWD":/repo -w /repo rhysd/actionlint:<pinned tag>`);
  - `make test` stays green after every task;
  - every message ends with `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`.

## Checkpoints

The controller, never a subagent, asks the user to type the push. A subagent then reads the run with `gh` and fixes what is red.

| Checkpoint | After | The user types | Green means |
|---|---|---|---|
| A | Task 1 starts | `! git push -u origin feature/packaging` | every CI job except `bench` (non-gating) |
| B | Task 6 | `! git push origin feature/packaging` | A, plus every package job (Linux in containers, Windows MSI) |
| C | Task 7 | `! git push origin feature/packaging:release-test/packaging` | the Release workflow's rehearsal: CI, the signed DMG, sizes, `SHA256SUMS.txt`, the AUR files; the publish step skipped |

**Reading a run:**
1. `gh run list --branch <branch> --limit 3` to find it.
2. `gh run watch <id> --exit-status`, in the background (CI takes 30–45 min).
3. `gh run view <id> --log-failed > <workspace>/ci-<checkpoint>-<round>.log`.
4. `gh run download <id> -n <artifact> -D <workspace>/artifacts/` for files to inspect.

**Each fix round:**
- one commit per cause;
- the controller asks for the same push again;
- after 4 rounds at one checkpoint, the controller rules or asks.

The user deletes `release-test/packaging` on GitHub after the merge.

## Release assets

`<v>` is the version (`2.0.0`). Every file comes from the run that the tag (or rehearsal) started.

| Asset | Made in | Task |
|---|---|---|
| `catav-<v>-linux-x86_64.tar.gz` | CI `linux` | 3 |
| `catav_<v>-1_amd64.deb` | CI `linux` | 3 |
| `catav-<v>-1.x86_64.rpm` | CI `linux` | 4 |
| `catav-bin-<v>-aur.tar.gz` (`PKGBUILD`, `.SRCINFO`, and the `.install` file if Task 5 needs one) | CI `aur` | 5 |
| `Catav-<v>-windows-x86_64.msi` | CI `windows` | 6 |
| `Catav-<v>-windows-x86_64.zip` | CI `windows` | 6 |
| `Catav-<v>.dmg`, `Catav-<v>.dmg.sha256` | Release `mac` | 7 |
| `SHA256SUMS.txt` (every asset above) | Release `publish` | 7 |

## Review Focus

1. **A Windows PC without the Visual C++ runtime** (a clean Windows 10/11). Expected: `catav-desktop.exe` starts; it doesn't fail with "VCRUNTIME140.dll was not found".
   - Task 6: `msi-test.ps1`'s check that the exe imports no `vcruntime*` or `msvcp*` DLL (static CRT).
2. **A distribution older than CI's runner** (Ubuntu 22.04, Debian 12, Mint 21). Expected: the `.deb` installs and the app starts. A binary built on Ubuntu 24.04 needs glibc 2.39 and won't run there.
   - Task 3: the glibc gate (≤ 2.35), and the install-and-run test in `ubuntu:22.04` and `debian:12`.
3. **A minimal install that lacks the X libraries the app loads at run time** (winit, softbuffer and x11rb `dlopen` libX11, libX11-xcb, libxcb, libXcursor, libXrandr and libXi). Expected: the package manager pulls them in, and the app starts.
   - Tasks 3–5: the probe runs in a container where only the package and Xvfb were installed.
4. **Upgrading or uninstalling on Windows while Catav runs.**
   - Expected for both:
     - no reboot prompt (exit code 0, not 3010);
     - the files are replaced or removed;
     - the app quits through its existing `WM_QUERYENDSESSION`/`WM_ENDSESSION` handling (Restart Manager).
   - Expected on upgrade: an "Open at login" entry survives.
   - Expected on a full uninstall: it goes.
   - Task 6: `msi-test.ps1`'s upgrade and uninstall cases.
5. **A Linux package whose rule hasn't taken effect yet.** This happens after an install without a re-login, in a container, or with udev not running.
   - Expected:
     - the install doesn't fail;
     - the help in Settings and the first-run window says to reload the rules (or log out and in), not to copy a file the download doesn't have;
     - removing the package removes the rule, and the access already granted ends after a restart or replug.
   - Task 3: `the_commands_skip_the_copy_when_a_package_installed_the_rule`, and the container install with no udev.

---

### Task 1: CI's first green run (checkpoint A)

**Files:**
- Modify, as the runs show: `.github/workflows/ci.yml`, and code or tests named in a failing log.

**Interfaces:**
- Consumes: CI as phase 4 left it (jobs `test`, `desktop`, `deny`, `bench`).
- Produces: a CI run on `feature/packaging` where every job except `bench` is green. The Windows smoke step no longer has `continue-on-error`.

- [ ] **Step 1: Checkpoint A.** The controller asks the user to type `! git push -u origin feature/packaging`, then waits for the run (see "Reading a run").
- [ ] **Step 2: Sort every red step** in the report: job, step, cause, and class.
  - **code**: a test or build fails on a real runner;
  - **workflow**: a step's commands or a missing tool;
  - **runner**: a hosted image's limits.

  Nothing is re-recorded or loosened to pass. A UI golden that misses on one OS has its `ui-actual-<os>` artifact compared with the golden, and the cause is found (the raster and fonts are ours, so a platform difference is a finding). Re-recording needs a ruling naming the cause.
- [ ] **Step 3: For each code cause, reproduce it locally first.** Use the Mac, Docker Linux (`catav-t9`) or Wine (`catav-wine10`). Write a failing test where one can show it, fix the cause, then run the test and `make test` to green.
  - The known Wine-only panics (`ui_stats` and `ui_host`, E_NOINTERFACE) aren't reproductions. On the real runner they pass or show their own cause.
- [ ] **Step 4: Fix workflow and runner causes in `ci.yml`.** Lint with actionlint. Expected: no findings.
- [ ] **Step 5: Commit each cause separately**, e.g. `ci: <what was wrong>`. The controller asks for the push again, and you repeat from Step 2 until green.
- [ ] **Step 6: When the Windows smoke step has passed in a run, remove its `continue-on-error` and the comment that says to.** Commit `ci: the Windows smoke run gates`. Checkpoint B proves it.

### Task 2: One version, 2.0.0, and the script tests

**Files:**
- Create:
  - `scripts/set-version.sh`;
  - `scripts/tests/run.sh`;
  - `scripts/tests/version.test.sh`.
- Modify:
  - `scripts/check-version.sh`;
  - `Makefile` (`test` runs `scripts/tests/run.sh` after `rust-test`);
  - `.github/workflows/ci.yml` (the `test` job on Linux runs `scripts/tests/run.sh`);
  - `project.yml`;
  - `rust/catav-desktop/Cargo.toml`;
  - `rust/Cargo.lock`;
  - `rust/catav-desktop/src/ui/settings/about.rs` and `mod.rs`, `src/app.rs`, and `tests/ui_settings.rs` (the About tab's version, below).

**Why About changes:** `settings-about-{light,dark}.png` show `Version 0.1.0`, from `env!("CARGO_PKG_VERSION")`, so every release would break them.
- The Settings view is given its version text (`version: &'static str`).
- The app passes `env!("CARGO_PKG_VERSION")`.
- The golden tests pass `"0.1.0"`.

So the goldens stay byte-identical across releases.

**Interfaces:**
- Produces:
  - `scripts/check-version.sh [vX.Y.Z]`:
    - checks that `project.yml`'s `CFBundleShortVersionString`, `rust/catav-desktop/Cargo.toml`'s `version` and `rust/Cargo.lock`'s `catav-desktop` entry agree, and with the tag if one is given;
    - prints the version alone on stdout;
    - on a mismatch, exits 1 and names the file.
  - `scripts/set-version.sh X.Y.Z`:
    - rewrites all three places as text (no cargo run);
    - a number that isn't `N.N.N` exits 2 and changes nothing.
  - Both honour `CATAV_ROOT` (default: the repository root), so tests can run them on a fixture copy.
  - `scripts/tests/run.sh`:
    - runs every `scripts/tests/*.test.sh`, each a list of `test_*` functions;
    - prints `ok`/`FAIL <name>` per test;
    - exits 1 on any failure.

- [ ] **Step 1: Write `scripts/tests/run.sh` and `version.test.sh`.** Each test builds a fixture root from the three files' relevant lines.
  - `test_agreeing_versions_print_the_version`: all at `2.0.0`. Exits 0; stdout is `2.0.0`.
  - `test_a_disagreeing_file_is_named`: Cargo.toml at `1.9.0`. Exits 1; stderr contains `rust/catav-desktop/Cargo.toml`.
  - `test_the_tag_must_match`: `v2.0.0` exits 0; `v2.0.1` exits 1.
  - `test_set_version_writes_every_place`: `set-version.sh 2.1.0`, then `check-version.sh` prints `2.1.0`.
  - `test_set_version_rejects_a_bad_number`: `2.0` exits 2, and the fixture is byte-identical afterwards.
  - Rust, in `tests/ui_settings.rs`: `the_about_tab_shows_the_version_it_is_given`. A view given `"9.8.7"` shows `Version 9.8.7`.
- [ ] **Step 2: Run `scripts/tests/run.sh` and `cd rust && cargo test -p catav-desktop --test ui_settings`.** Expected: FAIL:
  - `set-version.sh` is missing;
  - `check-version.sh` reads only `project.yml`;
  - the view takes no version.
- [ ] **Step 3: Implement both scripts and the About tab's injected version.** `check-version.sh` keeps working with a tag argument as `release.yml` calls it today.
- [ ] **Step 4: Run both again.** Expected: every test `ok` or PASS, and every UI golden byte-identical.
- [ ] **Step 5: Run `scripts/set-version.sh 2.0.0` in the repository**, then:

  ```bash
  cd rust && cargo metadata --locked --format-version 1 >/dev/null && cd .. && scripts/check-version.sh v2.0.0
  ```

  Expected: `2.0.0`, and the lock is accepted.
- [ ] **Step 6: Hook up `make test` and CI's Linux `test` job.** Run `make test`. Expected: TEST SUCCEEDED, the script tests `ok`, and the goldens unchanged.
- [ ] **Step 7: Commit** `release: one version for every platform, 2.0.0; the script tests`.

### Task 3: Linux, the tarball and the `.deb`

**Files:**
- Create:
  - `packaging/linux/catav.desktop`;
  - `packaging/linux/debian/postinst` and `packaging/linux/debian/postrm`;
  - `scripts/package-linux.sh`;
  - `scripts/package-test.sh`;
  - `scripts/check-glibc.sh`;
  - `scripts/tests/package-linux.test.sh`.
- Modify:
  - `rust/catav-desktop/Cargo.toml` (`[package.metadata.deb]`);
  - `rust/catav-desktop/src/ui/settings/privacy.rs` and `src/ui/welcome.rs` (the help text);
  - `rust/catav-desktop/tests/ui_settings.rs` and `ui_welcome.rs`;
  - `.github/workflows/ci.yml`.

**Interfaces:**
- Consumes: `scripts/check-version.sh` (Task 2) for `<v>`.
- Produces:
  - **`scripts/package-linux.sh <binary> <version> <arch> <out-dir>`** writes `<out>/catav-<v>-linux-<arch>.tar.gz`. Its single top folder `catav-desktop/` holds:
    - `catav-desktop`;
    - `70-catav-input.rules`;
    - `catav.desktop`;
    - `icons/hicolor/<N>x<N>/apps/catav.png` for N = 16, 32, 64, 128, 256, 512;
    - `LICENSE.txt`, `OFL-NotoSans.txt` and `THIRD-PARTY-NOTICES.txt`.

    The icons are the Mac's `Catav/Resources/Assets.xcassets/AppIcon.appiconset/` PNGs (64 is `icon_32x32@2x.png`). Check each one's pixel size.
  - **`scripts/package-test.sh <deb|rpm|aur> <file>`** runs as root inside a clean image. It installs the package with the image's package manager, so dependencies resolve. Then it checks:
    - `/usr/bin/catav-desktop`;
    - `/usr/share/applications/catav.desktop`, which `desktop-file-validate` accepts;
    - `/usr/share/icons/hicolor/256x256/apps/catav.png`;
    - `/usr/lib/udev/rules.d/70-catav-input.rules`;
    - the notices under `/usr/share/doc/catav/` (or `/usr/share/licenses/catav-bin/` for `aur`).

    It installs only `xvfb` (and `xauth`) besides the package, runs `xvfb-run -a catav-desktop --probe idle --seconds 2`, and needs an `^ENERGY idle catav` line. Then it removes the package and checks that the binary and the rule are gone.
  - **`scripts/check-glibc.sh <binary> <max>`** exits 1 and names the newest `GLIBC_x.y` symbol version if it is newer than `<max>`.
  - **`privacy::udev_commands(rule_installed: bool) -> &'static str`** and **`privacy::rule_installed() -> bool`**. The latter checks `/usr/lib/udev/rules.d/70-catav-input.rules` or `/etc/udev/rules.d/70-catav-input.rules`.
  - **CI job `linux`** (replaces `desktop`'s Linux leg) runs in `container: ubuntu:22.04`:
    - clippy, the release build, the smoke run and `check-glibc.sh … 2.35`;
    - the tarball and the `.deb`, uploaded with `archive: false` under their asset names.
  - **CI job `linux-packages`** (needs `linux`) runs a matrix of `{image, kind}` (`ubuntu:22.04` deb, `debian:12` deb) with `package-test.sh`.
  - **CI job `windows`** is `desktop`'s Windows leg, unchanged until Task 6.

- [ ] **Step 1: Write the failing UI tests.**
  - `the_commands_skip_the_copy_when_a_package_installed_the_rule`: `udev_commands(true)` has no `cp`. It contains `udevadm control --reload` and `udevadm trigger --subsystem-match=input`, and the note says logging out and in also works.
  - `the_commands_copy_the_rule_from_the_download_otherwise`: `udev_commands(false)` equals today's `UDEV_COMMANDS`.
  - The first-run Keys step and Privacy show `udev_commands(rule_installed())`. The UI tests inject `false`, so the goldens are unchanged.
- [ ] **Step 2: Run** `cd rust && cargo test -p catav-desktop --test ui_settings --test ui_welcome`. Expected: FAIL (`udev_commands` is missing).
- [ ] **Step 3: Implement the two functions.** Use them in both windows and keep the shared `linux_help`.
- [ ] **Step 4: Run the same tests and the UI goldens.** Expected: PASS, with every golden byte-identical.
- [ ] **Step 5: Write `package-linux.test.sh`** (a fake binary in a temp dir: the tarball lists exactly the layout above, and the icons' PNG headers state the right sizes), and write `package-test.sh`. Build a `.deb` with cargo-deb's defaults (no metadata yet) in `catav-t9` for aarch64. Run `package-test.sh deb` in `debian:12` (arm64). Expected: FAIL on the missing desktop entry or rule.
- [ ] **Step 6: Add `[package.metadata.deb]` and the maintainer scripts.**
  - `name = "catav"`.
  - `maintainer = "Catav contributors"`.
  - `depends = "$auto, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxrandr2, libxi6"`.
  - The assets are the tarball's files at the paths above.
  - The extended description says what the rule grants (read and write access to keyboards for the active user's programs), as the rule's comment does.
  - `postinst` (configure) and `postrm` (remove, purge) run `udevadm control --reload` and `udevadm trigger --subsystem-match=input --action=change`, only if `udevadm` exists, each with `|| true`.
- [ ] **Step 7: Run `package-linux.test.sh`**, then `package-test.sh deb` in `debian:12` and `ubuntu:24.04` (arm64). Expected: PASS: the probe prints ENERGY, and the removal is clean.
- [ ] **Step 8: Rework CI** into the `linux`, `linux-packages` and `windows` jobs above. In the container, install git (for the checkout step) and the build packages; rustup installs from the toolchain file. Run actionlint. Expected: no findings.
- [ ] **Step 9: Commit** `linux: the .deb and the tarball, built for glibc 2.35 and tested in clean systems`.

### Task 4: Linux, the `.rpm`

**Files:**
- Modify:
  - `rust/catav-desktop/Cargo.toml` (`[package.metadata.generate-rpm]`);
  - `.github/workflows/ci.yml`;
  - `scripts/package-test.sh` (the `rpm` case, if Task 3 left it out).
- Create: `packaging/linux/rpm/post.sh` and `postun.sh`, the same udev reload as the `.deb`'s.

**Interfaces:**
- Consumes: Task 3's layout, `package-test.sh` and the `linux` job.
- Produces: `catav-<v>-1.x86_64.rpm` from the `linux` job, and the `linux-packages` matrix entry `fedora:latest` rpm.

- [ ] **Step 1: Run `package-test.sh rpm`** in `fedora:latest` (arm64) against an `.rpm` from cargo-generate-rpm's defaults. Expected: FAIL (no desktop entry or rule).
- [ ] **Step 2: Add the metadata.**
  - `name = "catav"`, `release = "1"`, `license = "MIT"`.
  - The summary and description carry the keyboard-access note.
  - The same assets as the `.deb`.
  - Requires: auto, plus `libX11`, `libX11-xcb`, `libxcb`, `libXcursor`, `libXrandr` and `libXi`.
  - The `post_install_script`, `post_uninstall_script` and packager are as in Task 3, with no email.
- [ ] **Step 3: Run `package-test.sh rpm`** in `fedora:latest` (arm64). Expected: PASS.
- [ ] **Step 4: Build the `.rpm` in the `linux` job** and add the matrix entry. Run actionlint.
- [ ] **Step 5: Commit** `linux: the .rpm, tested on Fedora`.

### Task 5: Linux, the AUR package `catav-bin`

**Files:**
- Create:
  - `packaging/aur/PKGBUILD.in`;
  - `packaging/aur/catav-bin.install` (only if the check in Step 2 says so);
  - `scripts/aur-files.sh`;
  - `scripts/tests/aur.test.sh`.
- Modify: `scripts/package-test.sh` (the `aur` case) and `.github/workflows/ci.yml`.

**Interfaces:**
- Consumes: `catav-<v>-linux-x86_64.tar.gz` (Task 3).
- Produces:
  - **`scripts/aur-files.sh <version> <tarball> <repository> <out-dir>`** fills `PKGBUILD.in`:
    - `@VERSION@`;
    - `@SHA256@` (the tarball's);
    - `@REPOSITORY@` (`owner/name`, from `$GITHUB_REPOSITORY`);

    and writes `<out>/PKGBUILD`. Inside Arch, it also writes `.SRCINFO` (`makepkg --printsrcinfo`) and `catav-bin-<v>-aur.tar.gz`.
  - **The CI job `aur`** (needs `linux`) runs in `container: archlinux:latest`:
    - `aur-files.sh` against the run's tarball;
    - `package-test.sh aur`, which runs `makepkg` as a non-root user with the tarball beside the `PKGBUILD`, so nothing is downloaded, then `pacman -U` and `pacman -R`;
    - the upload of `catav-bin-<v>-aur.tar.gz`.
- `PKGBUILD.in` holds:
  - `pkgname=catav-bin`, `provides=(catav)`, `conflicts=(catav)`, `arch=(x86_64)`;
  - `depends=(glibc gcc-libs libxkbcommon-x11 libx11 libxcb libxcursor libxrandr libxi hicolor-icon-theme)`;
  - `license=(MIT OFL-1.1)`;
  - the source is `catav-$pkgver-linux-x86_64.tar.gz::https://github.com/@REPOSITORY@/releases/download/v$pkgver/catav-$pkgver-linux-x86_64.tar.gz`;
  - `package()` installs the tarball's files to the same paths as the `.deb`, with the notices in `/usr/share/licenses/catav-bin/`.

- [ ] **Step 1: Write `aur.test.sh`.**
  - `test_the_pkgbuild_is_filled`: no `@` placeholder is left; `pkgver=2.0.0`; the sha256 equals `shasum -a 256` of the fixture tarball; the URL names the given repository.
  - `test_no_repository_is_committed`: `git grep -n "github.com/[A-Za-z0-9-]*/catav"` finds nothing outside `PKGBUILD.in`'s placeholder.

  Run it. Expected: FAIL (no script).
- [ ] **Step 2: Implement `aur-files.sh` and `PKGBUILD.in`.** In an `archlinux` container (amd64; emulated locally, or at checkpoint B), check whether pacman's systemd hooks reload udev rules for files under `usr/lib/udev/rules.d`. Add `catav-bin.install` with the Task 3 reload only if they don't, and report which.
- [ ] **Step 3: Run `scripts/tests/run.sh`.** Expected: `ok`. The `makepkg` run is proven in CI.
- [ ] **Step 4: Add the `aur` job.** Run actionlint.
- [ ] **Step 5: Commit** `linux: the AUR package catav-bin, built and installed on Arch in CI`.

### Task 6: Windows, the `.msi` and `.zip` (checkpoint B)

**Files:**
- Create:
  - `rust/.cargo/config.toml`;
  - `rust/catav-desktop/build.rs`;
  - `packaging/windows/catav.rc`;
  - `packaging/windows/catav.ico`;
  - `scripts/make-ico.py`;
  - `scripts/tests/ico.test.sh`;
  - `packaging/windows/catav.wxs`;
  - `scripts/package-windows.sh`;
  - `scripts/msi-test.ps1`.
- Modify:
  - `rust/catav-desktop/Cargo.toml` (build-dependency `embed-resource`);
  - `rust/deny.toml` (if needed);
  - `.github/workflows/ci.yml` (the `windows` job).

**Interfaces:**
- Consumes: `check-version.sh` (Task 2), and `third-party-notices.py` (as today).
- Produces:
  - **`rust/.cargo/config.toml`**: `[target.x86_64-pc-windows-msvc] rustflags = ["-C", "target-feature=+crt-static"]`.
  - **`build.rs`**: when `CARGO_CFG_TARGET_OS == "windows"`, it compiles `catav.rc` with embed-resource:
    - the icon is `catav.ico`;
    - VERSIONINFO has `ProductName` "Catav" and `FileDescription` "Catav", with `ProductVersion` and `FileVersion` from `CARGO_PKG_VERSION`.

    Otherwise it does nothing. It must also build for the mingw target (Docker).
  - **`scripts/make-ico.py <out.ico>`** packs the Mac PNGs (16, 32, 64, 128, 256) into an ICO, with PNG-compressed entries.
  - **`scripts/package-windows.sh <exe> <version> <out-dir>`** writes:
    - `Catav-<v>-windows-x86_64.zip`, holding `catav-desktop/` with the exe, `LICENSE.txt`, `OFL-NotoSans.txt` and `THIRD-PARTY-NOTICES.txt`;
    - `Catav-<v>-windows-x86_64.msi`: `wix build packaging/windows/catav.wxs -d Version=<v> …`, with WiX v6 pinned and installed by `dotnet tool install --global wix --version <6.x pinned>`. Add `WixToolset.Util.wixext` at the same version if the custom action uses `WixQuietExec`.
  - **`catav.wxs`** (WiX v4+ syntax):
    - a per-machine install to `ProgramFiles64Folder\Catav`;
    - a fixed `UpgradeCode`, generated once and never changed (a comment says so);
    - `MajorUpgrade`;
    - a Start Menu shortcut "Catav";
    - the ARP icon and the notices;
    - on a full uninstall only (`REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE`), a deferred, impersonated custom action deletes the value `Catav` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, ignoring failure.
  - **`scripts/msi-test.ps1 <msi> <msi-next> <version>`** runs on the runner, in order:
    1. The exe's imports name no `vcruntime*` or `msvcp*` DLL, and its `ProductVersion` is `<version>`.
    2. Install with `/qn`: exit 0; the exe and the shortcut exist.
    3. Start the app, set the Run value as the app does (`"<exe path>"`), and install `<msi-next>` (the same build with version `2.0.1`, from `package-windows.sh`) with `/qn`: exit 0, not 3010; the exe's version is 2.0.1; the Run value is still there.
    4. Start the app and uninstall with `/qn`: exit 0, not 3010; no `catav-desktop` process; the folder is gone; the Run value is gone.

- [ ] **Step 1: Write `ico.test.sh`.** `test_the_icon_has_every_size`: the ICO header counts 5 entries, sized 16, 32, 64, 128 and 256 (256 is stored as 0). Run it. Expected: FAIL (no script).
- [ ] **Step 2: Implement `make-ico.py` and generate `catav.ico`.** Run the test. Expected: `ok`.
- [ ] **Step 3: Write `msi-test.ps1`.** It is proven only on the runner.
- [ ] **Step 4: Add the static CRT, `build.rs`, `catav.rc`, `catav.wxs` and `package-windows.sh`.** Cross-build the exe for `x86_64-pc-windows-gnu` in `catav-t9` (`build.rs` through windres). Expected: the build succeeds and `x86_64-w64-mingw32-objdump -p` shows a `.rsrc` section with the icon group and version.
- [ ] **Step 5: In the `windows` job:**
  1. build;
  2. clippy;
  3. smoke;
  4. `package-windows.sh` for `<v>` and for `2.0.1`;
  5. `msi-test.ps1`;
  6. the wake-up gate (as today);
  7. upload the `.msi` and `.zip` under their asset names (not the `2.0.1` build).

  Run `cargo deny check` (expected: green) and actionlint.
- [ ] **Step 6: Commit** `windows: the .msi and .zip, a static C runtime, the exe's icon and version`.
- [ ] **Step 7: Checkpoint B.** The controller asks for `! git push origin feature/packaging`, and you fix as in Task 1 until every job except `bench` is green.
  - If Restart Manager doesn't close the app under `/qn`, try a custom action before `InstallValidate` that runs the installed exe with a new `--quit` (the single instance's `WM_COPYDATA`), waiting up to 5 s. That is a ruling.

### Task 7: Sizes and the release workflow (checkpoint C)

**Files:**
- Create: `scripts/check-sizes.sh` and `scripts/tests/sizes.test.sh`.
- Modify:
  - `.github/workflows/ci.yml` (`on: workflow_call`; `push` ignores `release-test/**` and tags, so each push runs CI once; sizes in `linux` and `windows`);
  - `.github/workflows/release.yml` (rewrite);
  - `scripts/make-dmg.sh` (the notices);
  - `Makefile` (`dmg` passes what `make-dmg.sh` needs).

**Interfaces:**
- Consumes: every asset name in "Release assets" (Tasks 3–6), and `check-version.sh`.
- Produces:
  - **`scripts/check-sizes.sh <path>…`** checks each path against the budget its name matches (the Global Constraints' numbers):
    - a file is measured by its bytes;
    - `Catav.app` is measured as the sum of its files' bytes;
    - the binaries match `catav-desktop` (Linux) and `catav-desktop.exe`;
    - a path with no budget fails;
    - an over-budget path exits 1, naming the path, its size and the budget.

    `MAC_APP_MAX` = v1.0.0's `Catav.app` bytes + 3,145,728, measured once from the v1.0.0 DMG (`gh release download v1.0.0`), with the base value and the date in a comment.
  - **`make-dmg.sh`** puts `THIRD-PARTY-NOTICES.txt` beside `Catav.app` in the image (`third-party-notices.py --package catav-ffi --target aarch64-apple-darwin`).
  - **`release.yml`** runs on `push` to tags `v*` and branches `release-test/**`:
    - **`ci`**: `uses: ./.github/workflows/ci.yml`.
    - **`mac`** (`xcode-27`): today's steps (the version check only on a tag), the DMG, `check-sizes.sh` on `Catav.app`, and the DMG uploaded.
    - **`publish`** (needs `ci` and `mac`):
      1. download every asset;
      2. `check-sizes.sh` on all;
      3. write `SHA256SUMS.txt`;
      4. on a tag only: `check-version.sh "$GITHUB_REF_NAME"`, then `gh release create` with every asset, `--title "Catav <v>"` and `--notes-file .github/release-notes.md`;
      5. otherwise: the asset list and sums in the step summary.

- [ ] **Step 1: Write `sizes.test.sh`.**
  - `test_files_within_budget_pass`: a sparse `catav_2.0.0-1_amd64.deb` of 6,291,456 bytes. Exits 0.
  - `test_one_byte_over_fails_and_says_so`: 6,291,457 bytes. Exits 1; the output names the file, `6291457` and `6291456`.
  - `test_a_file_without_a_budget_fails`: `notes.txt`. Exits 1.
  - `test_the_mac_app_is_summed`: a fake `Catav.app` over `MAC_APP_MAX`. Exits 1.

  Run it. Expected: FAIL (no script).
- [ ] **Step 2: Implement `check-sizes.sh`.** Measure v1.0.0's app for `MAC_APP_MAX`. Run the tests. Expected: `ok`.
- [ ] **Step 3: Change `make-dmg.sh`, `ci.yml` and `release.yml`** as above. Run actionlint. Expected: no findings.
- [ ] **Step 4: Commit** `release: one tag publishes every platform's packages, after CI built and tested them`.
- [ ] **Step 5: Checkpoint C.** The controller asks for `! git push origin feature/packaging:release-test/packaging`. Expected:
  - the Release run is green, and `publish` skipped `gh release create`;
  - the downloaded assets match the table's names;
  - `shasum -a 256 -c SHA256SUMS.txt` passes;
  - the DMG (mounted with `hdiutil attach -readonly`) holds `THIRD-PARTY-NOTICES.txt` naming `catav-core`;
  - the AUR tarball's `PKGBUILD` names the repository and the tarball's checksum.

  Fix as in Task 1.

### Task 8: README, release notes and the handoff

**Files:**
- Modify:
  - `README.md` ("Install" per platform, replacing "Windows and Linux preview"; "Releasing");
  - `.github/release-notes.md`.
- Create:
  - `scripts/tests/docs.test.sh`;
  - `docs/superpowers/notes/2026-12-08-phase5-handoff.md`.

**Interfaces:**
- Consumes: every asset name, `set-version.sh`, `aur-files.sh`, and the rehearsal branch pattern.

- [ ] **Step 1: Write `docs.test.sh`.** `test_every_asset_is_explained`: each asset name pattern from "Release assets", with the version as `<version>`, appears in README's Install section and in `release-notes.md`. Run it. Expected: FAIL.
- [ ] **Step 2: Write the docs.**
  - **Install:**
    - **Mac**: as today.
    - **Windows**: the `.msi` (the SmartScreen steps) or the `.zip`.
    - **Ubuntu, Debian and Mint**: `sudo apt install ./catav_<version>-1_amd64.deb`.
    - **Fedora**: `sudo dnf install ./catav-<version>-1.x86_64.rpm`.
    - **Arch**: `catav-bin` from the AUR.
    - **Other Linux**: the tarball and the udev rule by hand.
    - Checking a download: `sha256sum -c SHA256SUMS.txt --ignore-missing`.
  - **What the Linux packages grant**: the rule's trade-off, in plain words, and how to take it back (remove the package).
  - The GNOME tray note and the rest of today's preview text stay, minus "preview". The honest line that it hasn't been tried on a real Windows PC stays until the user has.
  - **Releasing:**
    1. `scripts/set-version.sh X.Y.Z`, commit;
    2. optionally rehearse: push to `release-test/<name>`;
    3. tag and push the tag;
    4. publish to the AUR: unpack `catav-bin-<v>-aur.tar.gz` into a clone of `ssh://aur@aur.archlinux.org/catav-bin.git`, commit and push.
  - **The handoff**: where it ended, the sizes, the checkpoint runs (ids), the rulings, the try checklists carried from 4b plus installing each package on a real machine, the deferred minors, and "Not in this plan".
- [ ] **Step 3: Run `scripts/tests/run.sh` and `make test`.** Expected: all `ok`, TEST SUCCEEDED.
- [ ] **Step 4: Commit** `docs: install Catav on every platform; releasing 2.0.0; the phase 5 handoff`. If anything changed since checkpoint C, the controller asks for one more `! git push origin feature/packaging` and confirms green.

## Rulings made in this plan

- **P1: WiX v6 (the `wix` .NET tool) instead of cargo-wix.** cargo-wix 0.3.9 drives WiX v3 (candle/light), which has been out of community support since 2025-02-06. *Cost:* a hand-written `.wxs` (~60 lines).
- **P2: The AUR package is `catav-bin`, from the release's tarball**, not a source build. Arch users need no Rust toolchain and get the binary CI tested, and the checksum is known at release time. *Cost:* people who prefer source builds wait for a `catav` source PKGBUILD.
- **P3: Linux packages are built in `ubuntu:22.04`** (glibc 2.35), not on the newest runner. *Cost:* older build tools in that image.
- **P4: The `.tar.gz` stays for other distributions.** *Cost:* one more asset.
- **P5: The installed command stays `catav-desktop`; the package is `catav`.** *Cost:* the command and package names differ.
- **P6: The MSI is per-machine** (Program Files, one UAC prompt), the common default, cargo-wix's template's too. *Cost:* installing needs an administrator; a per-user MSI can come later.
- **P7: The release calls CI and attaches the files CI built and tested.** Rehearsals run on `release-test/**`. *Cost:* a tag runs the full CI (about 45 min) before publishing.
- **P8: The Linux binary budget is 10 MB**, the user's 4b decision; spec §4 says 8 MB. *Cost:* none; the packages' 6 MB budget still holds.

## Not in this plan

These are left for later, all with the user's OK:
- AccessKit;
- the purr sound;
- a bold heading face;
- R3's 320 pt preview;
- R14's monospace commands;
- d-CPU;
- CPU on real hardware;
- R8's real German-layout screenshot.

The try checklists carry them.
