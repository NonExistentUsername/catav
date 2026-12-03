#!/bin/bash
# Phase 3a's Core Animation parity check. The Mac draws the cat with Core Animation from the Rust
# core's layer op stream; this holds that drawing to Swift catsnap's:
#   1. the Swift catsnap (Debug, unmodified) renders catsnap's scenes into
#      build/parity/ca/swift/<size>/;
#   2. catav-snap writes the same frames as op streams (`--ops`: each frame's full stream, from a
#      fresh LayerDiff, beside a sidecar with the text rects of the list it came from and the
#      view to draw it at) into build/parity/ca/ca/<size>/;
#   3. the Debug app's LayerExecutor draws each stream beside it (`Catav -CatavLayerSnap`,
#      Catav/Debug/LayerSnapProbe.swift), as catsnap draws its view;
#   4. `catav-snap compare` holds every drawn frame to its Swift frame with the parity metric,
#      text excluded by the sidecar's rects. No known deviations: every frame meets the metric.
#
#   make ca-parity                                     # every scene at 140 and 240 pt
#   make ca-parity ONLY='idle,preview-sleep*' SIZES=140
#   make ca-parity THEMES=gallery SIZES="140 180 240 320"   # plus idle in the 14 gallery looks
#
# ONLY, SIZES, THEMES and JOBS are scripts/snap-parity.sh's (the steps are scripts/parity-lib.sh's,
# shared with it).
#
# Frames that miss the metric get a Swift | Core Animation | difference sheet (and a zoom on the
# worst block) in build/parity/ca/diff/<size>/; each size's full listing is
# build/parity/ca/compare-<size>.txt, where `compare` calls the drawn side "Rust". The summary is
# snap-parity's. Exits 1 when any frame fails, a scene fails to render or a stream fails to draw,
# 2 on bad arguments.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2

TOOL=ca-parity
OUT=build/parity/ca
# shellcheck source=scripts/parity-lib.sh
. scripts/parity-lib.sh
APP="$DERIVED/Build/Products/Debug/Catav.app/Contents/MacOS/Catav"

parity_check_args
mkdir -p "$OUT"
t0=$SECONDS
echo "$TOOL: building Swift catsnap and the app (Debug)"
parity_build_xcode catsnap Catav -- "$CATSNAP" "$APP"
t1=$SECONDS
echo "$TOOL: building catav-snap (release)"
parity_build_rust
t2=$SECONDS

parity_select
parity_clear swift ca
scenes=$(parity_jobs swift | wc -l | tr -d ' ')
echo "$TOOL: rendering $scenes scene runs per side ($JOBS at once)"
parity_render swift
t3=$SECONDS
parity_render ca
# One probe per size, at once: each draws its size's streams, gallery looks included.
pids=()
for size in $SIZES; do
  "$APP" -CatavLayerSnap "$OUT/ca/$size" "$OUT/ca/$size" >"$OUT/logs/probe-$size.log" 2>&1 &
  pids+=($!)
done
i=0
for size in $SIZES; do
  if ! wait "${pids[$i]}"; then
    echo "$TOOL: the layer executor failed to draw at $size (log: $OUT/logs/probe-$size.log)" >&2
    grep "^LayerSnap: " "$OUT/logs/probe-$size.log" | tail -5 | sed 's/^/    /' >&2
    echo "ca $size LayerSnap" >>"$OUT/render-failures"
  fi
  i=$((i + 1))
done
t4=$SECONDS

status=0
[ -s "$OUT/render-failures" ] && status=1
parity_compare ca
t5=$SECONDS

echo "$TOOL:$summary"
if [ -s "$OUT/render-failures" ]; then
  echo "  render failures: $(wc -l <"$OUT/render-failures" | tr -d ' ') (see $OUT/render-failures)"
fi
echo "  time: Swift build $((t1 - t0)) s, Rust build $((t2 - t1)) s, Swift renders $((t3 - t2)) s, streams and Core Animation $((t4 - t3)) s, compare $((t5 - t4)) s"
if [ $status -eq 0 ]; then echo "** CA PARITY PASSED **"; else echo "** CA PARITY FAILED **"; fi
exit $status
