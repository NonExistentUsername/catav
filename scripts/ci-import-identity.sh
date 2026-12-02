#!/usr/bin/env bash
# For CI: puts the release signing identity (from the RELEASE_P12_BASE64 and RELEASE_P12_PASSWORD
# secrets) into a temporary keychain that codesign can use without a prompt, and tells later steps
# where it is (RELEASE_KEYCHAIN in $GITHUB_ENV, else printed).
set -euo pipefail
: "${RELEASE_P12_BASE64:?missing secret RELEASE_P12_BASE64}" "${RELEASE_P12_PASSWORD:?missing secret RELEASE_P12_PASSWORD}"
# Secrets set from a file or a pipe often end with a line break: drop whitespace (the password is
# hex, and base64 ignores it), or the import fails with "MAC verification failed".
RELEASE_P12_PASSWORD=$(printf '%s' "$RELEASE_P12_PASSWORD" | tr -d '[:space:]')
RELEASE_P12_BASE64=$(printf '%s' "$RELEASE_P12_BASE64" | tr -d '[:space:]')
DIR="${RUNNER_TEMP:-${TMPDIR:-/tmp}}"
KEYCHAIN="$DIR/release.keychain-db"
KEYCHAIN_PASS=$(/usr/bin/openssl rand -hex 16)
P12="$DIR/release.p12"
trap 'rm -f "$P12"' EXIT
printf '%s' "$RELEASE_P12_BASE64" | base64 --decode > "$P12"

security create-keychain -p "$KEYCHAIN_PASS" "$KEYCHAIN"
security set-keychain-settings "$KEYCHAIN"   # no auto-lock
security unlock-keychain -p "$KEYCHAIN_PASS" "$KEYCHAIN"
security import "$P12" -k "$KEYCHAIN" -P "$RELEASE_P12_PASSWORD" -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$KEYCHAIN_PASS" "$KEYCHAIN" >/dev/null
# Xcode looks signing identities up in the search list.
existing=()
while IFS= read -r k; do existing+=("$k"); done < <(security list-keychains -d user | sed 's/^ *"//; s/"$//')
security list-keychains -d user -s "$KEYCHAIN" "${existing[@]}"
security find-identity -p codesigning "$KEYCHAIN" | grep -q "Catav Release" || { echo "No 'Catav Release' identity in the secret." >&2; exit 1; }

if [ -n "${GITHUB_ENV:-}" ]; then echo "RELEASE_KEYCHAIN=$KEYCHAIN" >> "$GITHUB_ENV"; else echo "RELEASE_KEYCHAIN=$KEYCHAIN"; fi
