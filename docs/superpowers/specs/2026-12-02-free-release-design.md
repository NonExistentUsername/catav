# Catav: free macOS release, ready to publish (design)

*Status: approved by the user · 2026-12-02 ("Yes, let's try preparing for it, multiplatform for later"; license: "Let's do MIT"). **[call]** marks Claude's decisions.*

## Intent

Ship Catav as an open-source app anyone can install from a DMG, without paying for the Apple Developer Program. Prepare everything now; publishing waits until the user creates a GitHub repository.

## Approaches

- **Chosen: free DMG on GitHub Releases, signed with one maintainer-held self-signed certificate.** It costs nothing. Without notarization, macOS blocks the first launch of each downloaded version until the person clicks **Open Anyway** in System Settings › Privacy & Security. Signing every release with the same certificate keeps the Input Monitoring permission across updates.
- **Rejected: ad-hoc signing.** Every update would change the signature and drop the keyboard permission.
- **Rejected: the Homebrew main tap.** Since Homebrew 5.0 it no longer accepts apps that fail Gatekeeper.
- **Later, if wanted: the $99 program.** Notarization removes the prompt and changes nothing else here.
- **Multiplatform:** later, a separate project.

## What gets built

1. **`scripts/setup-release-signing.sh`** (run once by the maintainer) creates the self-signed code-signing identity **"Catav Release"** (10 years) in the login keychain. It also:
   - exports it as a password-protected `.p12` outside the repository, with a generated password printed once;
   - prints the values for two GitHub secrets, `RELEASE_P12_BASE64` and `RELEASE_P12_PASSWORD`;
   - warns to back the `.p12` up: losing it means every user re-grants keyboard access after the next update.

   The keychain and output folder can be overridden, for testing.
2. **`make dmg`** builds the Release app signed with `RELEASE_ID` (default "Catav Release"; an optional `RELEASE_KEYCHAIN`), verifies the signature, then writes:
   - `build/Catav-<version>.dmg`: the app plus an Applications shortcut, compressed. The image stays unsigned, decided after review: a signature from an untrusted certificate would only give Gatekeeper one more thing to refuse, and the checksum covers integrity. It also checks that the app is signed by the certificate recorded in `scripts/release-certificate.txt`;
   - `build/Catav-<version>.dmg.sha256`.
3. **`scripts/check-version.sh <tag>`** fails unless the tag is `v` plus the app's `CFBundleShortVersionString`. The version becomes **1.0.0** (it was "1.0").
4. **`.github/workflows/release.yml`**, on a pushed tag `v*`:
   - checks the version;
   - imports the identity from the secrets into a temporary keychain (`scripts/ci-import-identity.sh`);
   - runs `make test` and `make dmg`;
   - publishes a GitHub Release with the DMG, its checksum and install notes (`.github/release-notes.md`).

   **[call]** The runner is GitHub's `xcode-27` image (macOS 27, Xcode 27), since Catav is built with Xcode 27; the `macos-26` image only has Xcode 26 (found on the first run).
5. **Docs:**
   - **LICENSE:** MIT, "Copyright (c) 2026 Catav contributors". **[call]** No personal name; the user can change it.
   - **README "Install":** download the DMG, drag Catav to Applications, the one-time Open Anyway step, then allow Input Monitoring.
   - **README "Build from source":** Xcode, XcodeGen, `make sign-setup`, `make install`.
   - **README "Releasing":** for the maintainer.

## Constraints

- No secrets or key material ever in the repository; `*.p12` is git-ignored.
- Nothing is published or pushed. Local tests must not leave changes in the user's keychain search list.
- `make test` and `make build` stay green.
