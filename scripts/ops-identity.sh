#!/usr/bin/env bash
# ops-identity.sh REV: builds catav-snap at REV (in a throwaway worktree) and from the working tree
# (uncommitted and untracked files count), renders every scene `catav-snap --list` names at
# --size 140 into op streams (.ops and .text.json), and compares the two sets byte for byte.
# Exits 0 when identical, 1 on any difference (each differing file is named; a scene that fails to
# render, differing scene lists, or no scene at all are differences), 2 on bad arguments.
# OPS_SNAP_REV, OPS_SNAP_WORK: paths of already-built catav-snap binaries for the two sides; a side
# with its variable set gets no worktree and no build (the tests use fakes). REV is still checked.
# Leaves build/ops-identity/ops-rev and ops-work for inspection; rust/target is untouched.
set -uo pipefail
cd "$(dirname "$0")/.."

usage() { echo "usage: ops-identity.sh <rev>" >&2; }
case "${1:-}" in -h|--help) echo "usage: ops-identity.sh <rev>"; exit 0 ;; esac
[ "$#" -eq 1 ] || { usage; exit 2; }
REV=$1
git rev-parse --verify --quiet "$REV^{commit}" >/dev/null || { echo "ops-identity.sh: \"$REV\" is not a commit" >&2; exit 2; }

# Homebrew's rustup is keg-only (cargo isn't on PATH); a cargo already on PATH wins.
command -v cargo >/dev/null 2>&1 || PATH="$PATH:$(brew --prefix rustup 2>/dev/null)/bin"

ROOT=$(pwd)
OUT=$ROOT/build/ops-identity
WT=$OUT/rev
mkdir -p "$OUT"

remove_worktree() {
  if [ -e "$WT" ] || git worktree list --porcelain | grep -qF "worktree $WT"; then
    git worktree remove --force "$WT" >/dev/null 2>&1
    rm -rf "$WT"
    git worktree prune
  fi
}
remove_worktree
trap remove_worktree EXIT

SNAP_REV=${OPS_SNAP_REV:-}
SNAP_WORK=${OPS_SNAP_WORK:-}

if [ -z "$SNAP_REV" ]; then
  git worktree add --detach "$WT" "$REV" >/dev/null || exit 1
  (cd "$WT/rust" && cargo build --release --locked -p catav-snap --target-dir "$OUT/target-rev") || exit 1
  SNAP_REV=$OUT/target-rev/release/catav-snap
fi
if [ -z "$SNAP_WORK" ]; then
  (cd rust && cargo build --release --locked -p catav-snap --target-dir "$OUT/target-work") || exit 1
  SNAP_WORK=$OUT/target-work/release/catav-snap
fi

rm -rf "$OUT/ops-rev" "$OUT/ops-work" "$OUT/list-rev" "$OUT/list-work"
mkdir -p "$OUT/ops-rev" "$OUT/ops-work"
"$SNAP_REV" --list >"$OUT/list-rev" || { echo "ops-identity.sh: --list failed at $REV" >&2; exit 1; }
"$SNAP_WORK" --list >"$OUT/list-work" || { echo "ops-identity.sh: --list failed in the working tree" >&2; exit 1; }
if ! diff "$OUT/list-rev" "$OUT/list-work" >"$OUT/list-diff"; then
  echo "the scene lists differ:"; cat "$OUT/list-diff"
  exit 1
fi
SCENES=$(awk 'NF { print $1 }' "$OUT/list-work")
[ -n "$SCENES" ] || { echo "no scene listed"; exit 1; }

failed=0
n=0
for scene in $SCENES; do
  n=$((n + 1))
  "$SNAP_REV" --scenario "$scene" --size 140 --ops "$OUT/ops-rev" >/dev/null 2>&1 \
    || { echo "$scene failed to render at $REV"; failed=1; }
  "$SNAP_WORK" --scenario "$scene" --size 140 --ops "$OUT/ops-work" >/dev/null 2>&1 \
    || { echo "$scene failed to render in the working tree"; failed=1; }
done

diff -rq "$OUT/ops-rev" "$OUT/ops-work" || failed=1
[ "$failed" -eq 0 ] || exit 1
files=$(find "$OUT/ops-work" -type f | wc -l | tr -d ' ')
[ "$files" -gt 0 ] || { echo "no op files written"; exit 1; }
echo "ops-identity: $n scenes, $files files identical at $REV and the working tree"
