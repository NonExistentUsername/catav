#!/bin/bash
# Builds the Rust core's C library for MacShell: rust/target/debug/libcatav_ffi.a, or
# rust/target/release/ when Xcode's $CONFIGURATION is Release. Xcode runs it before compiling
# MacShell (project.yml's preBuildScripts), on every build: cargo is incremental. The targets that
# link MacShell link the library (-lcatav_ffi, project.yml's rustLink).
set -euo pipefail
cd "$(dirname "$0")/../rust"

# Xcode's script environment has no cargo on PATH. Homebrew's rustup is keg-only, as the
# Makefile's RUSTUP_BIN says; rustup's own installer puts it in ~/.cargo/bin. A cargo already on
# PATH wins.
if ! command -v cargo >/dev/null 2>&1; then
  RUSTUP_BIN=/opt/homebrew/opt/rustup/bin
  if [ ! -x "$RUSTUP_BIN/cargo" ] && command -v brew >/dev/null 2>&1; then
    RUSTUP_BIN="$(brew --prefix rustup)/bin"
  fi
  export PATH="$PATH:$RUSTUP_BIN:$HOME/.cargo/bin"
fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo not found: install rustup (brew install rustup && rustup default stable)" >&2
  exit 1
fi

# The app's deployment target, so the library's objects link without version warnings.
export MACOSX_DEPLOYMENT_TARGET=26.0

# Always build into rust/target, where project.yml's LIBRARY_SEARCH_PATHS looks, whatever
# CARGO_TARGET_DIR or a cargo config's build.target-dir say.
TARGET_DIR="$PWD/target"

if [ "${CONFIGURATION:-Debug}" = "Release" ]; then
  cargo build --target-dir "$TARGET_DIR" --release -p catav-ffi
else
  cargo build --target-dir "$TARGET_DIR" -p catav-ffi
fi
