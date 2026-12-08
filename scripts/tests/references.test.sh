# Tests that what the repository names exists (sourced by run.sh): every scripts/, rust/ and docs/*.md
# path its docs, build files and sources mention, and every `make <target>` its docs and workflows
# tell people to run. CATAV_ROOT points at another tree (the tests' own fixtures), as for
# scripts/check-version.sh.
ROOT_DEFAULT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

# The files scanned, relative to $1, one per line: the docs, the Makefile, the workflows, the
# scripts and the sources. A listed file that isn't there is skipped, and so is this file, which
# names paths and targets only to test for them.
scanned_files() {
  (
    cd "$1"
    for f in README.md CONTRIBUTING.md docs/ARCHITECTURE.md Makefile; do
      [ -f "$f" ] && echo "$f"
    done
    for f in .github/workflows/*.yml scripts/*.py; do
      [ -f "$f" ] && echo "$f"
    done
    for d in scripts rust Catav MacShell; do
      [ -d "$d" ] || continue
      case $d in
        scripts) pat='*.sh' ;;
        rust) pat='*.rs' ;;
        *) pat='*.swift' ;;
      esac
      find "$d" \( -name target -o -name build -o -name dist -o -name .build \) -prune -o -type f -name "$pat" -print
    done
  ) | grep -vx scripts/tests/references.test.sh | sort
}

# "file:line: token" for each path a file names. The token runs over path characters; one with a
# glob, placeholder or variable in it ( * < $ { ) names no single path and is skipped, as are build
# outputs, and a trailing "." "/" or "-" is prose, not path.
named_paths() {
  local root=$1 file
  while IFS= read -r file; do
    { grep -nEo '(^|[^A-Za-z0-9_./-])((scripts|rust)/[A-Za-z0-9_./*<>${}-]+|docs/[A-Za-z0-9_./*<>${}-]+\.md)' "$root/$file" || true; } |
      while IFS= read -r hit; do
        local line=${hit%%:*} token=${hit#*:}
        token=${token##[!A-Za-z0-9_]}
        case $token in
          *'*'* | *'<'* | *'$'* | *'{'* | *'>'* | *'}'*) continue ;;
          rust/target/* | rust/target | rust/build/* | rust/dist/* | */build/* | */dist/*) continue ;;
        esac
        while :; do
          case $token in
            *[./-]) token=${token%?} ;;
            *) break ;;
          esac
        done
        case $token in */*) ;; *) continue ;; esac
        printf '%s:%s: %s\n' "$file" "$line" "$token"
      done
  done < <(scanned_files "$root")
}

test_every_named_path_exists() {
  local root=${CATAV_ROOT:-$ROOT_DEFAULT} missing=0 entry token checked=0
  [ -n "$(scanned_files "$root")" ] || { echo "nothing to check: no file to scan under $root"; return 1; }
  while IFS= read -r entry; do
    checked=$((checked + 1))
    token=${entry##*: }
    if [ ! -e "$root/$token" ]; then
      echo "${entry%%: *}: $token does not exist"
      missing=1
    fi
  done < <(named_paths "$root")
  [ "$checked" -gt 0 ] || { echo "nothing to check: no path named in the files scanned under $root"; return 1; }
  [ "$missing" -eq 0 ]
}

# "line:word" for each `make <word>` $1 gives as a command: inside backticks, or, in a workflow or a
# markdown code fence, starting the line (after "run:", "-", "$" or &&). "make a second" in prose is
# neither.
make_commands() {
  awk '
    /^```/ { fence = !fence }
    {
      rest = $0
      while (match(rest, /`make +[A-Za-z][A-Za-z0-9_-]*/)) {
        w = substr(rest, RSTART + 1, RLENGTH - 1)
        sub(/^make +/, "", w)
        print NR ":" w
        rest = substr(rest, RSTART + RLENGTH)
      }
      if ((fence || FILENAME ~ /\.yml$/) && match($0, /^[ \t]*(-[ \t]+)?(run:[ \t]+)?(\$[ \t]+)?(&&[ \t]+)?make +[A-Za-z][A-Za-z0-9_-]*/)) {
        w = substr($0, RSTART, RLENGTH)
        sub(/^.*make +/, "", w)
        print NR ":" w
      }
    }' "$1"
}

# Every `make <word>` the docs and workflows give as a command is a Makefile target.
test_every_make_target_named_exists() {
  local root=${CATAV_ROOT:-$ROOT_DEFAULT} missing=0 targets file hit line word checked=0
  targets=$(
    sed -nE 's/^([A-Za-z0-9_-]+):([^=]|$).*/\1/p' "$root/Makefile"
    sed -nE 's/^\.PHONY:(.*)/\1/p' "$root/Makefile" | tr ' ' '\n'
  )
  for file in README.md CONTRIBUTING.md docs/ARCHITECTURE.md "$root"/.github/workflows/*.yml; do
    file=${file#"$root"/}
    [ -f "$root/$file" ] || continue
    while IFS= read -r hit; do
      checked=$((checked + 1))
      line=${hit%%:*}
      word=${hit#*:}
      if ! printf '%s\n' "$targets" | grep -qxF -- "$word"; then
        echo "$file:$line: make $word is not a Makefile target"
        missing=1
      fi
    done < <(make_commands "$root/$file")
  done
  [ "$checked" -gt 0 ] || { echo "nothing to check: no make command in the docs and workflows under $root"; return 1; }
  [ "$missing" -eq 0 ]
}

# Each doc a newcomer copies commands from is held to the Makefile: a `make <word>` that isn't a
# target fails the check, in every one of them.
test_a_missing_make_target_fails_in_every_doc() {
  local doc root rc
  for doc in README.md CONTRIBUTING.md docs/ARCHITECTURE.md; do
    root=$(mktemp -d)
    mkdir -p "$root/docs"
    printf '.PHONY: test\ntest:\n\t@true\n' >"$root/Makefile"
    printf 'Run `make test`.\n' >"$root/README.md"
    printf 'Run `make nonesuch`.\n' >"$root/$doc"
    rc=0
    CATAV_ROOT=$root test_every_make_target_named_exists >/dev/null || rc=$?
    rm -rf "$root"
    [ "$rc" -ne 0 ] || { echo "$doc: make nonesuch passed the check"; return 1; }
  done
}

# The workflows are read from the root, wherever the check runs from: a `make <word>` that isn't a
# target fails the check there too, from any folder.
test_a_missing_make_target_in_a_workflow_fails_from_another_folder() {
  local root away rc=0
  root=$(mktemp -d)
  away=$(mktemp -d)
  mkdir -p "$root/.github/workflows"
  printf '.PHONY: test\ntest:\n\t@true\n' >"$root/Makefile"
  printf 'Run `make test`.\n' >"$root/README.md"
  printf 'jobs:\n  a:\n    steps:\n      - run: make nonesuch\n' >"$root/.github/workflows/ci.yml"
  (cd "$away" && CATAV_ROOT=$root test_every_make_target_named_exists >/dev/null) || rc=$?
  rm -rf "$root" "$away"
  [ "$rc" -ne 0 ]
}
