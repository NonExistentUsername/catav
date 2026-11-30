#!/usr/bin/env bash
# One-time: create a self-signed code-signing identity "Catav Local Signing" in the
# login keychain so local builds keep a stable signature (macOS ties the Input
# Monitoring permission to it). Idempotent.
set -euo pipefail
NAME="Catav Local Signing"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

if security find-certificate -c "$NAME" "$KEYCHAIN" >/dev/null 2>&1; then
  echo "Identity '$NAME' already exists."
  security find-certificate -c "$NAME" -Z "$KEYCHAIN" | awk '/SHA-1/{print "SHA-1:", $3}'
else

TMP=$(mktemp -d)
cat > "$TMP/cert.cnf" <<CNF
[ req ]
distinguished_name = dn
x509_extensions = ext
prompt = no
[ dn ]
CN = $NAME
[ ext ]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
CNF
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
  -keyout "$TMP/key.pem" -out "$TMP/cert.pem" -config "$TMP/cert.cnf" 2>/dev/null
PASS="catav-$(date +%s)"
/usr/bin/openssl pkcs12 -export -inkey "$TMP/key.pem" -in "$TMP/cert.pem" \
  -name "$NAME" -out "$TMP/id.p12" -passout "pass:$PASS" 2>/dev/null
security import "$TMP/id.p12" -k "$KEYCHAIN" -P "$PASS" -T /usr/bin/codesign >/dev/null
echo "Created identity '$NAME'."
security find-certificate -c "$NAME" -Z "$KEYCHAIN" | awk '/SHA-1/{print "SHA-1:", $3}'
fi

# Prove codesign can use the key (macOS may show a one-time "Always Allow" keychain prompt).
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PROBE=$(mktemp -d)/probe
cp /usr/bin/true "$PROBE"
if codesign --force --sign "$NAME" "$PROBE" 2>/dev/null; then
  echo "$NAME" > "$ROOT/.catav-signing"
  echo "codesign can use '$NAME' — builds will be signed with it."
else
  rm -f "$ROOT/.catav-signing"
  echo "codesign could not use '$NAME' — builds stay ad-hoc."
fi
