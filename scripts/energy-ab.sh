#!/bin/bash
# The Mac app's energy on the Rust core against the Swift app it replaces, measured in one
# session, interleaved preset by preset: the energy gate is read as Rust minus Swift, because the
# machine's load moves both (docs/superpowers/notes/2026-12-03-mac-energy.md).
#
#   scripts/energy-ab.sh                                  # two rounds of the gated presets
#   ROUNDS=3 PRESETS="idle typing" scripts/energy-ab.sh
#   BASE=91642f8 scripts/energy-ab.sh                     # Swift from another ref (default: the v1.0.0 tag)
#
# - Rust: this checkout's Release app, built as `make energy` builds it, into build/DerivedData.
# - Swift: BASE's tree (default the `v1.0.0` tag, the last release with the Swift engine; `main` has none
#   once the Swift cleanup merges), unpacked with `git archive` into a temporary directory
#   (no checkout or branch switch: the working tree's tracked files are never touched), given the
#   measurement-only `typing` patch below, and built Release there, signed the same way. SwiftPM's
#   checkouts are copied from build/DerivedData/SourcePackages when present, so the build
#   fetches nothing.
# - Each round runs every preset Rust then Swift: `Catav -CatavEnergyProbe <preset>`, 10 s of
#   warm-up then 30 s measured (`EnergyMeter`), each app alone, the display kept awake
#   (`caffeinate -d`). Each probe is launched by LaunchServices (`open -n -W`), as a person's app
#   is: at the default priority, whatever the shell running the script has (a background shell
#   may be niced). `uptime` is printed before each round and `top`'s busiest processes after it.
#
# Prints the probes' ENERGY lines as they come, then a table: app CPU (% of one core), Rust minus
# Swift, and WindowServer's CPU over the same 30 s. The temporary directory goes when the script
# ends, however it ends. Exits 1 when a build or a probe fails.
set -euo pipefail
cd "$(dirname "$0")/.."

ROUNDS=${ROUNDS:-2}
PRESETS=${PRESETS:-"idle asleep idle-christmas typing idle-newyear-waves"}
BASE=${BASE:-v1.0.0}
SIGN_ID=$( [ -f .catav-signing ] && cat .catav-signing || echo "-")
RUSTUP_BIN=${RUSTUP_BIN:-/opt/homebrew/opt/rustup/bin}
export PATH="$PATH:$RUSTUP_BIN"

WORK=$(mktemp -d "${TMPDIR:-/tmp}/catav-energy-ab.XXXXXX")
# SwiftPM leaves a lock file named after the derived data's path beside it, in TMPDIR.
trap 'rm -rf "$WORK"; rm -f "${TMPDIR:-/tmp}"/*"$(basename "$WORK")"*.lock' EXIT

build() { # <project dir> <derived data> <log> [xcodebuild flags…]
    local dir=$1 dd=$2 log=$3
    shift 3
    (cd "$dir" && xcodegen generate --quiet && xcodebuild -project Catav.xcodeproj \
        -derivedDataPath "$dd" -scheme Catav -configuration Release "$@" \
        CODE_SIGN_IDENTITY="$SIGN_ID" CODE_SIGN_STYLE=Manual build) > "$log" 2>&1 || {
        grep -E "error:" "$log" | head -20
        echo "** BUILD FAILED: $dir (log: $log) **"
        exit 1
    }
}

echo "Building Rust (this checkout) and Swift ($BASE: $(git rev-parse --short "$BASE"))…"
mkdir -p build
build . build/DerivedData build/energy-ab-rust.log
RUST="build/DerivedData/Build/Products/Release/Catav.app"

mkdir -p "$WORK/swift"
git archive "$BASE" | tar -x -C "$WORK/swift"
# Measurement-only: the Rust probe's `typing` preset on CatKit's CatView, the same text and pace
# (a key every 1/8 s, demo typing's own 0.13–0.24 s left as the default). Never committed.
(cd "$WORK/swift" && patch -s -p1) <<'PATCH'
--- a/CatKit/View/CatView.swift
+++ b/CatKit/View/CatView.swift
@@ -62,6 +62,8 @@
     }
     /// When set, the cat types this text on a loop (settings preview, onboarding).
     public var demoText: String? { didSet { demoQueue.removeAll(); nextDemoLoop = now + 0.8 } }
+    /// Measurement-only (scripts/energy-ab.sh): demo typing's time between key presses, as MacShell's.
+    public var demoKeyInterval: ClosedRange<TimeInterval> = 0.13...0.24
     /// When false the cat ignores the real mouse pointer (previews).
     public var tracksPointer = true
     public var onPurrChanged: ((Bool) -> Void)?
@@ -318,7 +320,7 @@
                 let s = String(ch)
                 demoQueue.append((at, KeyEvent(kind: .down, code: code, characters: s, time: at)))
                 demoQueue.append((at + 0.07, KeyEvent(kind: .up, code: code, characters: s, time: at + 0.07)))
-                at += Double.random(in: 0.13...0.24)
+                at += Double.random(in: demoKeyInterval)
             }
             demoQueue.sort { $0.at < $1.at }
             nextDemoLoop = at + 2.2
--- a/Catav/Debug/EnergyProbe.swift
+++ b/Catav/Debug/EnergyProbe.swift
@@ -32,6 +32,11 @@
         panel.contentView = view
         panel.orderFrontRegardless()
         view.receive(LocalTime(month: 12, day: 28, secondsIntoDay: 43200, southern: false))
+        // Measurement-only (scripts/energy-ab.sh): the Rust probe's `typing` preset, the same text and pace.
+        if preset == "typing" {
+            view.demoKeyInterval = (1.0 / 8)...(1.0 / 8)
+            view.demoText = String(repeating: "the quick brown fox jumps over the lazy dog ", count: 9)
+        }

         DispatchQueue.main.asyncAfter(deadline: .now() + warmUp) {
             let start = (cpu: ownCPU(), server: windowServerCPU(), wall: Date())
PATCH
OFFLINE=()
if [ -d build/DerivedData/SourcePackages ]; then
    mkdir -p "$WORK/dd"
    cp -R build/DerivedData/SourcePackages "$WORK/dd/"
    OFFLINE=(-disableAutomaticPackageResolution)
fi
build "$WORK/swift" "$WORK/dd" "$WORK/swift-build.log" ${OFFLINE[@]+"${OFFLINE[@]}"}
SWIFT="$WORK/dd/Build/Products/Release/Catav.app"

# The display stays awake until this script ends.
caffeinate -d -w $$ &

probe() { # <app> <preset>: the ENERGY line's app and WindowServer figures
    local line out="$WORK/probe.out"
    rm -f "$out"
    open -n -W --stdout "$out" --stderr /dev/null "$1" --args -CatavEnergyProbe "$2" &&
        line=$(grep ENERGY "$out") || {
        echo "** PROBE FAILED: $1 $2 **" >&2
        return 1
    }
    echo "  $line" >&2
    echo "$line" | sed -E 's/.* catav ([0-9.]+)% windowserver ([0-9.na\/]+)%?.*/\1 \2/'
}

ROWS=()
for round in $(seq 1 "$ROUNDS"); do
    echo "Round $round, $(date +%H:%M): $(uptime | sed 's/.*load averages*: //')"
    for p in $PRESETS; do
        r=$(probe "$RUST" "$p")
        s=$(probe "$SWIFT" "$p")
        ROWS+=("$p $round ${r%% *} ${s%% *} ${r##* } ${s##* }")
    done
    top -l 2 -s 2 -o cpu -n 8 -stats pid,command,cpu | tail -9
done

echo
echo "| Preset | Round | Rust | Swift | Rust − Swift | WindowServer, Rust / Swift |"
echo "|---|---|---|---|---|---|"
for row in "${ROWS[@]}"; do
    set -- $row
    printf "| %s | %s | %s | %s | %+.2f | %s / %s |\n" "$1" "$2" "$3" "$4" \
        "$(echo "$3 - $4" | bc -l)" "$5" "$6"
done
