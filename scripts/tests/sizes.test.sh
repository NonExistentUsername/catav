# Tests for scripts/check-sizes.sh (sourced by run.sh).
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# A sparse file of $2 bytes at $1 (python: the same on the Mac and Linux).
sparse() { python3 -I -c 'import sys; f = open(sys.argv[1], "wb"); f.truncate(int(sys.argv[2]))' "$1" "$2"; }

test_files_within_budget_pass() {
  W=$(mktemp -d)
  sparse "$W/catav_2.0.0-1_amd64.deb" 6291456
  "$SCRIPTS/check-sizes.sh" "$W/catav_2.0.0-1_amd64.deb"
}

test_one_byte_over_fails_and_says_so() {
  W=$(mktemp -d)
  sparse "$W/catav_2.0.0-1_amd64.deb" 6291457
  rc=0
  out=$("$SCRIPTS/check-sizes.sh" "$W/catav_2.0.0-1_amd64.deb" 2>&1) || rc=$?
  [ "$rc" -eq 1 ]
  case "$out" in *catav_2.0.0-1_amd64.deb*6291457*6291456*) ;; *) echo "$out"; return 1 ;; esac
}

test_a_file_without_a_budget_fails() {
  W=$(mktemp -d)
  echo hi >"$W/notes.txt"
  rc=0
  "$SCRIPTS/check-sizes.sh" "$W/notes.txt" >/dev/null 2>&1 || rc=$?
  [ "$rc" -eq 1 ]
}

test_the_binaries_have_their_own_budgets() {
  W=$(mktemp -d)
  sparse "$W/catav-desktop" 10485760
  sparse "$W/catav-desktop.exe" 8388608
  "$SCRIPTS/check-sizes.sh" "$W/catav-desktop" "$W/catav-desktop.exe"
  sparse "$W/catav-desktop.exe" 8388609
  rc=0
  "$SCRIPTS/check-sizes.sh" "$W/catav-desktop.exe" >/dev/null 2>&1 || rc=$?
  [ "$rc" -eq 1 ]
}

test_the_mac_app_is_summed() {
  W=$(mktemp -d)
  mkdir -p "$W/Catav.app/Contents/MacOS" "$W/Catav.app/Contents/Resources"
  # Neither file is over on its own; together they are.
  sparse "$W/Catav.app/Contents/MacOS/Catav" 4400000
  sparse "$W/Catav.app/Contents/Resources/data" 4400000
  rc=0
  "$SCRIPTS/check-sizes.sh" "$W/Catav.app" >/dev/null 2>&1 || rc=$?
  [ "$rc" -eq 1 ]
  sparse "$W/Catav.app/Contents/Resources/data" 1000
  "$SCRIPTS/check-sizes.sh" "$W/Catav.app"
}

# A size that can't be measured is a failure, not a pass: a stub python3 that prints nothing.
test_a_size_that_cannot_be_read_fails() {
  W=$(mktemp -d)
  mkdir "$W/bin" "$W/Catav.app"
  printf '#!/bin/sh\nexit 0\n' >"$W/bin/python3"
  chmod +x "$W/bin/python3"
  rc=0
  out=$(PATH="$W/bin:$PATH" "$SCRIPTS/check-sizes.sh" "$W/Catav.app" 2>&1) || rc=$?
  [ "$rc" -eq 1 ]
  case "$out" in *Catav.app*) ;; *) echo "$out"; return 1 ;; esac
  case "$out" in *"ok "*) echo "$out"; return 1 ;; esac
}
