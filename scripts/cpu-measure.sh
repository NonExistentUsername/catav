#!/usr/bin/env bash
# cpu-measure.sh: the CPU figures of the Windows and Linux cat, as medians over several probe runs.
#
#   scripts/cpu-measure.sh <catav-desktop>
#
# Runs `<catav-desktop> --probe <preset> --seconds <CPU_SECONDS>` CPU_RUNS times for each preset
# and reads two lines from each run: `ENERGY <preset> catav X%( cycles Y%)?` and
# `PROBE <preset> raster R%`. The run's figure is Y on Windows when `cycles` is printed (the OS's
# process times count in 15.6 ms ticks), else X; both are % of one core. A run that fails, or
# misses either line, fails the whole script.
#
# The raster share is wall-clock time around the raster call and the first figure is process CPU
# time, so on a busy machine raster is an upper bound and "the rest" a lower bound.
#
# Prints first `HOST <cpu model>` (Linux: the first `model name` of /proc/cpuinfo; Windows:
# $PROCESSOR_IDENTIFIER; else `HOST unknown`), then, per run, `RUN <os> <preset> <i>: cpu <fig>% raster <R>%`; per preset, the medians
# (the middle value; the mean of the middle two for an even count) as
#   LEDGER<TAB><date><TAB><rev><TAB><os><TAB><preset><TAB><median><TAB><raster>
# and a verdict line
#   CPU <os> <preset>: median m%, raster r%, the rest d%; target t% within|over; no-regression limit L% within|over
# The target is 3.00 for idle, 1.50 for asleep, 10.00 for typing (any other preset: none). The
# limit is the first ledger row for that os and preset, median x 1.1 + 0.2 (or "no baseline yet").
#
# To append the rows to the ledger:
#   scripts/cpu-measure.sh <catav-desktop> | tee cpu.txt
#   grep '^LEDGER' cpu.txt | cut -f2- >> scripts/baseline/cpu-ledger.tsv
#
# Environment:
#   CPU_PRESETS  the presets (idle asleep typing)
#   CPU_RUNS     runs per preset (5)
#   CPU_SECONDS  the measured seconds per run (30), after the probe's own 10 s warm-up
#   CPU_MODE     report (default; exit 0) or gate (exit 1 when a median is over its target)
#   CPU_OS       linux or windows (from uname -s: Linux, MINGW*/MSYS*/CYGWIN*)
#   CPU_LEDGER   the ledger (scripts/baseline/cpu-ledger.tsv)
#   CPU_HOST     the CPU model to print on the HOST line, instead of reading it from the machine
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
PRESETS=${CPU_PRESETS:-idle asleep typing}
RUNS=${CPU_RUNS:-5}
SECONDS_PER_RUN=${CPU_SECONDS:-30}
MODE=${CPU_MODE:-report}
LEDGER=${CPU_LEDGER:-$ROOT/scripts/baseline/cpu-ledger.tsv}

if [ "$#" -lt 1 ]; then
  echo "usage: cpu-measure.sh <catav-desktop>" >&2
  exit 2
fi
BIN=$1

OS=${CPU_OS:-}
if [ -z "$OS" ]; then
  case "$(uname -s)" in
    Linux) OS=linux ;;
    MINGW* | MSYS* | CYGWIN*) OS=windows ;;
    *)
      echo "the probe runs on Linux and Windows" >&2
      exit 2
      ;;
  esac
fi

case "$RUNS" in
  '' | *[!0-9]* | 0 | 0[0-9]*)
    echo "CPU_RUNS must be a positive integer, not '$RUNS'" >&2
    exit 2
    ;;
esac
if [ -z "$(printf '%s' "$PRESETS" | tr -d '[:space:]')" ]; then
  echo "CPU_PRESETS must name at least one preset" >&2
  exit 2
fi

HOST=${CPU_HOST:-}
if [ -z "$HOST" ]; then
  case "$OS" in
    linux) HOST=$(awk -F': *' '/^model name/ { print $2; exit }' /proc/cpuinfo 2>/dev/null || true) ;;
    windows) HOST=${PROCESSOR_IDENTIFIER:-} ;;
  esac
fi
echo "HOST ${HOST:-unknown}"

DATE=$(date -u +%Y-%m-%d)
REV=$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)
if [ -n "$(git -C "$ROOT" status --porcelain 2>/dev/null)" ]; then REV="$REV-dirty"; fi

# median <numbers...>: the middle value, or the mean of the middle two.
median() {
  printf '%s\n' "$@" | sort -n | awk '{v[NR]=$1} END {
    if (NR % 2) printf "%.2f", v[(NR + 1) / 2]; else printf "%.2f", (v[NR / 2] + v[NR / 2 + 1]) / 2 }'
}

target_of() {
  case "$1" in
    idle) echo 3.00 ;;
    asleep) echo 1.50 ;;
    typing) echo 10.00 ;;
    *) echo none ;;
  esac
}

# within <value> <limit>: "within" or "over".
within() {
  awk -v v="$1" -v l="$2" 'BEGIN { print (v + 0 <= l + 0 + 1e-9) ? "within" : "over" }'
}

failed=0
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

for preset in $PRESETS; do
  cpus=""
  rasters=""
  i=1
  while [ "$i" -le "$RUNS" ]; do
    log=$tmp/$preset-$i.log
    rc=0
    "$BIN" --probe "$preset" --seconds "$SECONDS_PER_RUN" >"$log" 2>&1 || rc=$?
    energy=$(grep "^ENERGY $preset catav " "$log" | head -n 1 || true)
    raster=$(grep "^PROBE $preset raster " "$log" | head -n 1 || true)
    why=""
    if [ "$rc" -ne 0 ]; then
      why="the probe exited with $rc"
    elif ! printf '%s\n' "$energy" | grep -Eq "^ENERGY $preset catav [0-9.]+%( cycles [0-9.]+%)?$"; then
      why="no ENERGY line"
    elif ! printf '%s\n' "$raster" | grep -Eq "^PROBE $preset raster [0-9.]+%$"; then
      why="no PROBE raster line"
    fi
    if [ -n "$why" ]; then
      echo "FAIL $preset run $i: $why" >&2
      tail -n 20 "$log" >&2
      exit 1
    fi
    fig=$(printf '%s\n' "$energy" | sed -E 's/^ENERGY [^ ]+ catav ([0-9.]+)%.*/\1/')
    if [ "$OS" = windows ]; then
      cyc=$(printf '%s\n' "$energy" | sed -n -E 's/.* cycles ([0-9.]+)%$/\1/p')
      if [ -n "$cyc" ]; then fig=$cyc; fi
    fi
    r=$(printf '%s\n' "$raster" | sed -E 's/^PROBE [^ ]+ raster ([0-9.]+)%$/\1/')
    printf 'RUN %s %s %s: cpu %.2f%% raster %.2f%%\n' "$OS" "$preset" "$i" "$fig" "$r"
    cpus="$cpus $fig"
    rasters="$rasters $r"
    i=$((i + 1))
  done

  # shellcheck disable=SC2086
  m=$(median $cpus)
  # shellcheck disable=SC2086
  r=$(median $rasters)
  printf 'LEDGER\t%s\t%s\t%s\t%s\t%s\t%s\n' "$DATE" "$REV" "$OS" "$preset" "$m" "$r"

  rest=$(awk -v m="$m" -v r="$r" 'BEGIN { printf "%.2f", m - r }')
  target=$(target_of "$preset")
  if [ "$target" = none ]; then
    tverdict="target none"
  else
    verdict=$(within "$m" "$target")
    tverdict="target $target% $verdict"
    if [ "$verdict" = over ]; then failed=1; fi
  fi
  base=""
  if [ -f "$LEDGER" ]; then
    base=$(awk -F'\t' -v os="$OS" -v p="$preset" 'NR > 1 && $3 == os && $4 == p { print $5; exit }' "$LEDGER")
  fi
  if [ -z "$base" ]; then
    limit="no-regression limit: no baseline yet"
  else
    lim=$(awk -v b="$base" 'BEGIN { printf "%.2f", b * 1.1 + 0.2 }')
    limit="no-regression limit $lim% $(within "$m" "$lim")"
  fi
  echo "CPU $OS $preset: median $m%, raster $r%, the rest $rest%; $tverdict; $limit"
  if [ "$MODE" = gate ] && [ "$tverdict" != "${tverdict%over}" ]; then
    echo "FAIL $preset: median $m% is over its target" >&2
  fi
done

if [ "$MODE" = gate ] && [ "$failed" -ne 0 ]; then
  echo "FAIL: a median is over its target" >&2
  exit 1
fi
