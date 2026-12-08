#!/bin/bash
# The Core Animation parity check. The Mac draws the cat with Core Animation from the Rust core's
# layer op stream; this holds that drawing to catav-snap's own raster (tiny-skia), the reference
# raster. That reference is an emulation of Core Graphics' `CALayer.render(in:)`, frozen by
# rust/catav-snap/tests/snap_hashes.txt, not Core Graphics itself: a pass means "agrees with that
# emulation", which is why rust/catav-snap/tests/known_deviations.txt applies (frames where the
# two draw differently by an accepted margin).
#   1. catav-snap renders its scenes to PNGs into build/parity/ca/ref/<size>/ (the frozen oracle
#      behind rust/catav-snap/tests/snap_hashes.txt);
#   2. catav-snap writes the same frames as op streams (`--ops`: each frame's full stream, from a
#      fresh LayerDiff, beside a sidecar with the text rects of the list it came from and the
#      view to draw it at) into build/parity/ca/ca/<size>/;
#   3. the Debug app's LayerExecutor draws each stream beside it (`Catav -CatavLayerSnap`,
#      Catav/Debug/LayerSnapProbe.swift);
#   4. `catav-snap compare` holds every drawn frame to its reference frame with the parity metric,
#      text excluded by the sidecar's rects, with rust/catav-snap/tests/known_deviations.txt
#      applied.
#
#   make ca-parity                                     # every scene at 140 and 240 pt
#   make ca-parity ONLY='idle,preview-sleep*' SIZES=140
#   make ca-parity THEMES=gallery SIZES="140 180 240 320"   # plus idle in the 14 gallery looks
#
# ONLY   comma-separated globs over the scene names, as `catav-snap --list` prints them
#        (`action:wave`) or as their files are named (`action-wave`). Default: every scene.
# SIZES  view widths in points. Default: "140 240".
# THEMES `gallery` also renders `idle` under each gallery look (`catav-snap --list-gallery`).
# JOBS   scenes rendered at once. Default: the CPU count.
# (The steps are scripts/parity-lib.sh's.)
#
# Frames that miss the metric get a reference | Core Animation | difference sheet (and a zoom on
# the worst block) in build/parity/ca/diff/<size>/; each size's full listing is
# build/parity/ca/compare-<size>.txt, where `compare` calls the Core Animation (drawn) side "Rust"
# ("no Rust frame", "reference ..., Rust ..."). The failures of frames without props are printed; those of frames showing props
# (their FAIL lines end in `props: ...`) are counted. The summary gives every frame, then the
# prop-free frames and those with props apart, then the known deviations. Exits 1 when any
# frame fails, a scene fails to render or a stream fails to draw, 2 on bad arguments.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2

TOOL=ca-parity
OUT=build/parity/ca
KNOWN=rust/catav-snap/tests/known_deviations.txt
# shellcheck source=scripts/parity-lib.sh
. scripts/parity-lib.sh
APP="$DERIVED/Build/Products/Debug/Catav.app/Contents/MacOS/Catav"

parity_check_args
mkdir -p "$OUT"
t0=$SECONDS
echo "$TOOL: building the app (Debug)"
parity_build_app "$APP"
t1=$SECONDS
echo "$TOOL: building catav-snap (release)"
parity_build_rust
t2=$SECONDS

parity_select
parity_clear ref ca
scenes=$(parity_jobs ref | wc -l | tr -d ' ')
echo "$TOOL: rendering $scenes scene runs per side ($JOBS at once)"
parity_render ref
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
parity_compare ca --known "$KNOWN"
t5=$SECONDS

echo "$TOOL:$summary"
if [ -s "$OUT/render-failures" ]; then
  echo "  render failures: $(wc -l <"$OUT/render-failures" | tr -d ' ') (see $OUT/render-failures)"
fi
echo "  time: app build $((t1 - t0)) s, Rust build $((t2 - t1)) s, reference renders $((t3 - t2)) s, streams and Core Animation $((t4 - t3)) s, compare $((t5 - t4)) s"
if [ $status -eq 0 ]; then echo "** CA PARITY PASSED **"; else echo "** CA PARITY FAILED **"; fi
exit $status
