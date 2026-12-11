# Tests for scripts/perf-check.sh (sourced by run.sh).
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# mac_line SCENE SIZE TOTAL STEP APPLY DIFF S A D: one `mac` row as draw-bench prints it.
mac_line() {
  printf 'BENCH %-17s %3s mac    %9s µs/frame (step %6s + apply %6s + diff %6s)  allocs/frame %5s + %5s + %5s  CPU  0.03 %% at 30 fps\n' \
    "$1" "$2" "$3" "$4" "$5" "$6" "$7" "$8" "$9"
}

# write_run FILE [APPLY_IDLE240 [TOTAL_IDLE240 [APPLY_TYPING240 [DIFF_US_IDLE240]]]]: a run whose rows equal the baseline,
# with the named values changed.
write_run() {
  {
    echo "BENCH idle 240 app 12.0 µs/frame"
    mac_line idle 240 "${3:-9.1}" 1.5 5.4 "${5:-2.3}" 4 "${2:-115}" 0
    mac_line typing 240 20.0 3.0 10.0 7.0 9 "${4:-173}" 2
    mac_line idle 140 8.0 1.0 5.0 2.0 4 115 0
    mac_line typing 140 18.0 3.0 9.0 6.0 9 173 2
    mac_line asleep 240 7.0 1.0 4.0 2.0 3 110 0
  } >"$1"
}

# setup_work: makes a work dir W with the baseline and a fake bench that prints run-<n>.txt on its n-th call.
setup_work() {
  W=$(mktemp -d)
  cat >"$W/baseline.txt" <<'BASE'
# comment
idle 240 4 115 0
typing 240 9 173 2
idle 140 4 115 0
typing 140 9 173 2
asleep 240 3 110 0
BASE
  cat >"$W/bench.sh" <<BENCH
n=\$(cat "$W/count" 2>/dev/null || echo 0)
n=\$((n + 1))
echo "\$n" >"$W/count"
cat "$W/run-\$n.txt"
BENCH
}

# run_perf [ARGS]: runs the script on the fake bench; sets rc and out.
run_perf() {
  rc=0
  out=$(PERF_BASELINE="$W/baseline.txt" PERF_BENCH_CMD="bash $W/bench.sh" "$SCRIPTS/perf-check.sh" "$@" 2>&1) || rc=$?
}

test_perf_check_passes_at_the_baseline() {
  setup_work
  for i in 1 2 3 4 5; do write_run "$W/run-$i.txt"; done
  run_perf
  [ "$rc" -eq 0 ] || { echo "$out"; return 1; }
  case "$out" in *"within the baseline (5 runs)"*) ;; *) echo "$out"; return 1 ;; esac
}

test_perf_check_fails_above_the_baseline() {
  setup_work
  for i in 1 2 4 5; do write_run "$W/run-$i.txt"; done
  write_run "$W/run-3.txt" 116
  run_perf
  [ "$rc" -eq 1 ] || { echo "$out"; return 1; }
  case "$out" in *"FAIL idle 240"*116*115*) ;; *) echo "$out"; return 1 ;; esac
}

test_perf_check_reports_a_decrease() {
  setup_work
  for i in 1 2 3 4 5; do write_run "$W/run-$i.txt" 114; done
  run_perf
  [ "$rc" -eq 0 ] || { echo "$out"; return 1; }
  case "$out" in *"LOWER idle 240"*) ;; *) echo "$out"; return 1 ;; esac
}

test_perf_check_fails_without_mac_rows() {
  setup_work
  for i in 1 2 3 4 5; do echo "BENCH 600 frames, nothing else" >"$W/run-$i.txt"; done
  run_perf
  [ "$rc" -eq 1 ] || { echo "$out"; return 1; }
  case "$out" in *"no mac row for idle 240"*) ;; *) echo "$out"; return 1 ;; esac
}

test_perf_check_prints_the_median() {
  setup_work
  i=0
  for t in 9.0 9.5 8.0 12.0 10.0; do
    i=$((i + 1))
    write_run "$W/run-$i.txt" 115 "$t"
  done
  run_perf
  [ "$rc" -eq 0 ] || { echo "$out"; return 1; }
  case "$out" in *"µs/frame median 9.5"*) ;; *) echo "$out"; return 1 ;; esac
}

test_perf_check_prints_the_diff_median_across_ten() {
  setup_work
  i=0
  for d in 9.5 9.0 10.2 8.0 11.0; do
    i=$((i + 1))
    write_run "$W/run-$i.txt" 115 9.1 173 "$d"
  done
  run_perf
  [ "$rc" -eq 0 ] || { echo "$out"; return 1; }
  case "$out" in *"PERF idle 240"*"diff 9.5)"*) ;; *) echo "$out"; return 1 ;; esac
}

test_perf_check_records_the_baseline() {
  setup_work
  write_run "$W/run-1.txt"
  write_run "$W/run-2.txt" 115 9.1 175
  rc=0
  out=$(PERF_RUNS=2 PERF_BASELINE="$W/new.txt" PERF_BENCH_CMD="bash $W/bench.sh" "$SCRIPTS/perf-check.sh" --record 2>&1) || rc=$?
  [ "$rc" -eq 0 ] || { echo "$out"; return 1; }
  grep -qx 'typing 240 9 175 2' "$W/new.txt" || { cat "$W/new.txt"; return 1; }
  grep -qx 'idle 240 4 115 0' "$W/new.txt" || { cat "$W/new.txt"; return 1; }
}
