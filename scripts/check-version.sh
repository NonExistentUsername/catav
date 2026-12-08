#!/usr/bin/env bash
# check-version.sh [vX.Y.Z]: one version for every platform. Fails unless project.yml's
# CFBundleShortVersionString, rust/catav-desktop/Cargo.toml's version and rust/Cargo.lock's
# catav-desktop entry agree (naming the file that doesn't), and, given a tag, that the tag is "v"
# plus that version. Prints the version alone on stdout. CATAV_ROOT overrides the repository root.
set -euo pipefail
ROOT="${CATAV_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"

APP=$(sed -n 's/^ *CFBundleShortVersionString: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$ROOT/project.yml" | head -1)
DESKTOP=$(sed -n 's/^version *= *"\([^"]*\)".*$/\1/p' "$ROOT/rust/catav-desktop/Cargo.toml" | head -1)
LOCK=$(awk '$0 == "name = \"catav-desktop\"" { getline; if ($1 == "version") { gsub(/"/, "", $3); print $3 } exit }' "$ROOT/rust/Cargo.lock")

bad=0
for pair in "project.yml:$APP" "rust/catav-desktop/Cargo.toml:$DESKTOP" "rust/Cargo.lock:$LOCK"; do
  file=${pair%%:*}
  found=${pair#*:}
  if [ -z "$found" ]; then
    echo "No version found in $file." >&2
    bad=1
  elif [ "$found" != "$APP" ]; then
    echo "$file says $found, but project.yml says $APP. Run scripts/set-version.sh." >&2
    bad=1
  fi
done
[ "$bad" -eq 0 ] || exit 1

if [ $# -ge 1 ] && [ "$1" != "v$APP" ]; then
  echo "Tag $1 doesn't match the version $APP. Bump one of them." >&2
  exit 1
fi
echo "$APP"
