#!/usr/bin/env bash
# One-time, for the maintainer: creates the self-signed code-signing identity "Catav Release" that
# signs every published Catav (so macOS keeps a person's Input Monitoring permission across
# updates), and exports it for GitHub Actions. Nothing is written into the repository.
#
#   KEYCHAIN   where the identity goes (default: your login keychain)
#   OUT_DIR    where the .p12 backup and the secret values go (default: ~/Catav-Release-Signing)
#   CERT_FILE  where the certificate's fingerprint is written (default: scripts/release-certificate.txt,
#              to commit: `make dmg` refuses to build a release signed with any other certificate)
#
# Back up OUT_DIR/Catav-Release.p12 and its password somewhere safe. If they're lost, the next
# release must be signed with a new identity and everyone has to allow keyboard access again.
set -euo pipefail
NAME="Catav Release"
KEYCHAIN="${KEYCHAIN:-$HOME/Library/Keychains/login.keychain-db}"
OUT_DIR="${OUT_DIR:-$HOME/Catav-Release-Signing}"
CERT_FILE="${CERT_FILE:-$(cd "$(dirname "$0")" && pwd)/release-certificate.txt}"

# Never a second key: releases must all be signed by the same certificate.
if security find-certificate -c "$NAME" "$KEYCHAIN" >/dev/null 2>&1; then
  echo "A \"$NAME\" identity is already in $KEYCHAIN: keep using it (its backup is the .p12 you saved)." >&2
  echo "To start over on purpose, delete it from the keychain first — every user will have to allow keyboard access again." >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
chmod 700 "$OUT_DIR"
P12="$OUT_DIR/Catav-Release.p12"
if [ -e "$P12" ]; then
  echo "$P12 already exists: the release identity was made before. Keep using it." >&2
  exit 1
fi

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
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
PASS=$(/usr/bin/openssl rand -hex 16)
# -legacy where available, so Apple's `security import` can read it.
LEGACY=$(/usr/bin/openssl pkcs12 -help 2>&1 | grep -q -- '-legacy' && echo -legacy || true)
/usr/bin/openssl pkcs12 -export $LEGACY -inkey "$TMP/key.pem" -in "$TMP/cert.pem" \
  -name "$NAME" -out "$P12" -passout "pass:$PASS" 2>/dev/null
chmod 600 "$P12"
security import "$P12" -k "$KEYCHAIN" -P "$PASS" -T /usr/bin/codesign >/dev/null
base64 -i "$P12" > "$OUT_DIR/RELEASE_P12_BASE64.txt"
chmod 600 "$OUT_DIR/RELEASE_P12_BASE64.txt"
# The certificate's SHA-1, as code signatures name it (`certificate leaf = H"…"`): public, to commit.
/usr/bin/openssl x509 -in "$TMP/cert.pem" -outform DER | shasum -a 1 | cut -d' ' -f1 > "$CERT_FILE"

cat <<MSG
Made the signing identity "$NAME" (10 years) in $KEYCHAIN.

Back these up somewhere safe (a password manager), and never commit them:
  $P12
  password: $PASS

For GitHub › Settings › Secrets and variables › Actions, add:
  RELEASE_P12_BASE64   = the contents of $OUT_DIR/RELEASE_P12_BASE64.txt
  RELEASE_P12_PASSWORD = $PASS

Commit $CERT_FILE (the certificate's public fingerprint): \`make dmg\` checks every
release against it.

Lose them, and the next release needs a new identity: everyone allows keyboard access again.
MSG
