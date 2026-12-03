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
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2

SIZES="${SIZES:-140 240}"
ONLY="${ONLY:-}"
THEMES="${THEMES:-}"
JOBS="${JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || echo 4)}"
OUT=build/parity
DERIVED=build/DerivedData
export CATSNAP="$DERIVED/Build/Products/Debug/catsnap"
export RUST=rust/target/release/catav-snap
export OUT
KNOWN=rust/catav-snap/tests/known_deviations.txt
# As the Makefile signs: the local identity once scripts/setup-signing.sh proved it, else ad hoc.
SIGN_ID="${SIGN_ID:-$([ -f .catav-signing ] && cat .catav-signing || echo -)}"

case "$THEMES" in
  "" | gallery) ;;
  *) echo "snap-parity: THEMES must be empty or 'gallery', not '$THEMES'" >&2; exit 2 ;;
esac
for size in $SIZES; do
  case "$size" in
    '' | *[!0-9.]*) echo "snap-parity: '$size' isn't a size in points" >&2; exit 2 ;;
  esac
done

# Homebrew's rustup is keg-only: its cargo may not be on PATH.
command -v cargo >/dev/null 2>&1 || PATH="$PATH:$(brew --prefix rustup 2>/dev/null || echo /opt/homebrew/opt/rustup)/bin"

mkdir -p "$OUT"
t0=$SECONDS
echo "snap-parity: building Swift catsnap (Debug)"
if ! { xcodegen generate --quiet &&
  xcodebuild -project Catav.xcodeproj -derivedDataPath "$DERIVED" CODE_SIGN_IDENTITY="$SIGN_ID" \
    CODE_SIGN_STYLE=Manual -scheme catsnap -configuration Debug build; } >"$OUT/swift-build.log" 2>&1 ||
  [ ! -x "$CATSNAP" ]; then
  echo "snap-parity: Swift catsnap didn't build (full log: $OUT/swift-build.log)" >&2
  if grep -q "error:" "$OUT/swift-build.log"; then
    grep -E "error:" "$OUT/swift-build.log" | head -30 >&2
  else
    tail -20 "$OUT/swift-build.log" >&2
  fi
  exit 1
fi
t1=$SECONDS
echo "snap-parity: building catav-snap (release)"
if ! (cd rust && cargo build --release -q -p catav-snap) >"$OUT/rust-build.log" 2>&1 || [ ! -x "$RUST" ]; then
  echo "snap-parity: catav-snap didn't build (full log: $OUT/rust-build.log)" >&2
  if grep -q "^error" "$OUT/rust-build.log"; then
    grep -E -A5 "^error" "$OUT/rust-build.log" | head -40 >&2
  else
    tail -20 "$OUT/rust-build.log" >&2
  fi
  exit 1
fi
t2=$SECONDS

if ! all=$("$RUST" --list); then
  echo "snap-parity: catav-snap --list failed" >&2
  exit 1
fi
# `catsnap/Scenarios.swift`'s `galleryThemes()` (harness test `gallery_list_matches_swift`).
if ! GALLERY=$("$RUST" --list-gallery); then
  echo "snap-parity: catav-snap --list-gallery failed" >&2
  exit 1
fi
IFS=',' read -ra globs <<<"$ONLY"
selected=()
for name in $all; do
  if [ -z "$ONLY" ]; then
    selected+=("$name")
    continue
  fi
  for g in "${globs[@]}"; do
    g="${g// /}"
    # Unquoted, the glob is a pattern.
    # shellcheck disable=SC2254
    case "$name" in $g) selected+=("$name"); break ;; esac
    # shellcheck disable=SC2254
    case "${name//:/-}" in $g) selected+=("$name"); break ;; esac
  done
done
if [ ${#selected[@]} -eq 0 ] && [ "$THEMES" != gallery ]; then
  echo "snap-parity: ONLY='$ONLY' matches no scene (catav-snap --list shows them)" >&2
  exit 2
fi

# One render: side, size, scene, theme (- for the default), output directory. (xargs runs it.)
# shellcheck disable=SC2329
render() {
  local side=$1 size=$2 name=$3 theme=$4 dir=$5 bin=$CATSNAP
  [ "$side" = rust ] && bin=$RUST
  local tag="${name//:/-}"
  [ "$theme" = - ] || tag="$tag@${theme//:/-}"
  local log="$OUT/logs/$side-$size-$tag.log"
  local args=(--scenario "$name" --size "$size" --out "$dir")
  [ "$theme" = - ] || args+=(--theme "$theme")
  mkdir -p "$dir"
  if "$bin" "${args[@]}" >"$log" 2>&1; then
    return 0
  fi
  echo "snap-parity: $side failed to render $tag at $size (log: $log)" >&2
  tail -5 "$log" | sed 's/^/    /' >&2
  echo "$side $size $tag" >>"$OUT/render-failures"
  return 1
}
export -f render

rm -rf "$OUT/logs" "$OUT/render-failures"
mkdir -p "$OUT/logs"
jobs_for() {   # side
  for size in $SIZES; do
    # (bash 3.2 calls an empty array unbound under `set -u`.)
    for name in ${selected[@]+"${selected[@]}"}; do
      echo "$1 $size $name - $OUT/$1/$size"
    done
    if [ "$THEMES" = gallery ]; then
      for theme in $GALLERY; do
        echo "$1 $size idle $theme $OUT/$1/$size/gallery/${theme//:/-}"
      done
    fi
  done
}
for size in $SIZES; do
  rm -rf "$OUT/swift/$size" "$OUT/rust/$size" "$OUT/diff/$size" "$OUT/compare-$size.txt"
done
scenes=$(jobs_for swift | wc -l | tr -d ' ')
echo "snap-parity: rendering $scenes scene runs per side ($JOBS at once)"
jobs_for swift | xargs -P "$JOBS" -L 1 bash -c 'render "$@"' _
t3=$SECONDS
jobs_for rust | xargs -P "$JOBS" -L 1 bash -c 'render "$@"' _
t4=$SECONDS

status=0
[ -s "$OUT/render-failures" ] && status=1
summary=""
for size in $SIZES; do
  "$RUST" compare "$OUT/swift/$size" "$OUT/rust/$size" --diff "$OUT/diff/$size" \
    --known "$KNOWN" --size "$size" >"$OUT/compare-$size.txt" 2>&1
  code=$?
  [ $code -eq 0 ] || status=1
  if [ $code -gt 1 ]; then
    echo "snap-parity: compare failed at $size:" >&2
    cat "$OUT/compare-$size.txt" >&2
    continue
  fi
  grep -E "^FAIL" "$OUT/compare-$size.txt" | grep -v "  props: "
  with_props=$(grep -E "^FAIL" "$OUT/compare-$size.txt" | grep -c "  props: ")
  [ "$with_props" -gt 0 ] && echo "($with_props failing frames at $size pt show props: see $OUT/compare-$size.txt)"
  lines=$(tail -4 "$OUT/compare-$size.txt")
  all=$(sed -n 1p <<<"$lines")
  free=$(sed -n 2p <<<"$lines")
  props=$(sed -n 3p <<<"$lines")
  known=$(sed -n 4p <<<"$lines")
  summary="$summary
  $size pt: ${all#*: }  (all: $OUT/compare-$size.txt)
    ${free#*: }
    ${props#*: }
    ${known#*: }"
done
t5=$SECONDS

echo "snap-parity:$summary"
if [ -s "$OUT/render-failures" ]; then
  echo "  render failures: $(wc -l <"$OUT/render-failures" | tr -d ' ') (see $OUT/render-failures)"
fi
echo "  time: Swift build $((t1 - t0)) s, Rust build $((t2 - t1)) s, Swift renders $((t3 - t2)) s, Rust renders $((t4 - t3)) s, compare $((t5 - t4)) s"
if [ $status -eq 0 ]; then echo "** SNAP PARITY PASSED **"; else echo "** SNAP PARITY FAILED **"; fi
exit $status
