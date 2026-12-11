#!/bin/bash
# Records the Mac's seven answer tests as call logs: every C call the Mac shell makes into the core
# (CoreQuery, RustStats) during those tests, with its arguments and result, one JSON object per line.
# The Rust side replays the logs against the core and checks it gives the same answers.
#
# The tests: SettingsBridgeTests.bedtimeAndSensesAgree, StatsPlacementTests (placement, full screen,
# speeds, days), KeyboardTablesTests (keyboard, US labels). Each runs alone in its own `xcrun xctest`
# process, so each log starts from a fresh process (book ordinals start at 0, caches are cold). The
# Debug test bundle writes the log when CATAV_CALL_LOG names a directory; CATAV_CALL_LOG_TEST names
# the file.
#
# Each log is raw-deflated (no zlib header, as the golden traces are) into
#   $ANSWERS_OUT/<name>.calls.zlib     (default: rust/catav-ffi/tests/fixtures/answers)
#
# The logs hold no typed text: a key's characters are written as their kind only
# ("none", "control", "function" or "text").
#
#   scripts/baseline/mac/record-answers.sh
#   ANSWERS_OUT=$(mktemp -d) scripts/baseline/mac/record-answers.sh
set -euo pipefail
cd "$(dirname "$0")/../../.."

OUT="${ANSWERS_OUT:-rust/catav-ffi/tests/fixtures/answers}"
BUNDLE=build/DerivedData/Build/Products/Debug/MacShellTests.xctest
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$OUT"

make test FILTER=CallLogTests

ROWS='bedtime_senses SettingsBridgeTests/bedtimeAndSensesAgree()
placement StatsPlacementTests/placementMatchesTheRecordedPlacements()
full_screen StatsPlacementTests/fullScreenMatchesTheRecordedAnswers()
wpm StatsPlacementTests/wpmMatchesTheRecordedSpeeds()
days StatsPlacementTests/recordingMatchesTheRecordedDays()
keyboard KeyboardTablesTests/keysMatchTheRecordedKeyboard(layout:)
us_labels KeyboardTablesTests/usLabelsMatchTheRecordedLabels()'

echo "$ROWS" | while read -r stem id; do
  rm -f "$TMP/$stem.json"
  rc=0
  CATAV_CALL_LOG="$TMP" CATAV_CALL_LOG_TEST="$stem" \
    xcrun xctest -XCTest "MacShellTests.$id" "$BUNDLE" >"$TMP/$stem.log" 2>&1 || rc=$?
  if [ "$rc" -ne 0 ] || ! grep -q '✔ Test run with 1 test in 1 suite passed' "$TMP/$stem.log" \
     || [ ! -s "$TMP/$stem.json" ]; then
    echo "$stem: the test did not run once and pass, or wrote no log" >&2
    tail -n 40 "$TMP/$stem.log" >&2
    exit 1
  fi
  python3 -I -c 'import sys, zlib; c = zlib.compressobj(9, zlib.DEFLATED, -15); open(sys.argv[2], "wb").write(c.compress(open(sys.argv[1], "rb").read()) + c.flush())' \
    "$TMP/$stem.json" "$OUT/$stem.calls.zlib"
  echo "$stem: $(wc -l < "$TMP/$stem.json" | tr -d ' ') calls"
done
