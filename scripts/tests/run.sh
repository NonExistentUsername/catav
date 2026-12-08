#!/usr/bin/env bash
# run.sh: runs every scripts/tests/*.test.sh. A test file defines test_* functions (and may define
# setup/teardown-free helpers); each test runs in its own subshell, so one that fails or exits
# doesn't stop the rest. Prints "ok <name>" or "FAIL <name>" per test; exits 1 on any failure.
# Works on bash 3.2 (macOS) and 5 (Linux).
set -u
DIR=${1:-$(cd "$(dirname "$0")" && pwd)}
failed=0
total=0
for file in "$DIR"/*.test.sh; do
  [ -e "$file" ] || continue
  base=$(basename "$file" .test.sh)
  # The names, from a shell that loads the file; a file that doesn't load, or defines no test_*
  # function, fails the run (it would otherwise pass by running nothing).
  rc=0
  names=$(bash -c 'source "$1" >/dev/null || exit 3; declare -F | sed -n "s/^declare -f \(test_.*\)$/\1/p"' _ "$file" 2>&1) || rc=$?
  if [ "$rc" -ne 0 ]; then
    echo "FAIL $base: the file does not load"
    printf '%s\n' "$names" | sed 's/^/     | /'
    total=$((total + 1))
    failed=$((failed + 1))
    continue
  fi
  if [ -z "$names" ]; then
    echo "FAIL $base: the file defines no test_* function"
    total=$((total + 1))
    failed=$((failed + 1))
    continue
  fi
  for name in $names; do
    total=$((total + 1))
    log=$(mktemp)
    # The subshell stands alone, not in an if/&&/||: bash ignores set -e there, even in a subshell, and then only a
    # test's last command would count.
    (
      set -e
      source "$file"
      "$name"
    ) >"$log" 2>&1
    rc=$?
    if [ "$rc" -eq 0 ]; then
      echo "ok   $base: $name"
    else
      echo "FAIL $base: $name"
      sed 's/^/     | /' "$log"
      failed=$((failed + 1))
    fi
    rm -f "$log"
  done
done
echo "$((total - failed)) of $total script tests passed"
[ "$failed" -eq 0 ]
