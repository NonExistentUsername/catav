#!/usr/bin/env bash
# Prints the Xcode to build releases with: the newest released (not beta or RC) Xcode of the major
# version Catav is developed with, from APPS_DIR (default /Applications). Fails clearly if none.
set -euo pipefail
APPS="${APPS_DIR:-/Applications}"
MAJOR="${XCODE_MAJOR:-27}"
pick=$(ls -1 "$APPS" 2>/dev/null | grep -E "^Xcode_${MAJOR}(\.[0-9]+)*\.app$" | sort -V | tail -1 || true)
# Images built around one Xcode (GitHub's `xcode-27`) may only have a plain Xcode.app: take it if it's that major.
if [ -z "$pick" ] && [ -f "$APPS/Xcode.app/Contents/Info.plist" ]; then
  version=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$APPS/Xcode.app/Contents/Info.plist" 2>/dev/null || true)
  case "$version" in "$MAJOR".*|"$MAJOR") pick="Xcode.app" ;; esac
fi
if [ -z "$pick" ]; then
  echo "No released Xcode $MAJOR in $APPS (found: $(ls -1 "$APPS" 2>/dev/null | grep '^Xcode' | tr '\n' ' '))." >&2
  exit 1
fi
echo "$APPS/$pick"
