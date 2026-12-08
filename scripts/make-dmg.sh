#!/usr/bin/env bash
# make-dmg.sh APP OUT_DIR: packs a signed Catav.app into a compressed DMG (the app and an
# Applications shortcut, to drag it across) and writes its SHA-256. The image itself stays unsigned:
# signed with a certificate macOS doesn't trust, it would be one more thing for Gatekeeper to refuse;
# the checksum covers its integrity, and the app inside carries the signature that matters.
# If scripts/release-certificate.txt (or $CERT_FILE) exists, the app must be signed by that
# certificate: every release by the same one, or people lose their keyboard permission.
set -euo pipefail
APP="$1"; OUT="$2"
VERSION=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$APP/Contents/Info.plist")
codesign --verify --deep --strict "$APP"
CERT_FILE="${CERT_FILE:-$(cd "$(dirname "$0")" && pwd)/release-certificate.txt}"
if [ -s "$CERT_FILE" ]; then
  want=$(tr -d '[:space:]' < "$CERT_FILE" | tr '[:upper:]' '[:lower:]')
  got=$(codesign -d -r- "$APP" 2>&1 | sed -n 's/.*certificate leaf = H"\([0-9a-fA-F]*\)".*/\1/p' | tr '[:upper:]' '[:lower:]')
  if [ "$want" != "$got" ]; then
    echo "The app is signed by certificate ${got:-none}, not the release certificate $want ($CERT_FILE)." >&2
    exit 1
  fi
else
  echo "warning: no $CERT_FILE yet; can't check the release certificate." >&2
fi

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
ditto "$APP" "$STAGE/Catav.app"
ln -s /Applications "$STAGE/Applications"
# The notices of everything the app is built from (the Rust crates, the fonts, the time zone table),
# beside the app in the image. Needs cargo (its metadata for the app's target) on the PATH.
python3 "$(cd "$(dirname "$0")" && pwd)/third-party-notices.py" --package catav-ffi --target aarch64-apple-darwin \
  -o "$STAGE/THIRD-PARTY-NOTICES.txt"

DMG="$OUT/Catav-$VERSION.dmg"
rm -f "$DMG" "$DMG.sha256"
hdiutil create -quiet -volname "Catav" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
(cd "$OUT" && shasum -a 256 "$(basename "$DMG")" > "$(basename "$DMG").sha256")
echo "Wrote $DMG ($(du -h "$DMG" | cut -f1)) and its .sha256"
