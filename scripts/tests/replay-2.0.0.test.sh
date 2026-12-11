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
if [ "$pkg" = "${FAKE_NONE-}" ]; then echo "test result: ok. 0 passed; 0 failed"; exit 0; fi
echo "test result: ok. 3 passed; 0 failed; 0 ignored"
FAKE
  chmod +x "$1/cargo"
}

# run_replay: sets w, rc and out; extra environment comes from the caller's exports.
run_replay() {
  w=$(mktemp -d)
  make_tree "$w/tree"
  fake_cargo "$w"
  rc=0
  out=$(REPLAY_TREE="$w/tree" REPLAY_CARGO="$w/cargo" "$REPLAY" 2>&1) || rc=$?
}

test_replay_takes_no_arguments() {
  local rc=0 out
  out=$("$REPLAY" x 2>&1) || rc=$?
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
  grep -q -- 'golden_modules .* -- --skip toggle_sleep --skip nudge_gap rec=' "$w/cargo.log"
  [ "$(grep -c -- '--skip' "$w/cargo.log")" -eq 1 ]
}
