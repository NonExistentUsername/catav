# Tests for scripts/baseline/replay-2.0.0.sh (sourced by run.sh). No real build: a fake cargo.
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
REPLAY=$SCRIPTS/baseline/replay-2.0.0.sh

# make_tree DIR: a tree with the two manifests the script edits and the folders it copies into.
make_tree() {
  local tree=$1
  mkdir -p "$tree/rust/catav-ffi" "$tree/rust/catav-snap" "$tree/rust/catav-core/tests"
  printf '[package]\nname = "catav-ffi"\n\n[dependencies]\nserde_json = "1"\n' >"$tree/rust/catav-ffi/Cargo.toml"
  printf '[package]\nname = "catav-snap"\n\n[dev-dependencies]\npng = "0.1"\n' >"$tree/rust/catav-snap/Cargo.toml"
}

# fake_cargo DIR: DIR/cargo logs its arguments and the record variables to DIR/cargo.log. It exits
# 101 for the -p value in FAKE_FAIL and reports no test for the one in FAKE_NONE.
fake_cargo() {
  cat >"$1/cargo" <<'FAKE'
#!/usr/bin/env bash
dir=$(cd "$(dirname "$0")" && pwd)
echo "$* rec=${CATAV_RECORD_MODULE_TRACES-}${CATAV_RECORD_ANSWERS-}${CATAV_RECORD_SNAPS-}${CATAV_MODULE_TRACES_OUT-}" >>"$dir/cargo.log"
pkg=""
while [ "$#" -gt 0 ]; do
  [ "$1" = "-p" ] && pkg=$2
  shift
done
[ "$pkg" = "${FAKE_FAIL-}" ] && exit 101
[ "$pkg" = "${FAKE_SILENT-}" ] && exit 0
if [ "$pkg" = "${FAKE_NONE-}" ]; then echo "test result: ok. 0 passed; 0 failed"; exit 0; fi
echo "test result: ok. 3 passed; 0 failed; 0 ignored"
FAKE
  chmod +x "$1/cargo"
}

# run_replay: sets w, rc and out; extra environment comes from the caller's exports.
run_replay() {
  w=$(mktemp -d)
  SCRATCH=$w; trap 'rm -rf "${SCRATCH:-}"' EXIT
  make_tree "$w/tree"
  fake_cargo "$w"
  rc=0
  out=$(REPLAY_TREE="$w/tree" REPLAY_CARGO="$w/cargo" "$REPLAY" 2>&1) || rc=$?
}

test_replay_takes_no_arguments() {
  local rc=0 out
  out=$("$REPLAY" x 2>&1 >/dev/null) || rc=$?
  [ "$rc" -eq 2 ]
  echo "$out" | grep -q 'usage: replay-2.0.0.sh'
  rc=0
  out=$("$REPLAY" -h 2>&1) || rc=$?
  [ "$rc" -eq 0 ]
  echo "$out" | grep -q 'usage: replay-2.0.0.sh'
}

test_replay_ports_the_guards_into_the_tree() {
  local w rc out tree
  run_replay
  tree=$w/tree
  [ "$rc" -eq 0 ] || { echo "$out"; return 1; }
  [ -f "$tree/rust/catav-core/tests/golden_modules/main.rs" ]
  [ -f "$tree/rust/catav-core/tests/support/trace.rs" ]
  ls "$tree"/rust/catav-core/tests/fixtures/golden-modules/*.trace.zlib >/dev/null
  [ -f "$tree/rust/catav-ffi/tests/answers.rs" ]
  [ -f "$tree/rust/catav-ffi/tests/fixtures/answers/catalog_mac.json" ]
  [ -f "$tree/rust/catav-snap/tests/gallery.rs" ]
  [ -f "$tree/rust/catav-snap/tests/gallery_hashes.txt" ]
  local order
  order=$(sed -n 's/^test -p \([a-z-]*\) --test \([a-z_]*\) .*/\1 \2/p' "$w/cargo.log" | tr '\n' ',')
  [ "$order" = "catav-core golden_modules,catav-ffi answers,catav-snap gallery," ] || { echo "$order"; return 1; }
  echo "$out" | grep -q 'module traces 3, answer logs 3, gallery 3 tests pass at v2.0.0'
}

test_replay_adds_each_dev_dependency_once() {
  local w rc out tree ffi snap
  run_replay
  [ "$rc" -eq 0 ]
  tree=$w/tree
  rc=0
  out=$(REPLAY_TREE="$tree" REPLAY_CARGO="$w/cargo" "$REPLAY" 2>&1) || rc=$?
  [ "$rc" -eq 0 ]
  ffi=$tree/rust/catav-ffi/Cargo.toml
  snap=$tree/rust/catav-snap/Cargo.toml
  [ "$(grep -c '^\[dev-dependencies\]' "$ffi")" -eq 1 ]
  [ "$(grep -c '^flate2 = "1"' "$ffi")" -eq 1 ]
  [ "$(grep -c '^\[dev-dependencies\]' "$snap")" -eq 1 ]
  [ "$(grep -c '^serde_json = ' "$snap")" -eq 1 ]
  [ "$(grep -A1 '^\[dev-dependencies\]' "$snap" | tail -1)" = 'serde_json = { version = "1", features = ["float_roundtrip"] }' ]
}

test_replay_never_records() {
  local w rc out
  export CATAV_RECORD_MODULE_TRACES=1 CATAV_RECORD_ANSWERS=1 CATAV_RECORD_SNAPS=1 CATAV_MODULE_TRACES_OUT=x
  run_replay
  [ "$rc" -eq 0 ]
  [ "$(wc -l <"$w/cargo.log" | tr -d ' ')" -eq 3 ]
  [ "$(grep -c 'rec=$' "$w/cargo.log")" -eq 3 ]
}

test_replay_fails_when_a_guard_fails() {
  local w rc out
  export FAKE_FAIL=catav-ffi
  run_replay
  [ "$rc" -eq 1 ]
  echo "$out" | grep -q 'the answer logs failed'
  grep -q -- '-p catav-snap' "$w/cargo.log"
}

test_replay_fails_when_a_guard_runs_no_test() {
  local w rc out
  export FAKE_NONE=catav-snap
  run_replay
  [ "$rc" -eq 1 ]
  echo "$out" | grep -q 'the gallery ran no test'
}

test_replay_skips_the_named_tests() {
  local w rc out
  export REPLAY_SKIP="toggle_sleep nudge_gap"
  run_replay
  [ "$rc" -eq 0 ]
  grep -q -- 'golden_modules .* -- --exact --skip toggle_sleep --skip nudge_gap rec=' "$w/cargo.log"
  [ "$(grep -c -- '--skip' "$w/cargo.log")" -eq 1 ]
  echo "$out" | grep -q 'tests pass at v2.0.0 (skipped: toggle_sleep nudge_gap)'
}

test_replay_skips_exact_names_and_says_nothing_without_a_skip() {
  local w rc out
  run_replay
  [ "$rc" -eq 0 ]
  if grep -q -- '--exact' "$w/cargo.log"; then return 1; fi
  if echo "$out" | grep -q 'skipped'; then return 1; fi
}

test_replay_fails_when_a_guard_prints_no_result() {
  local w rc out
  export FAKE_SILENT=catav-core
  run_replay
  [ "$rc" -eq 1 ]
  echo "$out" | grep -q 'the module traces ran no test'
}

test_replay_fails_when_the_capture_cannot_be_made() {
  local w rc out
  w=$(mktemp -d)
  SCRATCH=$w; trap 'rm -rf "${SCRATCH:-}"' EXIT
  make_tree "$w/tree"
  # Both dev-dependencies are already there, so the port never needs a temporary file and the
  # first mktemp is the capture's.
  printf 'flate2 = "1"\n' >>"$w/tree/rust/catav-ffi/Cargo.toml"
  printf 'serde_json = "1"\n' >>"$w/tree/rust/catav-snap/Cargo.toml"
  fake_cargo "$w"
  rc=0
  mkdir "$w/bin"
  printf '#!/bin/sh\nexit 1\n' >"$w/bin/mktemp"
  chmod +x "$w/bin/mktemp"
  out=$(PATH="$w/bin:$PATH" REPLAY_TREE="$w/tree" REPLAY_CARGO="$w/cargo" "$REPLAY" 2>&1) || rc=$?
  [ "$rc" -eq 1 ] || { echo "$out"; return 1; }
  echo "$out" | grep -q 'the module traces could not be captured' || { echo "$out"; return 1; }
  if echo "$out" | grep -q 'tests pass'; then return 1; fi
  if echo "$out" | grep -q 'cannot port'; then return 1; fi
  if [ -e "$w/cargo.log" ]; then return 1; fi
}

# make_repo DIR: a throwaway repository holding the script and the files it copies, with the tag
# v2.0.0 on its first commit and a second commit after it.
make_repo() {
  local repo=$1
  mkdir -p "$repo/scripts/baseline"
  cp "$REPLAY" "$repo/scripts/baseline/replay-2.0.0.sh"
  make_tree "$repo"
  mkdir -p "$repo/rust/catav-core/tests/golden_modules" "$repo/rust/catav-core/tests/support" \
    "$repo/rust/catav-core/tests/fixtures/golden-modules" "$repo/rust/catav-ffi/tests/fixtures/answers" \
    "$repo/rust/catav-snap/tests"
  echo m >"$repo/rust/catav-core/tests/golden_modules/main.rs"
  echo t >"$repo/rust/catav-core/tests/support/trace.rs"
  echo z >"$repo/rust/catav-core/tests/fixtures/golden-modules/a.trace.zlib"
  echo a >"$repo/rust/catav-ffi/tests/answers.rs"
  echo j >"$repo/rust/catav-ffi/tests/fixtures/answers/catalog_mac.json"
  echo g >"$repo/rust/catav-snap/tests/gallery.rs"
  echo h >"$repo/rust/catav-snap/tests/gallery_hashes.txt"
  echo 'build/' >"$repo/.gitignore"
  git -C "$repo" init -q
  git -C "$repo" add -A
  git -C "$repo" -c user.name=t -c user.email=t@example.com commit -qm first
}

test_replay_refuses_a_tree_that_is_the_repository() {
  local w rc=0 out
  w=$(mktemp -d)
  SCRATCH=$w; trap 'rm -rf "${SCRATCH:-}"' EXIT
  make_repo "$w/repo"
  fake_cargo "$w"
  out=$(cd "$w/repo" && REPLAY_TREE=. REPLAY_CARGO="$w/cargo" scripts/baseline/replay-2.0.0.sh 2>&1) || rc=$?
  [ "$rc" -eq 2 ]
  echo "$out" | grep -q 'REPLAY_TREE is the repository'
  [ -f "$w/repo/rust/catav-core/tests/golden_modules/main.rs" ]
  [ -f "$w/repo/rust/catav-ffi/tests/fixtures/answers/catalog_mac.json" ]
  [ ! -e "$w/cargo.log" ]
  rc=0
  out=$(REPLAY_TREE="$w" REPLAY_CARGO="$w/cargo" "$w/repo/scripts/baseline/replay-2.0.0.sh" 2>&1) || rc=$?
  [ "$rc" -eq 2 ]
  [ -f "$w/repo/rust/catav-core/tests/golden_modules/main.rs" ]
}

test_replay_needs_the_tag() {
  local w rc=0 err
  w=$(mktemp -d)
  SCRATCH=$w; trap 'rm -rf "${SCRATCH:-}"' EXIT
  make_repo "$w/repo"
  fake_cargo "$w"
  err=$(REPLAY_CARGO="$w/cargo" "$w/repo/scripts/baseline/replay-2.0.0.sh" 2>&1 >/dev/null) || rc=$?
  [ "$rc" -eq 2 ]
  [ "$err" = "replay-2.0.0.sh: the tag v2.0.0 is missing (git fetch --tags)" ]
  [ ! -e "$w/cargo.log" ]
}

test_replay_runs_in_a_worktree_at_the_tag_and_removes_it() {
  local w rc=0 out repo tagged
  w=$(mktemp -d)
  SCRATCH=$w; trap 'rm -rf "${SCRATCH:-}"' EXIT
  make_repo "$w/repo"
  repo=$w/repo
  git -C "$repo" tag v2.0.0
  tagged=$(git -C "$repo" rev-parse HEAD)
  echo later >"$repo/later.txt"
  git -C "$repo" add -A
  git -C "$repo" -c user.name=t -c user.email=t@example.com commit -qm second
  mkdir "$w/bin"
  cat >"$w/bin/cargo" <<'FAKE'
#!/usr/bin/env bash
dir=$(cd "$(dirname "$0")/.." && pwd)
echo "$(pwd -P) $(git rev-parse HEAD) $*" >>"$dir/cargo.log"
echo "test result: ok. 3 passed; 0 failed; 0 ignored"
FAKE
  chmod +x "$w/bin/cargo"
  out=$(cd "$repo" && PATH="$w/bin:$PATH" scripts/baseline/replay-2.0.0.sh 2>&1) || rc=$?
  [ "$rc" -eq 0 ] || { echo "$out"; return 1; }
  [ "$(wc -l <"$w/cargo.log" | tr -d ' ')" -eq 3 ]
  [ "$(awk '$1 ~ /\/build\/baseline-2.0.0\/rust$/ && $2 == t { n++ } END { print n + 0 }' t="$tagged" "$w/cargo.log")" -eq 3 ]
  [ "$(grep -c -- "--target-dir .*/build/baseline-2.0.0-target\$" "$w/cargo.log")" -eq 3 ]
  [ "$(git -C "$repo" worktree list | wc -l | tr -d ' ')" -eq 1 ]
  [ ! -e "$repo/build/baseline-2.0.0" ]
  [ -z "$(git -C "$repo" status --porcelain)" ]
}
