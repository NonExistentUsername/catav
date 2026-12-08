#!/usr/bin/env bash
# aur-files.sh <version> <tarball> <repository> <out-dir>: fills packaging/aur/PKGBUILD.in
# (@VERSION@, @SHA256@ of the tarball, @REPOSITORY@ as owner/name) into <out-dir>/PKGBUILD. Where
# makepkg exists (Arch), also writes <out-dir>/.SRCINFO (makepkg refuses root, so a build user
# makes it) and catav-bin-<version>-aur.tar.gz: catav-bin/PKGBUILD and catav-bin/.SRCINFO, the
# layout the AUR takes.
set -euo pipefail
[ $# -eq 4 ] || { echo "usage: $0 <version> <tarball> <repository> <out-dir>" >&2; exit 2; }
VERSION=$1
TARBALL=$2
REPOSITORY=$3
OUT=$4
HERE=$(cd "$(dirname "$0")" && pwd)
[ -f "$TARBALL" ] || { echo "aur-files.sh: $TARBALL is not a file" >&2; exit 2; }
case "$REPOSITORY" in
  */*) ;;
  *) echo "aur-files.sh: the repository must be owner/name, not '$REPOSITORY'" >&2; exit 2 ;;
esac

if command -v sha256sum >/dev/null 2>&1; then
  SHA=$(sha256sum "$TARBALL" | cut -d' ' -f1)
else
  SHA=$(shasum -a 256 "$TARBALL" | cut -d' ' -f1)
fi

mkdir -p "$OUT"
sed -e "s|@VERSION@|$VERSION|g" -e "s|@SHA256@|$SHA|g" -e "s|@REPOSITORY@|$REPOSITORY|g" \
  "$HERE/../packaging/aur/PKGBUILD.in" >"$OUT/PKGBUILD"
if grep -q '@[A-Z0-9_]*@' "$OUT/PKGBUILD"; then
  echo "aur-files.sh: a placeholder is left in $OUT/PKGBUILD" >&2
  exit 1
fi

command -v makepkg >/dev/null 2>&1 || { echo "no makepkg here: wrote only $OUT/PKGBUILD"; exit 0; }

# makepkg --printsrcinfo as a non-root user, in a directory that user can read.
TMP=$(mktemp -d)
chmod 755 "$TMP"
cp "$OUT/PKGBUILD" "$TMP/PKGBUILD"
chmod 644 "$TMP/PKGBUILD"
if [ "$(id -u)" -eq 0 ]; then
  id catav-build >/dev/null 2>&1 || useradd -m catav-build
  chown catav-build "$TMP"
  su catav-build -s /bin/bash -c 'cd "$1" && makepkg --printsrcinfo' _ "$TMP" >"$OUT/.SRCINFO"
else
  (cd "$TMP" && makepkg --printsrcinfo) >"$OUT/.SRCINFO"
fi
rm -rf "$TMP"

STAGE=$(mktemp -d)
mkdir "$STAGE/catav-bin"
cp "$OUT/PKGBUILD" "$OUT/.SRCINFO" "$STAGE/catav-bin/"
ABS_OUT=$(cd "$OUT" && pwd)
tar -czf "$ABS_OUT/catav-bin-$VERSION-aur.tar.gz" -C "$STAGE" catav-bin
rm -rf "$STAGE"
echo "wrote $OUT/PKGBUILD, $OUT/.SRCINFO and catav-bin-$VERSION-aur.tar.gz"
