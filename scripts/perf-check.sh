#!/usr/bin/env bash
# perf-check.sh: holds the Mac path's allocations per frame to a recorded baseline.
#
# Runs draw-bench PERF_RUNS times and reads its `mac` rows (idle, typing and asleep). Per scene and
# size it takes the largest step, apply and diff allocation counts over the runs; any count above
# the baseline fails the check. The µs/frame values (medians over the runs) are printed, never gated.
# A count below the baseline is reported as LOWER and passes: record it with --record, in the commit
# that lowered it.
#
#   scripts/perf-check.sh            compare against the baseline
#   scripts/perf-check.sh --record   rewrite the baseline from the maxima of this run
#
# Environment:
#   PERF_RUNS       bench runs (5)
#   PERF_BASELINE   the baseline file (rust/catav-draw/benches/perf-baseline.txt)
#   PERF_BENCH_CMD  the command that prints the bench's rows, run with bash -c
#                   (cd rust && CATAV_BENCH=1 CATAV_BENCH_MAC=1 CATAV_BENCH_ONLY=idle,typing,asleep
#                   cargo test --release -q -p catav-draw --test render -- --nocapture)
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
RUNS=${PERF_RUNS:-5}
BASELINE=${PERF_BASELINE:-$ROOT/rust/catav-draw/benches/perf-baseline.txt}
BENCH_CMD=${PERF_BENCH_CMD:-"cd '$ROOT/rust' && CATAV_BENCH=1 CATAV_BENCH_MAC=1 CATAV_BENCH_ONLY=idle,typing,asleep cargo test --release -q -p catav-draw --test render -- --nocapture"}

mode=check
case "${1:-}" in
  "") ;;
  --record) mode=record ;;
  *) echo "usage: perf-check.sh [--record]" >&2; exit 2 ;;
esac

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

i=1
while [ "$i" -le "$RUNS" ]; do
  if ! bash -c "$BENCH_CMD" >"$tmp/run-$i.txt" 2>"$tmp/err-$i.txt"; then
    echo "draw-bench failed (run $i)"
    cat "$tmp/err-$i.txt" >&2
    echo "perf-check: FAILED"
    exit 1
  fi
  i=$((i + 1))
done

runfiles=""
i=1
while [ "$i" -le "$RUNS" ]; do
  runfiles="$runfiles $tmp/run-$i.txt"
  i=$((i + 1))
done

# Fields of a `mac` row: 2 scene, 3 size, 5 total, 8 step, 11 apply, 14 diff (with a trailing ")"),
# 16, 18, 20 the allocation counts.
AWK_COMMON='
function median(key, n,   a, i, j, t, m) {
  m = 0
  for (i = 1; i <= n; i++) if ((key SUBSEP i) in v) { m++; a[m] = v[key, i] }
  for (i = 2; i <= m; i++) { t = a[i]; for (j = i - 1; j >= 1 && a[j] > t; j--) a[j + 1] = a[j]; a[j + 1] = t }
  if (m == 0) return 0
  return (m % 2) ? a[(m + 1) / 2] : (a[m / 2] + a[m / 2 + 1]) / 2
}
'
AWK_PARSE='
$1 == "BENCH" && $4 == "mac" {
  key = $2 " " $3
  if (!(key in seen)) { seen[key] = 1; order[++rows] = key }
  run = ++count[FILENAME]
  r = FILENAME
  got[key, r] = 1
  total[key, r] = $5 + 0; step[key, r] = $8 + 0; apply[key, r] = $11 + 0; d = $14; sub(/\)/, "", d); diff[key, r] = d + 0
  for (k = 0; k < 3; k++) { n = $(16 + 2 * k) + 0; if (n > mx[key, k]) mx[key, k] = n; }
}
'

if [ "$mode" = record ]; then
  # shellcheck disable=SC2086
  awk "$AWK_PARSE"'
    END {
      print "# make perf-check (scripts/perf-check.sh): the most allocations per frame draw-bench'"'"'s `mac` rows may"
      print "# show (step, apply, diff) for idle, typing and asleep over five runs. A run above any number fails;"
      print "# a decrease is written here with scripts/perf-check.sh --record, in the commit that made it."
      for (i = 1; i <= rows; i++) { key = order[i]; print key, mx[key, 0] + 0, mx[key, 1] + 0, mx[key, 2] + 0 }
    }' $runfiles >"$tmp/new.txt"
  if ! grep -qv '^#' "$tmp/new.txt"; then
    echo "no mac rows in the bench output"
    echo "perf-check: FAILED"
    exit 1
  fi
  cp "$tmp/new.txt" "$BASELINE"
  echo "perf-check: wrote $BASELINE"
  exit 0
fi

# shellcheck disable=SC2086
awk -v runs="$RUNS" -v tmp="$tmp" -v basefile="$BASELINE" "$AWK_COMMON"'
BEGIN {
  while ((getline line < basefile) > 0) {
    if (line ~ /^[ \t]*#/ || line ~ /^[ \t]*$/) continue
    split(line, f, " ")
    key = f[1] " " f[2]
    base[key] = 1; bs[key] = f[3]; ba[key] = f[4]; bd[key] = f[5]
    border[++brows] = key
  }
  close(basefile)
  fails = 0
}
'"$AWK_PARSE"'
END {
  for (i = 1; i <= rows; i++) if (!(order[i] in base)) { print order[i] " isn'"'"'t in the baseline"; fails++ }
  for (b = 1; b <= brows; b++) {
    key = border[b]
    missing = 0
    nruns = 0
    for (r = 1; r <= runs; r++) {
      rf = tmp "/run-" r ".txt"
      if (!((key, rf) in got)) { print "no mac row for " key " in run " r; fails++; missing = 1 }
      else { nruns++; v[key "|t", nruns] = total[key, rf]; v[key "|s", nruns] = step[key, rf]; v[key "|a", nruns] = apply[key, rf]; v[key "|d", nruns] = diff[key, rf] }
    }
    if (missing) continue
    s = mx[key, 0] + 0; a = mx[key, 1] + 0; d = mx[key, 2] + 0
    printf "PERF %s: allocs/frame %d + %d + %d (baseline %d + %d + %d); µs/frame median %.1f (step %.1f + apply %.1f + diff %.1f)\n", \
      key, s, a, d, bs[key], ba[key], bd[key], median(key "|t", nruns), median(key "|s", nruns), median(key "|a", nruns), median(key "|d", nruns)
    if (s > bs[key] || a > ba[key] || d > bd[key]) {
      printf "FAIL %s: allocs/frame %d + %d + %d, baseline %d + %d + %d\n", key, s, a, d, bs[key], ba[key], bd[key]
      fails++
    } else if (s < bs[key] || a < ba[key] || d < bd[key]) {
      printf "LOWER %s: allocs/frame %d + %d + %d, baseline %d + %d + %d (run scripts/perf-check.sh --record and commit the baseline with the change)\n", key, s, a, d, bs[key], ba[key], bd[key]
    }
  }
  if (fails > 0) { print "perf-check: FAILED"; exit 1 }
  print "perf-check: allocations within the baseline (" runs " runs)"
}' $runfiles
