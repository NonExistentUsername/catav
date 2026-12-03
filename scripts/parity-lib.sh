#!/bin/bash
# The parts scripts/snap-parity.sh and scripts/ca-parity.sh share, sourced from the repository's
# root: the arguments, the builds, the scene selection, the renders and the comparison per size.
#
# The caller sets TOOL (its name, for messages) and OUT (its output directory) before sourcing
# it, then calls the parity_* functions in order. SIZES, ONLY, THEMES and JOBS come from the
# environment, as each script's header says.

export TOOL OUT

SIZES="${SIZES:-140 240}"
ONLY="${ONLY:-}"
THEMES="${THEMES:-}"
JOBS="${JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || echo 4)}"
DERIVED=build/DerivedData
export CATSNAP="$DERIVED/Build/Products/Debug/catsnap"
export RUST=rust/target/release/catav-snap
# As the Makefile signs: the local identity once scripts/setup-signing.sh proved it, else ad hoc.
SIGN_ID="${SIGN_ID:-$([ -f .catav-signing ] && cat .catav-signing || echo -)}"

# Homebrew's rustup is keg-only: its cargo may not be on PATH.
command -v cargo >/dev/null 2>&1 || PATH="$PATH:$(brew --prefix rustup 2>/dev/null || echo /opt/homebrew/opt/rustup)/bin"

# Exits 2 on a THEMES other than empty or `gallery`, or a size that isn't a number.
parity_check_args() {
  case "$THEMES" in
    "" | gallery) ;;
    *) echo "$TOOL: THEMES must be empty or 'gallery', not '$THEMES'" >&2; exit 2 ;;
  esac
  for size in $SIZES; do
    case "$size" in
      '' | *[!0-9.]*) echo "$TOOL: '$size' isn't a size in points" >&2; exit 2 ;;
    esac
  done
}

# Builds each Xcode scheme given (Debug) into $DERIVED, logging to $OUT/swift-build.log; exits 1
# on a failure or when one of the products given after `--` isn't there.
#   parity_build_xcode <scheme>… -- <product>…
parity_build_xcode() {
  local schemes=() products=()
  while [ $# -gt 0 ] && [ "$1" != -- ]; do schemes+=("$1"); shift; done
  [ $# -gt 0 ] && shift
  products=("$@")
  local ok=1
  {
    xcodegen generate --quiet || ok=0
    for scheme in "${schemes[@]}"; do
      [ $ok = 1 ] || break
      xcodebuild -project Catav.xcodeproj -derivedDataPath "$DERIVED" CODE_SIGN_IDENTITY="$SIGN_ID" \
        CODE_SIGN_STYLE=Manual -scheme "$scheme" -configuration Debug build || ok=0
    done
  } >"$OUT/swift-build.log" 2>&1
  for product in ${products[@]+"${products[@]}"}; do
    [ -x "$product" ] || ok=0
  done
  [ $ok = 1 ] && return 0
  echo "$TOOL: ${schemes[*]} didn't build (full log: $OUT/swift-build.log)" >&2
  if grep -q "error:" "$OUT/swift-build.log"; then
    grep -E "error:" "$OUT/swift-build.log" | head -30 >&2
  else
    tail -20 "$OUT/swift-build.log" >&2
  fi
  exit 1
}

# Builds catav-snap (release), logging to $OUT/rust-build.log; exits 1 on a failure.
parity_build_rust() {
  if (cd rust && cargo build --release -q -p catav-snap) >"$OUT/rust-build.log" 2>&1 && [ -x "$RUST" ]; then
    return 0
  fi
  echo "$TOOL: catav-snap didn't build (full log: $OUT/rust-build.log)" >&2
  if grep -q "^error" "$OUT/rust-build.log"; then
    grep -E -A5 "^error" "$OUT/rust-build.log" | head -40 >&2
  else
    tail -20 "$OUT/rust-build.log" >&2
  fi
  exit 1
}

# Sets `selected` (the scenes ONLY picks, every scene by default) and GALLERY (catsnap's gallery
# looks); exits 1 when catav-snap can't list them, 2 when ONLY matches nothing.
parity_select() {
  local all
  if ! all=$("$RUST" --list); then
    echo "$TOOL: catav-snap --list failed" >&2
    exit 1
  fi
  # `catsnap/Scenarios.swift`'s `galleryThemes()` (harness test `gallery_list_matches_swift`).
  if ! GALLERY=$("$RUST" --list-gallery); then
    echo "$TOOL: catav-snap --list-gallery failed" >&2
    exit 1
  fi
  local globs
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
    echo "$TOOL: ONLY='$ONLY' matches no scene (catav-snap --list shows them)" >&2
    exit 2
  fi
}

# One render: side, size, scene, theme (- for the default), output directory. `swift` is
# catsnap's PNGs, `rust` catav-snap's, `ca` catav-snap's op streams (`--ops`). (xargs runs it.)
# shellcheck disable=SC2329
render() {
  local side=$1 size=$2 name=$3 theme=$4 dir=$5 bin=$CATSNAP to=--out
  [ "$side" = swift ] || bin=$RUST
  [ "$side" = ca ] && to=--ops
  local tag="${name//:/-}"
  [ "$theme" = - ] || tag="$tag@${theme//:/-}"
  local log="$OUT/logs/$side-$size-$tag.log"
  local args=(--scenario "$name" --size "$size" "$to" "$dir")
  [ "$theme" = - ] || args+=(--theme "$theme")
  mkdir -p "$dir"
  if "$bin" "${args[@]}" >"$log" 2>&1; then
    return 0
  fi
  echo "$TOOL: $side failed to render $tag at $size (log: $log)" >&2
  tail -5 "$log" | sed 's/^/    /' >&2
  echo "$side $size $tag" >>"$OUT/render-failures"
  return 1
}
export -f render

# Clears the last run's logs and failures, and each size's frames, sheets and listing under the
# sides' directories given ($OUT/<side>/<size>).
#   parity_clear <side>…
parity_clear() {
  rm -rf "$OUT/logs" "$OUT/render-failures"
  mkdir -p "$OUT/logs"
  for size in $SIZES; do
    for side in "$@"; do
      rm -rf "${OUT:?}/$side/$size"
    done
    rm -rf "$OUT/diff/$size" "$OUT/compare-$size.txt"
  done
}

# The render jobs of a side, one per line: every selected scene at each size, into
# $OUT/<side>/<size>, and with THEMES=gallery `idle` in each gallery look, into
# $OUT/<side>/<size>/gallery/<look>.
parity_jobs() {   # side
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

# Renders a side's jobs, JOBS at once.
parity_render() {   # side
  parity_jobs "$1" | xargs -P "$JOBS" -L 1 bash -c 'render "$@"' _
}

# Holds each size's frames of $OUT/<side> to Swift's ($OUT/swift) with `catav-snap compare`,
# extra arguments passed on (`--known <list>`; `--size` is added). Prints each size's failures
# without props and counts those with props, and sets `status` (1 on any failure, else left)
# and `summary` (each size's counts).
#   parity_compare <side> [<compare argument>…]
parity_compare() {
  local side=$1
  shift
  summary=""
  for size in $SIZES; do
    local extra=()
    [ $# -gt 0 ] && extra=("$@" --size "$size")
    "$RUST" compare "$OUT/swift/$size" "$OUT/$side/$size" --diff "$OUT/diff/$size" \
      ${extra[@]+"${extra[@]}"} >"$OUT/compare-$size.txt" 2>&1
    local code=$?
    # (The caller reads it.)
    # shellcheck disable=SC2034
    [ $code -eq 0 ] || status=1
    if [ $code -gt 1 ]; then
      echo "$TOOL: compare failed at $size:" >&2
      cat "$OUT/compare-$size.txt" >&2
      continue
    fi
    grep -E "^FAIL" "$OUT/compare-$size.txt" | grep -v "  props: "
    local with_props
    with_props=$(grep -E "^FAIL" "$OUT/compare-$size.txt" | grep -c "  props: ")
    [ "$with_props" -gt 0 ] && echo "($with_props failing frames at $size pt show props: see $OUT/compare-$size.txt)"
    local lines all free props known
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
}
