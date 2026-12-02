#!/usr/bin/env bash
# make-dmg.sh APP OUT_DIR IDENTITY [KEYCHAIN]: packs a signed Catav.app into a compressed DMG (the
# app and an Applications shortcut, to drag it across), signs the image too, and writes its SHA-256.
set -euo pipefail
APP="$1"; OUT="$2"; IDENTITY="$3"; KEYCHAIN="${4:-}"
VERSION=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$APP/Contents/Info.plist")
codesign --verify --deep --strict "$APP"

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
ditto "$APP" "$STAGE/Catav.app"
ln -s /Applications "$STAGE/Applications"

DMG="$OUT/Catav-$VERSION.dmg"
rm -f "$DMG" "$DMG.sha256"
hdiutil create -quiet -volname "Catav" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
codesign --sign "$IDENTITY" ${KEYCHAIN:+--keychain "$KEYCHAIN"} "$DMG"
(cd "$OUT" && shasum -a 256 "$(basename "$DMG")" > "$(basename "$DMG").sha256")
echo "Wrote $DMG ($(du -h "$DMG" | cut -f1)) and its .sha256"
