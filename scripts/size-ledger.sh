#!/usr/bin/env bash
# size-ledger.sh: records the Release Mac app's size.
#
# Appends two rows to the ledger: the whole Catav.app bundle (`du -sk` x 1024, so whole kilobytes
# counted in bytes) and its executable Contents/MacOS/Catav (its exact byte count). Each row carries
# the UTC date and the short git revision, with -dirty when the working tree has changes. Each
# sub-project appends its rows when it ends, so the ledger shows how the app's size moves.
#
# Only the Mac app is measured here. The desktop program (Windows and Linux; on macOS catav-desktop
# builds without its `app` feature) is sized by CI's scripts/check-sizes.sh.
#
#   scripts/size-ledger.sh                  builds with `make build CONFIG=Release`, then measures it
#   scripts/size-ledger.sh <path>/Catav.app measures that bundle
#
# Environment:
#   SIZE_LEDGER   the ledger file (scripts/baseline/size-ledger.tsv); the header is written first
#                 when the file is new or empty
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
LEDGER=${SIZE_LEDGER:-$ROOT/scripts/baseline/size-ledger.tsv}

if [ "$#" -ge 1 ]; then
  app=$1
else
  make -C "$ROOT" build CONFIG=Release >&2
  app=$ROOT/build/DerivedData/Build/Products/Release/Catav.app
fi

exe=$app/Contents/MacOS/Catav
if [ "$(basename "$app")" != "Catav.app" ] || [ ! -f "$exe" ]; then
  echo "size-ledger: $app is not a Catav.app with Contents/MacOS/Catav" >&2
  exit 2
fi

date=$(date -u +%Y-%m-%d)
rev=$(git -C "$ROOT" rev-parse --short HEAD)
if [ -n "$(git -C "$ROOT" status --porcelain)" ]; then rev=$rev-dirty; fi
bundle_bytes=$(( $(du -sk "$app" | cut -f1) * 1024 ))
exe_bytes=$(wc -c <"$exe" | tr -d ' ')

if [ ! -s "$LEDGER" ]; then
  mkdir -p "$(dirname "$LEDGER")"
  printf 'date\trev\tartifact\tbytes\n' >"$LEDGER"
fi
rows=$(printf '%s\t%s\t%s\t%s\n%s\t%s\t%s\t%s\n' \
  "$date" "$rev" "Catav.app" "$bundle_bytes" \
  "$date" "$rev" "Catav.app/Contents/MacOS/Catav" "$exe_bytes")
printf '%s\n' "$rows" >>"$LEDGER"
printf '%s\n' "$rows"
