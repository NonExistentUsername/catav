#!/usr/bin/env bash
# set-version.sh X.Y.Z: writes the one version into project.yml (CFBundleShortVersionString),
# rust/catav-desktop/Cargo.toml and rust/Cargo.lock's catav-desktop entry, as text (no cargo run).
# Anything but N.N.N exits 2 and changes nothing. CATAV_ROOT overrides the repository root.
set -euo pipefail
ROOT="${CATAV_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
NEW="${1:-}"
if ! printf '%s\n' "$NEW" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
  echo "usage: set-version.sh X.Y.Z (three numbers, got '$NEW')" >&2
  exit 2
fi

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# Writes every new file to $TMP first, so a failure leaves the repository as it was.
sed "s/^\( *CFBundleShortVersionString: *\)\"[^\"]*\"/\1\"$NEW\"/" "$ROOT/project.yml" >"$TMP/project.yml"
# The package's own version is the first top-level `version =` line.
awk -v v="$NEW" '!done && /^version *= *"/ { print "version = \"" v "\""; done = 1; next } { print }' \
  "$ROOT/rust/catav-desktop/Cargo.toml" >"$TMP/Cargo.toml"
awk -v v="$NEW" '
  prev == "name = \"catav-desktop\"" && /^version *= *"/ { print "version = \"" v "\""; prev = ""; next }
  { print; prev = $0 }' "$ROOT/rust/Cargo.lock" >"$TMP/Cargo.lock"

cat "$TMP/project.yml" >"$ROOT/project.yml"
cat "$TMP/Cargo.toml" >"$ROOT/rust/catav-desktop/Cargo.toml"
cat "$TMP/Cargo.lock" >"$ROOT/rust/Cargo.lock"
echo "Version set to $NEW."
