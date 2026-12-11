# Tests for scripts/cpu-measure.sh (sourced by run.sh).
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# fake_probe: makes W with a fake catav-desktop that, for `--probe <p>`, counts the call in
# $W/<p>.count and prints the lines of $W/<p>-<n>.txt.
fake_probe() {
  W=$(mktemp -d)
  cat >"$W/catav-desktop" <<'F'
#!/usr/bin/env bash
W=$(dirname "$0")
[ "$1" = "--probe" ] || exit 9
p=$2
n=$(( $(cat "$W/$p.count" 2>/dev/null || echo 0) + 1 ))
echo "$n" >"$W/$p.count"
cat "$W/$p-$n.txt"
F
  chmod +x "$W/catav-desktop"
}

# runs <preset> <cpu-line-figure ...>: writes the runs' outputs, "ENERGY <p> catav <fig>%" with
# the raster figures from $RASTERS.
runs() {
  local p=$1 n=0 r
  shift
  for fig in "$@"; do
    n=$((n + 1))
    r=$(echo "$RASTERS" | awk -v n=$n '{print $n}')
    printf 'ENERGY %s catav %s%%\nPROBE %s raster %s%%\n' "$p" "$fig" "$p" "$r" >"$W/$p-$n.txt"
  done
}

measure() {
  CPU_OS=${CPU_OS:-linux} CPU_PRESETS=idle CPU_SECONDS=1 CPU_LEDGER="$W/ledger.tsv" \
    "$SCRIPTS/cpu-measure.sh" "$W/catav-desktop"
}

test_cpu_measure_takes_the_median_of_five_runs() {
  fake_probe
  RASTERS="1 1 2 2 2"
  runs idle 5 1 3 2 4
  measure >"$W/out.txt"
  [ "$(grep -c '^RUN linux idle' "$W/out.txt")" = 5 ]
  grep -q '^RUN linux idle 1: cpu 5.00% raster 1.00%$' "$W/out.txt"
  row=$(grep '^LEDGER' "$W/out.txt")
  [ "$(printf '%s\n' "$row" | awk -F'\t' '{print NF}')" = 7 ]
  [ "$(printf '%s\n' "$row" | awk -F'\t' '{print $1, $4, $5, $6, $7}')" = "LEDGER linux idle 3.00 2.00" ]
}

test_cpu_measure_reads_cycles_on_windows() {
  fake_probe
  for n in 1 2 3 4 5; do
    printf 'ENERGY idle catav 2.10%% cycles 3.40%%\nPROBE idle raster 1.00%%\n' >"$W/idle-$n.txt"
  done
  CPU_OS=windows measure >"$W/out.txt"
  [ "$(grep '^LEDGER' "$W/out.txt" | awk -F'\t' '{print $4, $6}')" = "windows 3.40" ]
}

test_cpu_measure_fails_when_a_run_prints_no_energy_line() {
  fake_probe
  RASTERS="1 1 1 1 1"
  runs idle 1 1 1 1 1
  printf 'PROBE idle raster 1.00%%\n' >"$W/idle-2.txt"
  local rc=0
  measure >"$W/out.txt" 2>&1 || rc=$?
  [ "$rc" = 1 ]
  grep -q 'FAIL idle run 2' "$W/out.txt"
}

test_cpu_measure_fails_when_a_run_prints_no_raster_line() {
  fake_probe
  RASTERS="1 1 1 1 1"
  runs idle 1 1 1 1 1
  printf 'ENERGY idle catav 1.00%%\n' >"$W/idle-3.txt"
  local rc=0
  measure >"$W/out.txt" 2>&1 || rc=$?
  [ "$rc" = 1 ]
  grep -q 'FAIL idle run 3' "$W/out.txt"
}

test_cpu_measure_gate_fails_above_a_target() {
  fake_probe
  RASTERS="1 1 1 1 1"
  runs idle 3.5 3.5 3.5 3.5 3.5
  local rc=0
  CPU_MODE=gate measure >"$W/out.txt" 2>&1 || rc=$?
  [ "$rc" = 1 ]
  grep -q 'FAIL.*over its target' "$W/out.txt"
  rm -f "$W/idle.count"
  CPU_MODE=report measure >"$W/out.txt" 2>&1
  grep -q 'target 3.00% over' "$W/out.txt"
}

test_cpu_measure_compares_with_the_first_ledger_row() {
  fake_probe
  printf 'date\trev\tos\tpreset\tmedian\traster\n2026-01-01\tabc\tlinux\tidle\t4.00\t3.00\n2026-01-02\tdef\tlinux\tidle\t9.00\t3.00\n' >"$W/ledger.tsv"
  RASTERS="1 1 1 1 1"
  runs idle 4.5 4.5 4.5 4.5 4.5
  rm -f "$W/idle.count"
  measure >"$W/out.txt"
  grep -q 'no-regression limit 4.60% within' "$W/out.txt"
  runs idle 4.7 4.7 4.7 4.7 4.7
  rm -f "$W/idle.count"
  measure >"$W/out.txt"
  grep -q 'no-regression limit 4.60% over' "$W/out.txt"
}

test_cpu_measure_needs_a_program() {
  local rc=0
  CPU_OS=linux "$SCRIPTS/cpu-measure.sh" >/dev/null 2>&1 || rc=$?
  [ "$rc" = 2 ]
}

test_cpu_measure_prints_the_host_first() {
  fake_probe
  RASTERS="1 1 1 1 1"
  runs idle 1 1 1 1 1
  CPU_HOST="Test CPU @ 3GHz" measure >"$W/out.txt"
  [ "$(head -n 1 "$W/out.txt")" = "HOST Test CPU @ 3GHz" ]
  rm -f "$W/idle.count"
  CPU_HOST= PROCESSOR_IDENTIFIER= CPU_OS=windows measure >"$W/out.txt"
  [ "$(head -n 1 "$W/out.txt")" = "HOST unknown" ]
}

test_cpu_measure_rejects_a_bad_run_count_or_no_presets() {
  fake_probe
  local rc runs
  for runs in 0 -1 abc 2.5 007; do
    rc=0
    CPU_RUNS="$runs" measure >"$W/out.txt" 2>&1 || rc=$?
    [ "$rc" = 2 ] || { echo "CPU_RUNS='$runs' exited $rc"; return 1; }
    grep -q 'CPU_RUNS must be a positive integer' "$W/out.txt"
  done
  rc=0
  CPU_OS=linux CPU_PRESETS=" " CPU_LEDGER="$W/ledger.tsv" "$SCRIPTS/cpu-measure.sh" "$W/catav-desktop" >"$W/out.txt" 2>&1 || rc=$?
  [ "$rc" = 2 ]
  grep -q 'CPU_PRESETS must name' "$W/out.txt"
}
