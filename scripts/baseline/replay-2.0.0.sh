#!/usr/bin/env bash
# replay-2.0.0.sh: holds the released v2.0.0 to the guards written since: checks out the tag in a
# throwaway worktree (build/baseline-2.0.0), copies in the module traces (tests, support and
# fixtures), the answer logs' replay (rust/catav-ffi/tests/answers.rs and its fixtures) and the
# gallery test (rust/catav-snap/tests/gallery.rs and gallery_hashes.txt) with today's fixtures, and
# runs the three in check mode. A pass means the recorded behavior is 2.0.0's too.
# Why a port is allowed: it fixes an API difference in the COPIED tests (and adds the two
# dev-dependencies below), never the expected bytes. The fixtures and hashes are copied as they are.
# Dev-dependencies added to the tree (a line already present is left alone): catav-ffi gets
# flate2 = "1" and catav-snap gets serde_json = { version = "1", features = ["float_roundtrip"] };
# the lock is updated by cargo (no --locked).
# It never records: every CATAV_RECORD_* variable and the trace output folders are unset for cargo.
# A guard that fails, or that runs no test, fails the replay. The gallery test runs on macOS only,
# so elsewhere it runs none and the replay fails: this is a Mac tool.
# Environment:
#   REPLAY_TREE   an existing tree to port into; no tag check and no worktree (the tests use it).
#   REPLAY_CARGO  the cargo to run (default cargo).
#   REPLAY_SKIP   space-separated EXACT test names (leaf_listening skips that test and no other),
#                 given to the module traces as --exact --skip <name>, for a scenario that can't be
#                 expressed at the tag. The success line lists what was skipped.
# Exit codes: 0 all three guards pass; 1 one failed or ran no test; 2 bad arguments or no tag.
# Leaves build/baseline-2.0.0-target (outside the worktree) so a rerun reuses the build. The
# 2.0.0 recorder, when it lands, uses the same build/baseline-2.0.0, so the two never run at once.
set -uo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)

usage() { echo "usage: replay-2.0.0.sh" >&2; }
case "${1:-}" in -h|--help) echo "usage: replay-2.0.0.sh"; exit 0 ;; esac
[ "$#" -eq 0 ] || { usage; exit 2; }

CARGO=${REPLAY_CARGO:-cargo}
# Homebrew's rustup is keg-only (cargo isn't on PATH); a cargo already on PATH wins.
command -v "$CARGO" >/dev/null 2>&1 || PATH="$PATH:$(brew --prefix rustup 2>/dev/null)/bin"

# REPLAY_TREE is resolved before the cd (a relative one means relative to where it was run). A tree
# that is the repository or one of its ancestors is refused: the port replaces folders in it.
TREE=
if [ -n "${REPLAY_TREE:-}" ]; then
  TREE=$(cd "$REPLAY_TREE" 2>/dev/null && pwd -P) || { echo "replay-2.0.0.sh: REPLAY_TREE is not a folder" >&2; exit 2; }
  ROOT_P=$(cd "$ROOT" && pwd -P)
  case "$ROOT_P/" in
    "$TREE"/*) echo "replay-2.0.0.sh: REPLAY_TREE is the repository or holds it; the port would replace its folders" >&2; exit 2 ;;
  esac
fi
cd "$ROOT" || exit 1
WT=$ROOT/build/baseline-2.0.0
TARGET=$ROOT/build/baseline-2.0.0-target

remove_worktree() {
  if [ -e "$WT" ] || git worktree list --porcelain | grep -qF "worktree $WT"; then
    git worktree remove --force "$WT" >/dev/null 2>&1
    rm -rf "$WT"
    git worktree prune
  fi
}

if [ -z "$TREE" ]; then
  git rev-parse --verify --quiet 'v2.0.0^{commit}' >/dev/null || { echo "replay-2.0.0.sh: the tag v2.0.0 is missing (git fetch --tags)" >&2; exit 2; }
  mkdir -p "$ROOT/build"
  remove_worktree
  trap remove_worktree EXIT
  git worktree add --detach "$WT" v2.0.0 >/dev/null || { echo "replay-2.0.0.sh: cannot check out v2.0.0" >&2; exit 1; }
  TREE=$WT
fi

# Port: copy the guards in, replacing what is there.
port_failed() { echo "replay-2.0.0.sh: cannot port $1" >&2; exit 1; }
copy_dir() { { rm -rf "$TREE/$1" && mkdir -p "$(dirname "$TREE/$1")" && cp -R "$ROOT/$1" "$TREE/$1"; } || port_failed "$1"; }
copy_file() { { mkdir -p "$(dirname "$TREE/$1")" && cp "$ROOT/$1" "$TREE/$1"; } || port_failed "$1"; }
copy_dir rust/catav-core/tests/golden_modules
copy_dir rust/catav-core/tests/support
copy_dir rust/catav-core/tests/fixtures/golden-modules
copy_file rust/catav-ffi/tests/answers.rs
copy_dir rust/catav-ffi/tests/fixtures/answers
copy_file rust/catav-snap/tests/gallery.rs
copy_file rust/catav-snap/tests/gallery_hashes.txt

# add_dev_dependency MANIFEST NAME LINE: the line goes right under [dev-dependencies], or in a new
# section; a dependency of that name already in the file is left alone.
add_dev_dependency() {
  local manifest=$1 name=$2 line=$3 tmp
  grep -q "^$name =" "$manifest" && return 0
  if grep -q '^\[dev-dependencies\]' "$manifest"; then
    tmp=$(mktemp) || port_failed "$manifest"
    awk -v line="$line" '{ print } /^\[dev-dependencies\]/ && !done { print line; done = 1 }' "$manifest" >"$tmp" \
      && cat "$tmp" >"$manifest" || { rm -f "$tmp"; port_failed "$manifest"; }
    rm -f "$tmp"
  else
    printf '\n[dev-dependencies]\n%s\n' "$line" >>"$manifest" || port_failed "$manifest"
  fi
}
add_dev_dependency "$TREE/rust/catav-ffi/Cargo.toml" flate2 'flate2 = "1"'
add_dev_dependency "$TREE/rust/catav-snap/Cargo.toml" serde_json 'serde_json = { version = "1", features = ["float_roundtrip"] }'

# run LABEL PACKAGE TEST [skip names]: sets COUNT; returns 1 when the run failed or ran no test.
# The skip names are exact test names (--exact makes libtest match them whole, not as substrings).
run() {
  local label=$1 package=$2 test=$3 out rc=0 skips=() n
  shift 3
  COUNT=0
  [ "$#" -eq 0 ] || skips=(--exact)
  for n in "$@"; do skips+=(--skip "$n"); done
  out=$(mktemp) || { echo "replay-2.0.0: the $label could not be captured"; return 1; }
  (
    cd "$TREE/rust" || exit 1
    env -u CATAV_RECORD_MODULE_TRACES -u CATAV_MODULE_TRACES_OUT -u CATAV_RECORD_ANSWERS \
      -u CATAV_RECORD_SNAPS -u CATAV_RECORD_GOLDEN -u CATAV_GOLDEN_OUT \
      "$CARGO" test -p "$package" --test "$test" --target-dir "$TARGET" ${skips[@]+-- "${skips[@]}"}
  ) 2>&1 | tee "$out"
  rc=${PIPESTATUS[0]}
  COUNT=$(awk '/^test result:/ { for (i = 1; i < NF; i++) if ($(i + 1) == "passed;") n += $i } END { print n + 0 }' "$out")
  rm -f "$out"
  if [ "$rc" -ne 0 ]; then
    echo "replay-2.0.0: the $label failed at v2.0.0"
    return 1
  fi
  if ! [ "${COUNT:-0}" -gt 0 ] 2>/dev/null; then
    echo "replay-2.0.0: the $label ran no test"
    return 1
  fi
  return 0
}

failed=0
# shellcheck disable=SC2086
run "module traces" catav-core golden_modules ${REPLAY_SKIP:-} || failed=1
MODULES=$COUNT
run "answer logs" catav-ffi answers || failed=1
ANSWERS=$COUNT
run "gallery" catav-snap gallery || failed=1
GALLERY=$COUNT
[ "$failed" -eq 0 ] || exit 1
SKIPPED=
[ -z "${REPLAY_SKIP:-}" ] || SKIPPED=" (skipped: $(echo $REPLAY_SKIP))"
echo "replay-2.0.0: module traces $MODULES, answer logs $ANSWERS, gallery $GALLERY tests pass at v2.0.0$SKIPPED"
