#!/bin/bash
# Fails when anything outside docs/ still points at the deleted Swift engine (CatKit, CatKitTests,
# catsnap) or at the make targets retired with it (snap-parity, snap-review, bench).
#
# It matches paths, targets and imports, not the bare word: a comment naming CatKit as provenance
# ("as CatKit's StatsStore did", "ported from CatKitTests/FooTests.swift") is history and passes.
# So the comment of each line (from `//`, or from `#` in scripts, Makefile, yml, toml, txt) is
# dropped, and what is left must not contain `CatKit/`, `CatKitTests`, `import CatKit`, or `catsnap`
# (as a word in scripts, Makefile, project.yml, workflows; as `catsnap/` in Swift and Rust code).
# `make snap-parity`, `make snap-review` and `make bench` are matched everywhere, comments
# included, and README.md is read whole (it is prose, not comments).
#
# Scanned: Makefile, project.yml, README.md, scripts/, .github/, Swift sources, rust/**/*.{rs,toml,
# txt,sh}. (The diff headers in energy-ab.sh's patch of the v1.0.0 checkout are allowed.)
# Not scanned: docs/, rust/PORTING.md (history), .superpowers/, build/, rust/target/, .git/.
# `make test` runs it.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2

SELF=scripts/check-no-swift-engine.sh
TARGETS='make (snap-parity|snap-review|bench)([^-[:alnum:]]|$)'
files=$(git ls-files -co --exclude-standard -- . \
  ':!docs' ':!.superpowers' ':!build' ':!rust/target' ':!Catav.xcodeproj' ':!rust/PORTING.md' \
  | grep -vx "$SELF" \
  | grep -E '(^Makefile$|^project\.yml$|^README\.md$|^scripts/|^\.github/|\.swift$|^rust/.*\.(rs|toml|txt|sh)$)')

scan() {
  local f=$1 strip word
  case "$f" in
    *.swift|*.rs) strip='//.*$'; word='catsnap/' ;;
    README.md)    strip='^$'; word='catsnap' ;;
    *)            strip='(^|[[:space:]])#.*$'; word='catsnap' ;;
  esac
  awk -v f="$f" -v strip="$strip" -v word="$word" -v targets="$TARGETS" '
    { line = $0; code = $0; sub(strip, "", code)
      # energy-ab.sh patches the v1.0.0 checkout, where CatKit still exists.
      if (f == "scripts/energy-ab.sh" && line ~ /^(---|\+\+\+) [ab]\/CatKit\//) next
      if (f == "README.md") code = line
      if (code ~ "CatKit/|CatKitTests|import CatKit" || code ~ word || line ~ targets)
        printf "%s:%d:%s\n", f, NR, line }' "$f"
}
hits=$(for f in $files; do [ -f "$f" ] && scan "$f"; done)

if [ -n "$hits" ]; then
  echo "$hits"
  echo "** the Swift engine is deleted: these still refer to it **"
  exit 1
fi
echo "no references to the deleted Swift engine"
