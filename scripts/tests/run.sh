#!/usr/bin/env bash
# run.sh: runs every scripts/tests/*.test.sh. A test file defines test_* functions (and may define
# setup/teardown-free helpers); each test runs in its own subshell, so one that fails or exits
# doesn't stop the rest. Prints "ok <name>" or "FAIL <name>" per test; exits 1 on any failure.
# Works on bash 3.2 (macOS) and 5 (Linux).
set -u
DIR=$(cd "$(dirname "$0")" && pwd)
failed=0
total=0
for file in "$DIR"/*.test.sh; do
  [ -e "$file" ] || continue
  names=$(bash -c 'source "$1" >/dev/null 2>&1; declare -F | sed -n "s/^declare -f \(test_.*\)$/\1/p"' _ "$file")
  for name in $names; do
    total=$((total + 1))
    log=$(mktemp)
    if (set -e; source "$file"; "$name") >"$log" 2>&1; then
      echo "ok   $(basename "$file" .test.sh): $name"
    else
      echo "FAIL $(basename "$file" .test.sh): $name"
      sed 's/^/     | /' "$log"
      failed=$((failed + 1))
    fi
    rm -f "$log"
  done
done
echo "$((total - failed)) of $total script tests passed"
[ "$failed" -eq 0 ]
