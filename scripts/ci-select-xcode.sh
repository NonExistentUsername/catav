#!/usr/bin/env bash
# Prints the Xcode to build releases with: the newest released (not beta or RC) Xcode of the major
# version Catav is developed with, from APPS_DIR (default /Applications). Fails clearly if none.
set -euo pipefail
APPS="${APPS_DIR:-/Applications}"
MAJOR="${XCODE_MAJOR:-27}"
pick=$(ls -1 "$APPS" 2>/dev/null | grep -E "^Xcode_${MAJOR}(\.[0-9]+)*\.app$" | sort -V | tail -1 || true)
if [ -z "$pick" ]; then
  echo "No released Xcode $MAJOR in $APPS (found: $(ls -1 "$APPS" 2>/dev/null | grep '^Xcode' | tr '\n' ' '))." >&2
  exit 1
fi
echo "$APPS/$pick"
