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
#   xvfb-run -a -s "-screen 0 1920x1080x24" scripts/desktop-smoke.sh <catav-desktop> [out.png] [preset]
set -euo pipefail

BIN=${1:?usage: desktop-smoke.sh <catav-desktop> [out.png] [preset]}
OUT=${2:-out.png}
PRESET=${3:-idle}
LOG=$(mktemp)
trap 'rm -f "$LOG"' EXIT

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
