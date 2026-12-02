# Free macOS release: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Everything needed to publish Catav as a free, signed DMG on GitHub Releases, verified locally and published by no one yet.

**Architecture:** Shell scripts and a Makefile target produce the DMG; a GitHub Actions workflow reuses them on a tag. There's no app code change beyond the version string.

**Spec:** `docs/superpowers/specs/2026-12-02-free-release-design.md`

## Global constraints

- **No key material in the repository:** `*.p12` and `*.keychain-db` are git-ignored, and scripts write outside the repo by default.
- **Local verification uses throwaway keychains** and restores `security list-keychains -d user` afterwards. It never imports into the login keychain.
- **Never push, tag or publish.**
- **Commit messages** end with `Claude-Session: https://claude.ai/code/session_01WEzJBwbRanuq6HK1i2HXfB`.

These are scripts and configuration, so each task's test is its verification commands, run and read (TDD's configuration exception, noted in the ledger).

### Task 1: The release identity and `make dmg`

**Files:**
- Create: `scripts/setup-release-signing.sh`, `scripts/make-dmg.sh`
- Modify: `Makefile` (target `dmg`), `.gitignore`, `project.yml` (`CFBundleShortVersionString: "1.0.0"`)

**`setup-release-signing.sh`:**
- Variables: `NAME="Catav Release"`, `KEYCHAIN` (default the login keychain), `OUT_DIR` (default `$HOME/Catav-Release-Signing`).
- Creates the identity as `setup-signing.sh` does (openssl, 3650 days, codeSigning EKU) unless it exists.
- Writes `OUT_DIR/Catav-Release.p12` (mode 600) with a random 32-character password.
- Prints the password, the base64 of the `.p12` (also written to `OUT_DIR/RELEASE_P12_BASE64.txt`, mode 600) and the backup warning.

**`make dmg`:**
- `RELEASE_ID ?= Catav Release`, `RELEASE_KEYCHAIN ?=`.
- An xcodebuild Release build with `CODE_SIGN_IDENTITY="$(RELEASE_ID)"`, plus `OTHER_CODE_SIGN_FLAGS="--keychain $(RELEASE_KEYCHAIN)"` when set.
- Then `scripts/make-dmg.sh <app> build "$(RELEASE_ID)" "$(RELEASE_KEYCHAIN)"`, which:
  - reads the version;
  - runs `codesign --verify --deep --strict`;
  - stages the app and an `Applications` symlink;
  - runs `hdiutil create -volname Catav -format UDZO`;
  - signs the DMG;
  - writes the `.sha256`.

- [ ] **Verify:**
  - Create a throwaway identity with `KEYCHAIN=/tmp/catav-rel/test.keychain-db OUT_DIR=/tmp/catav-rel`.
  - Run `make dmg RELEASE_KEYCHAIN=/tmp/catav-rel/test.keychain-db`.
  - Expected:
    - the DMG and checksum exist, and `shasum -c` passes;
    - mounted read-only, it holds `Catav.app` and `Applications → /Applications`;
    - `codesign -dv` shows `Authority=Catav Release` and version 1.0.0;
    - `codesign --verify --deep --strict` passes on the app and the DMG;
    - `spctl --assess` rejects the app, as expected without notarization.
  - Then delete the throwaway keychain and check the search list is unchanged.
- [ ] **Run:** `make test`. Expected: pass.
- [ ] **Commit:** "build: make dmg — a signed Catav DMG with checksum; the release signing identity script; version 1.0.0"

### Task 2: The release workflow

**Files:**
- Create: `scripts/check-version.sh`, `scripts/ci-import-identity.sh`, `.github/workflows/release.yml`, `.github/release-notes.md`

**Interfaces:**
- `check-version.sh v1.2.3` exits 0 if `project.yml`'s `CFBundleShortVersionString` is `1.2.3`; otherwise it prints both and exits 1.
- `ci-import-identity.sh` reads `RELEASE_P12_BASE64` and `RELEASE_P12_PASSWORD` and creates `$RUNNER_TEMP/release.keychain-db` (or `$TMPDIR`) with a random password. It unlocks it with no timeout, imports with `-T /usr/bin/codesign`, runs `set-key-partition-list -S apple-tool:,apple:,codesign:`, adds it to the user search list, and writes `RELEASE_KEYCHAIN=<path>` to `$GITHUB_ENV` when set (else prints it).
- **`release.yml`:** on push of tags `v*`; `permissions: contents: write`; `runs-on: macos-26`. Steps:
  1. checkout;
  2. `brew install xcodegen`;
  3. `check-version.sh "$GITHUB_REF_NAME"`;
  4. `ci-import-identity.sh` with the secrets;
  5. `make test`;
  6. `make dmg`;
  7. `gh release create "$GITHUB_REF_NAME" build/Catav-*.dmg build/Catav-*.dmg.sha256 --title "Catav ${GITHUB_REF_NAME#v}" --notes-file .github/release-notes.md`, with `GH_TOKEN`.
- **`release-notes.md`:** the install steps (download, drag to Applications, Open Anyway once per version, allow Input Monitoring) and the checksum hint.

- [ ] **Verify:**
  - `check-version.sh`: `v1.0.0` exits 0; `v1.0.1` exits 1 with a message.
  - The YAML parses (python3 + yaml, or ruby), and the workflow has the expected keys and steps.
  - `ci-import-identity.sh` against a throwaway `.p12`, with the user's search list saved and restored. Expected: `security find-identity -v -p codesigning <keychain>` lists "Catav Release", and a `make dmg RELEASE_KEYCHAIN=<it>` succeeds without a prompt.
- [ ] **Commit:** "ci: release workflow — on a version tag, test, build the signed DMG and publish a GitHub Release"

### Task 3: License and docs

**Files:** `LICENSE`, `README.md`

- [ ] **LICENSE:** MIT, "Copyright (c) 2026 Catav contributors".
- [ ] **README:** add three sections:
  - **Install:**
    1. Download `Catav-<version>.dmg` from Releases.
    2. Drag Catav to Applications.
    3. Open it. macOS blocks it, because Catav isn't notarized (that needs Apple's paid program).
    4. Go to System Settings › Privacy & Security › Open Anyway (the button shows for about an hour after the attempt), once per downloaded version.
    5. Allow Input Monitoring. With the same signing certificate it stays allowed across updates.
  - **Build from source:** Xcode 26, `brew install xcodegen`, `make sign-setup`, then `make install`.
  - **Releasing:** run `scripts/setup-release-signing.sh` once and back up the `.p12`; add the two secrets; bump the version in `project.yml`; tag `vX.Y.Z` and push the tag.
  - Also note the license.
- [ ] **Run:** `make test` and `make build`. Expected: pass.
- [ ] **Commit:** "docs: MIT license; install, build-from-source and releasing"
