#!/bin/bash
# The desktop cat's smoke run on Linux, under an X server (CI and Docker: xvfb-run): the CPU
# probe for a few seconds, then checks that the cat's window had a 32-bit ARGB visual (xwininfo),
# never takes the keyboard focus (WM_HINTS input False, xprop), that every frame was shown, that
# the key reader reported what it can read (no keyboard is readable on a server: that's fine),
# with the text from the X server's keymap, that the password watcher said whether it can tell
# password fields (without a session's accessibility bus it can't: that's fine too), that the
# senses ticked (the idle time from some source, the keyboard's at least), that the tray came up
# or said why not (no session bus: fine), and that the screenshot it read back from the server
# shows the cat.
#
# Then Settings (`--open settings`): opened as the cat starts, shown (mapped, WM_CLASS "catav",
# "Catav"), each of its tabs shown in turn through the warm-up and saved to
# <out>-settings-<tab>.png (general, cat, behavior, privacy, about), its last frame saved to
# <out>-settings.png, then closed as the measurement starts. The cat must go on at 20 fps with
# every frame shown: a closed window's late events must not reach it (the cat would read them as
# its own close, and quit).
#
# Then the statistics window (`--open stats`): the popover, opened as the cat starts beside it
# (no tray here to put it by), shown and saved to <out>-stats.png, closed as the measurement
# starts; the cat goes on at 20 fps after it.
#
# Then the first-run window, twice: `--open welcome` as the probe's window (shown, saved to
# <out>-welcome.png, closed as the measurement starts; the cat goes on at 20 fps), and the app
# itself on an empty config folder: the window "Welcome to Catav" comes up, and, quit without
# Start, comes up again at the next launch with nothing saved.
#
#   xvfb-run -a -s "-screen 0 1920x1080x24" scripts/desktop-smoke.sh <catav-desktop> [out.png] [preset]
set -euo pipefail

BIN=${1:?usage: desktop-smoke.sh <catav-desktop> [out.png] [preset]}
OUT=${2:-out.png}
PRESET=${3:-idle}
LOG=$(mktemp)
LOG2=$(mktemp)
trap 'rm -f "$LOG" "$LOG2"' EXIT

"$BIN" --probe "$PRESET" --seconds 5 --screenshot "$OUT" >"$LOG" 2>&1 &
PID=$!

# The probe names its window as soon as it is up ("PROBE idle window 0x…, depth 32, …").
ID=""
for _ in $(seq 1 100); do
  ID=$(sed -n 's/^PROBE [a-z-]* window \(0x[0-9a-f]*\),.*/\1/p' "$LOG" | head -n 1)
  [ -n "$ID" ] && break
  kill -0 "$PID" 2>/dev/null || break
  sleep 0.1
done
if [ -z "$ID" ]; then
  cat "$LOG"
  echo "FAIL: the cat's window didn't come up"
  exit 1
fi

INFO=$(xwininfo -id "$ID")
echo "$INFO" | grep -E "Depth|Visual Class|Width|Height|Absolute"
if ! echo "$INFO" | grep -q "Depth: 32" || ! echo "$INFO" | grep -q "Visual Class: TrueColor"; then
  echo "FAIL: the cat's window isn't on a 32-bit ARGB (TrueColor) visual"
  exit 1
fi
HINTS=$(xprop -id "$ID" WM_HINTS)
echo "$HINTS"
if ! echo "$HINTS" | grep -q "Client accepts input or input focus: False"; then
  echo "FAIL: the cat's window would take the keyboard focus (WM_HINTS input isn't False)"
  exit 1
fi

rc=0
wait "$PID" || rc=$?
cat "$LOG"
[ "$rc" = 0 ] || { echo "FAIL: catav-desktop exited with $rc"; exit 1; }
grep -q "present failures 0," "$LOG" || { echo "FAIL: frames failed to show"; exit 1; }
grep -Eq "^ENERGY $PRESET catav [0-9.]+%( cycles [0-9.]+%)?$" "$LOG" || { echo "FAIL: no ENERGY line"; exit 1; }
KEYS=$(grep -E "^PROBE $PRESET keys: " "$LOG" || true)
echo "$KEYS" | grep -Eq "^PROBE $PRESET keys: (keyboards read|no keyboard found|keyboards not readable), [0-9]+ key events read, text from the X server$" \
  || { echo "FAIL: the key reader didn't report, or the keymap isn't the X server's (${KEYS:-no keys line})"; exit 1; }
PASSWORD=$(grep -E "^PROBE $PRESET password fields: " "$LOG" || true)
echo "$PASSWORD" | grep -Eq "^PROBE $PRESET password fields: (watched|not detectable), [0-9]+ focus changes, [0-9]+ lock changes$" \
  || { echo "FAIL: the password watcher didn't report (${PASSWORD:-no password line})"; exit 1; }
SENSES=$(grep -E "^PROBE $PRESET senses: " "$LOG" || true)
echo "$SENSES" | grep -Eq "^PROBE $PRESET senses: [1-9][0-9]* ticks, idle from (Mutter|XScreenSaver|ScreenSaver|keyboard), zone city (known|unknown)$" \
  || { echo "FAIL: the senses didn't tick (${SENSES:-no senses line})"; exit 1; }
TRAY=$(grep -E "^PROBE $PRESET tray: " "$LOG" || true)
echo "$TRAY" | grep -Eq "^PROBE $PRESET tray: (up|none \(.*\))$" \
  || { echo "FAIL: the tray didn't report (${TRAY:-no tray line})"; exit 1; }
VISIBLE=$(sed -n 's/^SCREENSHOT .* \([0-9]*\) visible px$/\1/p' "$LOG")
if [ "${VISIBLE:-0}" -lt 1000 ]; then
  echo "FAIL: the screenshot shows no cat (${VISIBLE:-no} visible pixels)"
  exit 1
fi
if [ "$(head -c 8 "$OUT" | od -An -tx1 | tr -d ' \n')" != "89504e470d0a1a0a" ]; then
  echo "FAIL: $OUT isn't a PNG"
  exit 1
fi
echo "OK: 32-bit ARGB window, $VISIBLE visible pixels in $OUT"

# Settings, opened and closed under the cat.
SETTINGS_PNG="${OUT%.png}-settings.png"
"$BIN" --probe idle --seconds 3 --screenshot "$OUT" --open settings >"$LOG2" 2>&1 &
PID=$!
SID=""
for _ in $(seq 1 100); do
  SID=$(sed -n 's/^PROBE settings window \(0x[0-9a-f]*\),.*/\1/p' "$LOG2" | head -n 1)
  [ -n "$SID" ] && break
  kill -0 "$PID" 2>/dev/null || break
  sleep 0.1
done
if [ -z "$SID" ]; then
  cat "$LOG2"
  echo "FAIL: the Settings window didn't open"
  exit 1
fi
sleep 1
SINFO=$(xwininfo -id "$SID")
echo "$SINFO" | grep -E "Map State|Width|Height"
echo "$SINFO" | grep -q "Map State: IsViewable" || { echo "FAIL: the Settings window isn't shown"; exit 1; }
SCLASS=$(xprop -id "$SID" WM_CLASS)
echo "$SCLASS"
echo "$SCLASS" | grep -q 'WM_CLASS(STRING) = "catav", "Catav"' || { echo "FAIL: the Settings window's WM_CLASS"; exit 1; }
rc=0
wait "$PID" || rc=$?
cat "$LOG2"
[ "$rc" = 0 ] || { echo "FAIL: catav-desktop exited with $rc after Settings"; exit 1; }
grep -q "^PROBE settings closed, " "$LOG2" || { echo "FAIL: Settings wasn't closed"; exit 1; }
grep -q "present failures 0," "$LOG2" || { echo "FAIL: frames failed to show after Settings"; exit 1; }
FPS=$(sed -n 's/^PROBE idle frames [0-9]* (\([0-9.]*\) fps).*/\1/p' "$LOG2")
awk -v f="${FPS:-0}" 'BEGIN { exit !(f >= 19 && f <= 21) }' || { echo "FAIL: the cat at ${FPS:-no} fps after Settings, not 20"; exit 1; }
grep -q "^SCREENSHOT $SETTINGS_PNG [0-9]*x[0-9]*, settings$" "$LOG2" || { echo "FAIL: no Settings screenshot"; exit 1; }
if [ "$(head -c 8 "$SETTINGS_PNG" | od -An -tx1 | tr -d ' \n')" != "89504e470d0a1a0a" ]; then
  echo "FAIL: $SETTINGS_PNG isn't a PNG"
  exit 1
fi
for TAB in general cat behavior privacy about; do
  TAB_PNG="${OUT%.png}-settings-$TAB.png"
  grep -q "^SCREENSHOT $TAB_PNG [0-9]*x[0-9]*, settings-$TAB$" "$LOG2" || { echo "FAIL: no screenshot of Settings' $TAB tab"; exit 1; }
  if [ "$(head -c 8 "$TAB_PNG" | od -An -tx1 | tr -d ' \n')" != "89504e470d0a1a0a" ]; then
    echo "FAIL: $TAB_PNG isn't a PNG"
    exit 1
  fi
done
VISIBLE=$(sed -n 's/^SCREENSHOT .* \([0-9]*\) visible px$/\1/p' "$LOG2")
[ "${VISIBLE:-0}" -ge 1000 ] || { echo "FAIL: no cat after Settings (${VISIBLE:-no} visible pixels)"; exit 1; }
echo "OK: Settings opened, every tab shown and closed; the cat at $FPS fps after it; $SETTINGS_PNG and its tabs"

# The statistics window, opened and closed under the cat.
STATS_PNG="${OUT%.png}-stats.png"
"$BIN" --probe idle --seconds 3 --screenshot "$OUT" --open stats >"$LOG2" 2>&1 &
PID=$!
STID=""
for _ in $(seq 1 100); do
  STID=$(sed -n 's/^PROBE stats window \(0x[0-9a-f]*\),.*/\1/p' "$LOG2" | head -n 1)
  [ -n "$STID" ] && break
  kill -0 "$PID" 2>/dev/null || break
  sleep 0.1
done
if [ -z "$STID" ]; then
  cat "$LOG2"
  echo "FAIL: the statistics window didn't open"
  exit 1
fi
sleep 1
TINFO=$(xwininfo -id "$STID")
echo "$TINFO" | grep -E "Map State|Width|Height"
echo "$TINFO" | grep -q "Map State: IsViewable" || { echo "FAIL: the statistics window isn't shown"; exit 1; }
rc=0
wait "$PID" || rc=$?
cat "$LOG2"
[ "$rc" = 0 ] || { echo "FAIL: catav-desktop exited with $rc after the statistics window"; exit 1; }
grep -q "^PROBE stats closed, " "$LOG2" || { echo "FAIL: the statistics window wasn't closed"; exit 1; }
grep -q "present failures 0," "$LOG2" || { echo "FAIL: frames failed to show after the statistics window"; exit 1; }
FPS=$(sed -n 's/^PROBE idle frames [0-9]* (\([0-9.]*\) fps).*/\1/p' "$LOG2")
awk -v f="${FPS:-0}" 'BEGIN { exit !(f >= 19 && f <= 21) }' || { echo "FAIL: the cat at ${FPS:-no} fps after the statistics window, not 20"; exit 1; }
grep -q "^SCREENSHOT $STATS_PNG [0-9]*x[0-9]*, stats$" "$LOG2" || { echo "FAIL: no statistics screenshot"; exit 1; }
if [ "$(head -c 8 "$STATS_PNG" | od -An -tx1 | tr -d ' \n')" != "89504e470d0a1a0a" ]; then
  echo "FAIL: $STATS_PNG isn't a PNG"
  exit 1
fi
echo "OK: the statistics window opened and closed; the cat at $FPS fps after it; $STATS_PNG"

# The first-run window, opened and closed under the cat.
WELCOME_PNG="${OUT%.png}-welcome.png"
"$BIN" --probe idle --seconds 3 --screenshot "$OUT" --open welcome >"$LOG2" 2>&1 &
PID=$!
WID=""
for _ in $(seq 1 100); do
  WID=$(sed -n 's/^PROBE welcome window \(0x[0-9a-f]*\),.*/\1/p' "$LOG2" | head -n 1)
  [ -n "$WID" ] && break
  kill -0 "$PID" 2>/dev/null || break
  sleep 0.1
done
if [ -z "$WID" ]; then
  cat "$LOG2"
  echo "FAIL: the first-run window didn't open"
  exit 1
fi
sleep 1
WINFO=$(xwininfo -id "$WID")
echo "$WINFO" | grep -E "Map State|Width|Height"
echo "$WINFO" | grep -q "Map State: IsViewable" || { echo "FAIL: the first-run window isn't shown"; exit 1; }
rc=0
wait "$PID" || rc=$?
cat "$LOG2"
[ "$rc" = 0 ] || { echo "FAIL: catav-desktop exited with $rc after the first-run window"; exit 1; }
grep -q "^PROBE welcome closed, " "$LOG2" || { echo "FAIL: the first-run window wasn't closed"; exit 1; }
grep -q "present failures 0," "$LOG2" || { echo "FAIL: frames failed to show after the first-run window"; exit 1; }
FPS=$(sed -n 's/^PROBE idle frames [0-9]* (\([0-9.]*\) fps).*/\1/p' "$LOG2")
awk -v f="${FPS:-0}" 'BEGIN { exit !(f >= 19 && f <= 21) }' || { echo "FAIL: the cat at ${FPS:-no} fps after the first-run window, not 20"; exit 1; }
grep -q "^SCREENSHOT $WELCOME_PNG [0-9]*x[0-9]*, welcome$" "$LOG2" || { echo "FAIL: no first-run screenshot"; exit 1; }
if [ "$(head -c 8 "$WELCOME_PNG" | od -An -tx1 | tr -d ' \n')" != "89504e470d0a1a0a" ]; then
  echo "FAIL: $WELCOME_PNG isn't a PNG"
  exit 1
fi
echo "OK: the first-run window opened and closed; the cat at $FPS fps after it; $WELCOME_PNG"

# The app on an empty config folder: the first run shows the window, and quit before Start it
# shows again at the next launch.
CONFIG=$(mktemp -d)
trap 'rm -f "$LOG" "$LOG2"; rm -rf "$CONFIG"' EXIT
for LAUNCH in 1 2; do
  XDG_CONFIG_HOME="$CONFIG" "$BIN" >"$LOG2" 2>&1 &
  PID=$!
  FIRST=""
  for _ in $(seq 1 100); do
    FIRST=$(xdotool search --onlyvisible --name '^Welcome to Catav$' 2>/dev/null | head -n 1 || true)
    [ -n "$FIRST" ] && break
    kill -0 "$PID" 2>/dev/null || break
    sleep 0.1
  done
  if [ -z "$FIRST" ]; then
    kill "$PID" 2>/dev/null || true
    cat "$LOG2"
    echo "FAIL: launch $LAUNCH: the first-run window didn't show on an empty config folder"
    exit 1
  fi
  kill -0 "$PID" 2>/dev/null || { cat "$LOG2"; echo "FAIL: the app quit with its first-run window"; exit 1; }
  kill "$PID"
  wait "$PID" 2>/dev/null || true
done
if grep -q '"catav.onboardingDone" *: *true' "$CONFIG"/catav/prefs.json 2>/dev/null; then
  echo "FAIL: the first run was marked done without Start"
  exit 1
fi
echo "OK: the first run shows the window at each launch until Start"
