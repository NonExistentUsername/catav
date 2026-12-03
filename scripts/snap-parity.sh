#!/bin/bash
# Phase 2's parity check: renders catsnap's scenes with the Swift catsnap (Debug, unmodified) and
# with the Rust catav-snap into build/parity/{swift,rust}/<size>/, then `catav-snap compare`
# holds every Rust frame to its Swift frame with the parity metric (text excluded).
#
#   make snap-parity                                   # every scene at 140 and 240 pt
#   make snap-parity ONLY='idle,preview-sleep*' SIZES=140
#   make snap-parity THEMES=gallery                    # plus idle in each of the 14 gallery looks
#
# ONLY   comma-separated globs over the scene names, as `--list` prints them (`action:wave`) or as
#        their files are named (`action-wave`). Default: every scene.
# SIZES  view widths in points. Default: "140 240".
# THEMES `gallery` also renders `idle` under each of catsnap's gallery looks (`catav-snap
#        --list-gallery`, Scenarios.galleryThemes()), into <size>/gallery/<theme>/.
# JOBS   scenes rendered at once. Default: the CPU count.
#
# Frames that miss the metric get a Swift | Rust | difference sheet (and a zoom on the worst
# block) in build/parity/diff/<size>/; each size's full listing is build/parity/compare-<size>.txt.
# The frames on rust/catav-snap/tests/known_deviations.txt pass as KNOWN while they stay within
# their ceilings. The failures of frames without props are printed; those of frames showing props
# (their FAIL lines end in `props: …`) are counted. The summary gives every frame, then the
# prop-free frames and those with props apart, then the known deviations. Exits 1 when any frame
# fails or a side fails to render a scene, 2 on bad arguments.
#
# The steps are scripts/parity-lib.sh's, shared with scripts/ca-parity.sh.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2

TOOL=snap-parity
OUT=build/parity
KNOWN=rust/catav-snap/tests/known_deviations.txt
# shellcheck source=scripts/parity-lib.sh
. scripts/parity-lib.sh

parity_check_args
mkdir -p "$OUT"
t0=$SECONDS
echo "$TOOL: building Swift catsnap (Debug)"
parity_build_xcode catsnap -- "$CATSNAP"
t1=$SECONDS
echo "$TOOL: building catav-snap (release)"
parity_build_rust
t2=$SECONDS

parity_select
parity_clear swift rust
scenes=$(parity_jobs swift | wc -l | tr -d ' ')
echo "$TOOL: rendering $scenes scene runs per side ($JOBS at once)"
parity_render swift
t3=$SECONDS
parity_render rust
t4=$SECONDS

status=0
[ -s "$OUT/render-failures" ] && status=1
parity_compare rust --known "$KNOWN"
t5=$SECONDS

echo "$TOOL:$summary"
if [ -s "$OUT/render-failures" ]; then
  echo "  render failures: $(wc -l <"$OUT/render-failures" | tr -d ' ') (see $OUT/render-failures)"
fi
echo "  time: Swift build $((t1 - t0)) s, Rust build $((t2 - t1)) s, Swift renders $((t3 - t2)) s, Rust renders $((t4 - t3)) s, compare $((t5 - t4)) s"
if [ $status -eq 0 ]; then echo "** SNAP PARITY PASSED **"; else echo "** SNAP PARITY FAILED **"; fi
exit $status
