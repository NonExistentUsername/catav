# Tests that the cleaned folders say what the code does, not how it was ported (sourced by run.sh):
# no mention of the Swift engine the core was ported from, its files or test targets, or the plan
# documents' numbering ("Task 4", "phase 2b", "phase 2.", "Review Focus 3"). Animation phases
# ("phase 0.5") are fine. A line that must name Swift, or a Swift file, for a present-day reason (the
# oracle script cg_refs.swift, say) says why after `port-words: ok`. Under Catav/, MacShell/ and
# the other Swift folders a `.swift` file is live and may be named freely.
# The patterns are POSIX ERE with no \b, \w or lookarounds, so BSD grep (macOS) and GNU grep agree.
ROOT_DEFAULT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

# The folders held to it, relative to the repository root. Later clean-up tasks add theirs here.
CLEAN_DIRS="rust Catav MacShell MacShellTests scripts .github"

PORT_PATTERN='CatKit|catsnap|matches_swift|MatchCatKit|Swift-identical|Review Focus|map §|spike §|Tasks? [0-9]|[Pp]hase [1-5][ab]?([^.0-9a-z]|\.([^0-9]|$)|$)'

# "file:line:text" of each line in folder $2 (under root $1) with port wording. Under rust/ the word
# Swift is port wording too (but not the time zone America/Swift_Current), and so is a backticked
# Swift file name: no live Swift file belongs in the Rust sources but through `port-words: ok`.
# This file, build output and non-text files are not searched.
port_word_hits() {
  local root=$1 dir=$2 pat=$PORT_PATTERN
  case $dir in rust | rust/*) pat="$pat|Swift([^_]|\$)|\\.swift\`" ;; esac
  [ -d "$root/$dir" ] || { echo "$dir: no such folder"; return 0; }
  # A folder with no text files would pass by checking nothing.
  [ -n "$(cd "$root" && grep -rIl --exclude-dir=target --exclude=port-words.test.sh -e '' "$dir" | head -n 1)" ] ||
    { echo "$dir: holds no text files to check"; return 0; }
  (cd "$root" && grep -rInE --exclude-dir=target --exclude=port-words.test.sh -e "$pat" "$dir" || true) |
    grep -v 'port-words: ok' || true
}

test_no_port_wording() {
  local root=${CATAV_ROOT:-$ROOT_DEFAULT} hits dir all=
  if [ -z "${CLEAN_DIRS// /}" ]; then
    echo "CLEAN_DIRS lists no folder: nothing would be checked"
    return 1
  fi
  for dir in $CLEAN_DIRS; do
    hits=$(port_word_hits "$root" "$dir")
    [ -z "$hits" ] || all="$all$hits"$'\n'
  done
  if [ -n "$all" ]; then
    printf '%s' "$all"
    echo "port wording found: say what the code does instead (a line that must name Swift for a present-day reason says why after \`port-words: ok\`)"
    return 1
  fi
}

# A fixture tree with one folder "clean" holding a file with the given line; prints the root.
port_words_fixture() {
  local root
  root=$(mktemp -d)
  mkdir -p "$root/clean"
  [ -z "${1-}" ] || printf '%s\n' "$1" >"$root/clean/a.rs"
  printf '%s' "$root"
}

test_guard_finds_port_wording_in_a_fixture() {
  local root rc=0
  root=$(port_words_fixture '// see Tasks 8-10 of the plan')
  CATAV_ROOT=$root CLEAN_DIRS=clean test_no_port_wording >/dev/null || rc=$?
  rm -rf "$root"
  [ "$rc" -ne 0 ]
}

test_guard_passes_a_clean_fixture() {
  local root
  root=$(port_words_fixture '// draws the cat')
  CATAV_ROOT=$root CLEAN_DIRS=clean test_no_port_wording >/dev/null
  rm -rf "$root"
}

test_guard_fails_when_no_folder_is_listed() {
  local root rc=0
  root=$(port_words_fixture '// draws the cat')
  CATAV_ROOT=$root CLEAN_DIRS= test_no_port_wording >/dev/null || rc=$?
  rm -rf "$root"
  [ "$rc" -ne 0 ]
}

test_guard_fails_when_a_folder_holds_no_text_files() {
  local root rc=0
  root=$(port_words_fixture '')
  CATAV_ROOT=$root CLEAN_DIRS=clean test_no_port_wording >/dev/null || rc=$?
  rm -rf "$root"
  [ "$rc" -ne 0 ]
}

# The folder name the Swift-under-rust/ checks use, spelled apart so the references test, which
# looks for repository paths in the scripts, doesn't take the fixtures' for real ones.
RUST_DIR=ru"st"

test_guard_allows_a_time_zone_named_swift_current() {
  local root
  root=$(mktemp -d)
  mkdir -p "$root/$RUST_DIR/zones"
  printf 'CA\t+5017-10750\tAmerica/Swift_Current\tCST\n' >"$root/$RUST_DIR/zones/zone.tab"
  CATAV_ROOT=$root CLEAN_DIRS=$RUST_DIR/zones test_no_port_wording >/dev/null
  rm -rf "$root"
}

test_guard_still_flags_swift_under_rust() {
  local root rc=0
  root=$(mktemp -d)
  mkdir -p "$root/$RUST_DIR/zones"
  printf '// as Swift does\n' >"$root/$RUST_DIR/zones/a.rs"
  CATAV_ROOT=$root CLEAN_DIRS=$RUST_DIR/zones test_no_port_wording >/dev/null || rc=$?
  rm -rf "$root"
  [ "$rc" -ne 0 ]
}

# A fixture folder $2 (under a new root) holding one file with line $3, checked as CLEAN_DIRS=$2.
# Prints the guard's output; the status is the guard's.
port_words_check() {
  local dir=$1 line=$2 root rc=0
  root=$(mktemp -d)
  mkdir -p "$root/$dir"
  printf '%s\n' "$line" >"$root/$dir/a.txt"
  CATAV_ROOT=$root CLEAN_DIRS=$dir test_no_port_wording || rc=$?
  rm -rf "$root"
  return "$rc"
}

test_guard_flags_a_swift_file_named_under_rust() {
  ! port_words_check "$RUST_DIR/x" '// as `KeyboardMonitor.swift` did' >/dev/null
}

test_guard_allows_a_live_swift_file_named_in_the_swift_folders() {
  port_words_check Catav 'The key reader lives in `KeyboardMonitor.swift`.' >/dev/null &&
    port_words_check scripts 'The icon is drawn by `scripts/make-icon.swift`.' >/dev/null
}

test_guard_flags_a_phase_number_at_the_end_of_a_sentence() {
  ! port_words_check "$RUST_DIR/x" '// Its drawing is phase 2.' >/dev/null &&
    ! port_words_check "$RUST_DIR/x" '// Done in phase 2b.' >/dev/null
}

test_guard_allows_an_animation_phase() {
  port_words_check "$RUST_DIR/x" '// the wave is at phase 0.5 of its cycle' >/dev/null
}

test_guard_allows_a_line_that_says_port_words_ok() {
  port_words_check "$RUST_DIR/x" '// the oracle `cg_refs.swift` (port-words: ok, a live script)' >/dev/null
}

test_guard_failure_names_the_escape_hatch() {
  local out rc=0
  out=$(port_words_check "$RUST_DIR/x" '// see Task 4') || rc=$?
  [ "$rc" -ne 0 ] && printf '%s' "$out" | grep -q 'port-words: ok'
}
