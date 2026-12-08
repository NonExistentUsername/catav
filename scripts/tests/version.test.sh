# Tests for scripts/check-version.sh and scripts/set-version.sh (sourced by run.sh).
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# A fixture root with the three files' relevant lines: $1 project.yml's version, $2 Cargo.toml's,
# $3 Cargo.lock's catav-desktop entry. Sets ROOT.
fixture() {
  ROOT=$(mktemp -d)
  mkdir -p "$ROOT/rust/catav-desktop"
  cat >"$ROOT/project.yml" <<YML
name: Catav
targets:
  Catav:
    info:
      properties:
        CFBundleShortVersionString: "$1"
        CFBundleVersion: "1"
YML
  cat >"$ROOT/rust/catav-desktop/Cargo.toml" <<TOML
[package]
name = "catav-desktop"
version = "$2"
edition = "2024"

[dependencies]
egui = { version = "0.35.0", default-features = false }
TOML
  cat >"$ROOT/rust/Cargo.lock" <<LOCK
[[package]]
name = "catav-core"
version = "0.1.0"

[[package]]
name = "catav-desktop"
version = "$3"
dependencies = [
 "egui",
]

[[package]]
name = "egui"
version = "0.35.0"
LOCK
}

test_agreeing_versions_print_the_version() {
  fixture 2.0.0 2.0.0 2.0.0
  out=$(CATAV_ROOT=$ROOT "$SCRIPTS/check-version.sh")
  [ "$out" = "2.0.0" ] || { echo "stdout was: $out"; return 1; }
}

test_a_disagreeing_file_is_named() {
  fixture 2.0.0 1.9.0 2.0.0
  rc=0
  CATAV_ROOT=$ROOT "$SCRIPTS/check-version.sh" >/dev/null 2>"$ROOT/err" || rc=$?
  [ "$rc" -eq 1 ] || { echo "exit $rc"; return 1; }
  grep -q "rust/catav-desktop/Cargo.toml" "$ROOT/err" || { cat "$ROOT/err"; return 1; }
  fixture 2.0.0 2.0.0 1.9.0
  rc=0
  CATAV_ROOT=$ROOT "$SCRIPTS/check-version.sh" >/dev/null 2>"$ROOT/err" || rc=$?
  [ "$rc" -eq 1 ] && grep -q "rust/Cargo.lock" "$ROOT/err" || { cat "$ROOT/err"; return 1; }
}

test_the_tag_must_match() {
  fixture 2.0.0 2.0.0 2.0.0
  out=$(CATAV_ROOT=$ROOT "$SCRIPTS/check-version.sh" v2.0.0)
  [ "$out" = "2.0.0" ] || { echo "stdout was: $out"; return 1; }
  rc=0
  CATAV_ROOT=$ROOT "$SCRIPTS/check-version.sh" v2.0.1 >/dev/null 2>&1 || rc=$?
  [ "$rc" -eq 1 ] || { echo "exit $rc"; return 1; }
}

test_set_version_writes_every_place() {
  fixture 2.0.0 2.0.0 2.0.0
  CATAV_ROOT=$ROOT "$SCRIPTS/set-version.sh" 2.1.0
  out=$(CATAV_ROOT=$ROOT "$SCRIPTS/check-version.sh")
  [ "$out" = "2.1.0" ] || { echo "stdout was: $out"; return 1; }
  # Only catav-desktop's lock entry and nothing else changed.
  [ "$(grep -A1 'name = "catav-core"' "$ROOT/rust/Cargo.lock" | tail -1)" = 'version = "0.1.0"' ]
  grep -q 'version = "0.35.0", default-features' "$ROOT/rust/catav-desktop/Cargo.toml"
  grep -q 'CFBundleVersion: "1"' "$ROOT/project.yml"
}

test_set_version_rejects_a_bad_number() {
  fixture 2.0.0 2.0.0 2.0.0
  before=$(cat "$ROOT/project.yml" "$ROOT/rust/catav-desktop/Cargo.toml" "$ROOT/rust/Cargo.lock")
  for bad in 2.0 v2.0.0 2.0.0-rc1 ""; do
    rc=0
    CATAV_ROOT=$ROOT "$SCRIPTS/set-version.sh" "$bad" >/dev/null 2>&1 || rc=$?
    [ "$rc" -eq 2 ] || { echo "'$bad' exit $rc"; return 1; }
  done
  after=$(cat "$ROOT/project.yml" "$ROOT/rust/catav-desktop/Cargo.toml" "$ROOT/rust/Cargo.lock")
  [ "$before" = "$after" ] || { echo "files changed"; return 1; }
}

test_set_version_handles_an_unquoted_version() {
  fixture 2.0.0 2.0.0 2.0.0
  sed -i.bak 's/CFBundleShortVersionString: "2.0.0"/CFBundleShortVersionString: 2.0.0/' "$ROOT/project.yml"
  CATAV_ROOT=$ROOT "$SCRIPTS/set-version.sh" 2.1.0 >/dev/null
  out=$(CATAV_ROOT=$ROOT "$SCRIPTS/check-version.sh")
  [ "$out" = "2.1.0" ] || { echo "stdout was: $out"; return 1; }
}

test_set_version_fails_when_a_place_does_not_take_the_version() {
  fixture 2.0.0 2.0.0 2.0.0
  # No CFBundleShortVersionString at all: nothing for the rewrite to match.
  grep -v CFBundleShortVersionString "$ROOT/project.yml" >"$ROOT/p" && mv "$ROOT/p" "$ROOT/project.yml"
  before=$(cat "$ROOT/project.yml" "$ROOT/rust/catav-desktop/Cargo.toml" "$ROOT/rust/Cargo.lock")
  rc=0
  CATAV_ROOT=$ROOT "$SCRIPTS/set-version.sh" 2.1.0 >"$ROOT/out" 2>"$ROOT/err" || rc=$?
  [ "$rc" -ne 0 ] || { echo "exit 0"; cat "$ROOT/out"; return 1; }
  if grep -q "Version set" "$ROOT/out"; then echo "said Version set"; return 1; fi
  after=$(cat "$ROOT/project.yml" "$ROOT/rust/catav-desktop/Cargo.toml" "$ROOT/rust/Cargo.lock")
  [ "$before" = "$after" ] || { echo "files changed"; return 1; }
}
