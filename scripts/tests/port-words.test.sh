# Tests that the cleaned folders say what the code does, not how it was ported (sourced by run.sh):
# no mention of the Swift engine the core was ported from, its files or test targets, or the plan
# documents' numbering ("Task 4", "phase 2b", "Review Focus 3"). Animation phases ("phase 0.5") are fine.
# A line that must name Swift for a present-day reason says why after `port-words: ok`.
# The patterns are POSIX ERE with no \b, \w or lookarounds, so BSD grep (macOS) and GNU grep agree.
ROOT_DEFAULT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

# The folders held to it, relative to the repository root. Later clean-up tasks add theirs here.
CLEAN_DIRS="rust/catav-core"

PORT_PATTERN='CatKit|catsnap|matches_swift|MatchCatKit|Swift-identical|Review Focus|map §|spike §|Task [0-9]+|[Pp]hase [1-5][ab]?([^.0-9a-z]|$)|\.swift`'

# "file:line:text" of each line in folder $2 (under root $1) with port wording. Under rust/ the word
# Swift is port wording too. This file, build output and non-text files are not searched.
port_word_hits() {
  local root=$1 dir=$2 pat=$PORT_PATTERN
  case $dir in rust | rust/*) pat="$pat|Swift" ;; esac
  [ -d "$root/$dir" ] || { echo "$dir: no such folder"; return 0; }
  (cd "$root" && grep -rInE --exclude-dir=target --exclude=port-words.test.sh -e "$pat" "$dir" || true) |
    grep -v 'port-words: ok' || true
}

test_no_port_wording() {
  local root=${CATAV_ROOT:-$ROOT_DEFAULT} hits dir all=
  for dir in $CLEAN_DIRS; do
    hits=$(port_word_hits "$root" "$dir")
    [ -z "$hits" ] || all="$all$hits"$'\n'
  done
  if [ -n "$all" ]; then
    printf '%s' "$all"
    echo "port wording found: say what the code does instead"
    return 1
  fi
}
