#!/usr/bin/env bash
# check-sizes.sh PATH...: checks each path against the size budget its name matches; exits 1 if any
# is over, or has no budget. A file is measured by its bytes; Catav.app by the sum of its files' bytes
# (symlinks not followed or counted: the same as `find -type f`).
set -u

# Bytes. The Linux binary's and the packages' budgets are the plan's Global Constraints.
LINUX_BIN_MAX=10485760     # 10 MiB
WINDOWS_BIN_MAX=8388608    # 8 MiB
PACKAGE_MAX=6291456        # 6 MiB: each .deb, .rpm, .tar.gz, .msi and .zip
# v1.0.0's Catav.app: 5,484,428 bytes (30 files; measured 2026-12-08 from the published
# Catav-1.0.0.dmg) + 3,145,728 (3 MiB).
MAC_APP_MAX=8630156

# python3 can be the Store's stub on Windows: python.
PY=python3; python3 -c '' 2>/dev/null || PY=python

size_of() {
  if [ -d "$1" ]; then
    "$PY" -I -c '
import os, stat, sys
total = 0
for root, dirs, files in os.walk(sys.argv[1]):
    for f in files:
        st = os.lstat(os.path.join(root, f))
        if stat.S_ISREG(st.st_mode):
            total += st.st_size
print(total)' "$1"
  else
    wc -c < "$1" | tr -d ' '
  fi
}

failed=0
[ "$#" -gt 0 ] || { echo "usage: check-sizes.sh PATH..." >&2; exit 2; }
for p in "$@"; do
  name=$(basename "$p")
  case "$name" in
    Catav.app) max=$MAC_APP_MAX ;;
    catav-desktop) max=$LINUX_BIN_MAX ;;
    catav-desktop.exe) max=$WINDOWS_BIN_MAX ;;
    *.deb | *.rpm | *.tar.gz | *.msi | *.zip) max=$PACKAGE_MAX ;;
    *) echo "FAIL $p: no size budget for this name" >&2; failed=1; continue ;;
  esac
  [ -e "$p" ] || { echo "FAIL $p: not found" >&2; failed=1; continue; }
  size=$(size_of "$p") || size=
  case "$size" in
    "" | *[!0-9]*) echo "FAIL $p: could not measure its size (got '$size')" >&2; failed=1; continue ;;
  esac
  if [ "$size" -gt "$max" ]; then
    echo "FAIL $p: $size bytes, over its budget of $max" >&2
    failed=1
  else
    echo "ok   $p: $size bytes (budget $max)"
  fi
done
exit "$failed"
