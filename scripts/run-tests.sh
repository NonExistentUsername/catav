#!/bin/bash
# `make test`'s runner: each unit-test bundle `build-for-testing` made (Debug), run with
# `xcrun xctest` (which, unlike `xcodebuild test`, needs no Developer Mode), the output of all of
# them in build/test.log. Exits 1 when any bundle fails.
#
#   make test                                     # every bundle, every test
#   make test FILTER=LayerExecutorTests           # that suite, in whichever bundle has it
#
# FILTER is a comma-separated list, each item one of:
#   <Bundle>                    that bundle whole (CatKitTests, MacShellTests);
#   <Bundle>.<Suite>[/<test>]   a suite or test in that bundle only;
#   <Suite>[/<test>]            a suite or test in every bundle (Swift Testing matches a filter
#                               only as <Module>.<Suite>, so the bundle's name is put in front).
# A bundle none of the items can be in is skipped, and one with no matching test runs nothing:
# neither fails the run.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2

BUNDLES=(CatKitTests MacShellTests)
PRODUCTS=build/DerivedData/Build/Products/Debug
LOG=build/test.log
FILTER="${FILTER:-}"

: > "$LOG"
status=0
for bundle in "${BUNDLES[@]}"; do
  args=()
  if [ -n "$FILTER" ]; then
    whole=0 items=()
    IFS=',' read -ra wanted <<< "$FILTER"
    for item in "${wanted[@]}"; do
      [ -n "$item" ] || continue
      if [ "$item" = "$bundle" ]; then whole=1; continue; fi
      if [[ "$item" == "$bundle".* ]]; then items+=("$item"); continue; fi
      elsewhere=0
      for other in "${BUNDLES[@]}"; do
        if [ "$item" = "$other" ] || [[ "$item" == "$other".* ]]; then elsewhere=1; fi
      done
      [ "$elsewhere" -eq 1 ] || items+=("$bundle.$item")
    done
    if [ "$whole" -eq 0 ]; then
      [ "${#items[@]}" -gt 0 ] || continue
      args=(-XCTest "$(IFS=,; echo "${items[*]}")")
    fi
  fi
  echo "=== $bundle" >> "$LOG"
  xcrun xctest ${args[@]+"${args[@]}"} "$PRODUCTS/$bundle.xctest" >> "$LOG" 2>&1 || status=1
done

grep -E "^=== |✘|recorded an issue|Test run with|error:" "$LOG" | tail -60
if [ "$status" -eq 0 ]; then echo "** TEST SUCCEEDED **"; else echo "** TEST FAILED **"; fi
exit "$status"
