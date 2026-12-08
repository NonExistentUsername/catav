#!/usr/bin/env bash
# package-linux.sh <binary> <version> <arch> <out-dir>: writes <out-dir>/catav-<version>-linux-<arch>.tar.gz,
# whose single top folder catav-desktop/ holds the binary, the udev rule, the desktop entry, the
# icons (hicolor/<N>x<N>/apps/catav.png, N = 16 32 64 128 256 512, from the Mac's app icon set),
# and the license, the font's license and THIRD-PARTY-NOTICES.txt. The notices are generated apart
# (scripts/third-party-notices.py): from $CATAV_NOTICES, else <repo>/dist/THIRD-PARTY-NOTICES.txt.
# The .deb (and the packages after it) install the same files from the same places.
# Runs on macOS (bash 3.2) and Linux.
set -euo pipefail
[ $# -eq 4 ] || { echo "usage: $0 <binary> <version> <arch> <out-dir>" >&2; exit 2; }
BINARY=$1
VERSION=$2
ARCH=$3
OUT=$4
ROOT=$(cd "$(dirname "$0")/.." && pwd)
NOTICES=${CATAV_NOTICES:-$ROOT/dist/THIRD-PARTY-NOTICES.txt}
ICONS=$ROOT/Catav/Resources/Assets.xcassets/AppIcon.appiconset

[ -f "$BINARY" ] || { echo "package-linux.sh: no binary at $BINARY" >&2; exit 1; }
[ -f "$NOTICES" ] || { echo "package-linux.sh: no notices at $NOTICES (scripts/third-party-notices.py writes them)" >&2; exit 1; }

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
DIR=$STAGE/catav-desktop
mkdir -p "$DIR" "$OUT"

install -m 755 "$BINARY" "$DIR/catav-desktop"
install -m 644 "$ROOT/packaging/linux/70-catav-input.rules" "$DIR/70-catav-input.rules"
install -m 644 "$ROOT/packaging/linux/catav.desktop" "$DIR/catav.desktop"
install -m 644 "$ROOT/LICENSE" "$DIR/LICENSE.txt"
install -m 644 "$ROOT/rust/catav-draw/assets/fonts/OFL.txt" "$DIR/OFL-NotoSans.txt"
install -m 644 "$NOTICES" "$DIR/THIRD-PARTY-NOTICES.txt"

# size:source file. 64 px is the 32 pt icon at 2x.
for pair in 16:icon_16x16 32:icon_32x32 64:icon_32x32@2x 128:icon_128x128 256:icon_256x256 512:icon_512x512; do
  n=${pair%%:*}
  src=$ICONS/${pair#*:}.png
  [ -f "$src" ] || { echo "package-linux.sh: no icon $src" >&2; exit 1; }
  mkdir -p "$DIR/icons/hicolor/${n}x${n}/apps"
  install -m 644 "$src" "$DIR/icons/hicolor/${n}x${n}/apps/catav.png"
done

TARBALL=$OUT/catav-$VERSION-linux-$ARCH.tar.gz
tar -C "$STAGE" -czf "$TARBALL" catav-desktop
echo "$TARBALL"
