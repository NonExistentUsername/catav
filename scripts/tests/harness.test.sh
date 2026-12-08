# Tests for scripts/tests/run.sh itself (sourced by run.sh): fixture test files in a temp dir are
# run through it, and its verdict is what counts.
RUNNER=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/run.sh

# Runs run.sh on a dir holding one fixture file whose text is $1; sets RC and OUT.
run_fixture() {
  FIX=$(mktemp -d)
  printf '%s\n' "$1" >"$FIX/x.test.sh"
  RC=0
  OUT=$("$RUNNER" "$FIX" 2>&1) || RC=$?
}

test_a_failing_middle_command_fails_the_test() {
  run_fixture 'test_a() { false; true; }'
  [ "$RC" -eq 1 ] || { echo "exit $RC: $OUT"; return 1; }
  echo "$OUT" | grep -q 'FAIL x: test_a' || { echo "$OUT"; return 1; }
}

test_a_passing_test_passes() {
  run_fixture 'test_a() { true; }'
  [ "$RC" -eq 0 ] || { echo "exit $RC: $OUT"; return 1; }
}

test_a_file_with_a_syntax_error_fails_the_run() {
  run_fixture 'test_a() { true; }
if then fi'
  [ "$RC" -ne 0 ] || { echo "passed: $OUT"; return 1; }
  echo "$OUT" | grep -q 'does not load' || { echo "$OUT"; return 1; }
}

test_a_file_with_no_tests_fails_the_run() {
  run_fixture 'helper() { true; }'
  [ "$RC" -ne 0 ] || { echo "passed: $OUT"; return 1; }
}
