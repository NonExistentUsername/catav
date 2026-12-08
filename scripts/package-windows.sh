#!/usr/bin/env bash
# package-windows.sh <exe> <version> <out-dir>: writes two files to <out-dir>:
#   Catav-<version>-windows-x86_64.zip  one top folder catav-desktop/ holding the exe, LICENSE.txt,
#                                       OFL-NotoSans.txt and THIRD-PARTY-NOTICES.txt;
#   Catav-<version>-windows-x86_64.msi  packaging/windows/catav.wxs built with WiX (`wix build`, in a
#                                       folder holding the same files, the icon and the .wxs).
# The notices are generated apart (scripts/third-party-notices.py): from $CATAV_NOTICES, else
# <repo>/dist/THIRD-PARTY-NOTICES.txt. WiX is `wix` (CI installs 5.0.2), or $CATAV_WIX. Python (the
# zip) is python3, else python (on Windows python3 can be the Store's stub). Runs in CI's Git Bash on
# Windows; its tests run it on macOS (bash 3.2) and Linux with a stand-in for wix.
set -euo pipefail
[ $# -eq 3 ] || { echo "usage: $0 <exe> <version> <out-dir>" >&2; exit 2; }
EXE=$1
VERSION=$2
OUT=$3
ROOT=$(cd "$(dirname "$0")/.." && pwd)
NOTICES=${CATAV_NOTICES:-$ROOT/dist/THIRD-PARTY-NOTICES.txt}
WIX=${CATAV_WIX:-wix}

[ -f "$EXE" ] || { echo "package-windows.sh: no exe at $EXE" >&2; exit 1; }
[ -f "$NOTICES" ] || { echo "package-windows.sh: no notices at $NOTICES (scripts/third-party-notices.py writes them)" >&2; exit 1; }
# An MSI's ProductVersion is three numbers (the fourth would be ignored by upgrades).
[[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "package-windows.sh: the version must be X.Y.Z, not '$VERSION'" >&2; exit 1; }
PY=python3
"$PY" -c '' 2>/dev/null || PY=python

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
DIR=$STAGE/catav-desktop
mkdir -p "$DIR" "$OUT"
cp "$EXE" "$DIR/catav-desktop.exe"
cp "$ROOT/LICENSE" "$DIR/LICENSE.txt"
cp "$ROOT/rust/catav-draw/assets/fonts/OFL.txt" "$DIR/OFL-NotoSans.txt"
cp "$NOTICES" "$DIR/THIRD-PARTY-NOTICES.txt"

NAME=Catav-$VERSION-windows-x86_64
"$PY" -I - "$OUT/$NAME.zip" "$STAGE" <<'EOF'
import os, sys, zipfile
out, stage = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for name in sorted(os.listdir(os.path.join(stage, "catav-desktop"))):
        z.write(os.path.join(stage, "catav-desktop", name), "catav-desktop/" + name)
EOF

# WiX finds each Source (relative) in the working directory, so it builds from inside the folder,
# with relative paths only (no path conversion between Git Bash and Windows programs).
cp "$ROOT/packaging/windows/catav.wxs" "$ROOT/packaging/windows/catav.ico" "$DIR/"
(cd "$DIR" && "$WIX" build -arch x64 -d "Version=$VERSION" -o catav.msi catav.wxs)
[ -f "$DIR/catav.msi" ] || { echo "package-windows.sh: wix wrote no catav.msi" >&2; exit 1; }
mv "$DIR/catav.msi" "$OUT/$NAME.msi"

echo "$OUT/$NAME.zip"
echo "$OUT/$NAME.msi"
