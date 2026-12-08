#!/usr/bin/env bash
# check-glibc.sh <binary> <max>: fails (exit 1) if the binary needs a glibc symbol version newer
# than <max> (e.g. 2.35), naming the newest one. Linux only (binutils' objdump).
set -euo pipefail
[ $# -eq 2 ] || { echo "usage: $0 <binary> <max>" >&2; exit 2; }
BINARY=$1
MAX=$2
[ -f "$BINARY" ] || { echo "check-glibc.sh: no file $BINARY" >&2; exit 2; }

# The versions of every GLIBC_x.y[.z] the dynamic symbol table asks for (GLIBC_PRIVATE is not one).
NEWEST=$(objdump -T "$BINARY" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -uV | tail -1 || true)
if [ -z "$NEWEST" ]; then
  echo "check-glibc.sh: $BINARY asks for no glibc symbol version"
  exit 0
fi
# Newer than MAX: the largest of the two, by version order, is not MAX.
if [ "$(printf '%s\n%s\n' "$MAX" "$NEWEST" | sort -V | tail -1)" != "$MAX" ]; then
  echo "FAIL: $BINARY needs GLIBC_$NEWEST, newer than GLIBC_$MAX" >&2
  exit 1
fi
echo "ok: the newest glibc symbol version is GLIBC_$NEWEST (limit GLIBC_$MAX)"
