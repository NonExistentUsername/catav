# Tests for scripts/package-linux.sh (sourced by run.sh): the tarball's layout and its icons.
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# Packs a fake binary into a temp dir. Sets WORK (the out dir) and TARBALL.
pack() {
  WORK=$(mktemp -d)
  printf '#!/bin/sh\necho fake\n' >"$WORK/catav-desktop"
  chmod +x "$WORK/catav-desktop"
  echo "fake notices" >"$WORK/notices.txt"
  mkdir "$WORK/out"
  CATAV_NOTICES="$WORK/notices.txt" "$SCRIPTS/package-linux.sh" "$WORK/catav-desktop" 9.8.7 x86_64 "$WORK/out" >/dev/null
  TARBALL="$WORK/out/catav-9.8.7-linux-x86_64.tar.gz"
}

# The width and height a PNG file's header states, as "WxH".
png_size() {
  python3 -I -c '
import struct, sys
d = open(sys.argv[1], "rb").read(24)
assert d[:8] == b"\x89PNG\r\n\x1a\n", "not a PNG"
print("%dx%d" % struct.unpack(">II", d[16:24]))' "$1"
}

test_the_tarball_lists_exactly_the_layout() {
  pack
  [ -f "$TARBALL" ]
  tar -tzf "$TARBALL" | sed 's:/$::' | sort >"$WORK/got"
  {
    echo catav-desktop
    for f in catav-desktop 70-catav-input.rules catav.desktop LICENSE.txt OFL-NotoSans.txt THIRD-PARTY-NOTICES.txt; do
      echo "catav-desktop/$f"
    done
    echo catav-desktop/icons
    echo catav-desktop/icons/hicolor
    for n in 16 32 64 128 256 512; do
      echo "catav-desktop/icons/hicolor/${n}x${n}"
      echo "catav-desktop/icons/hicolor/${n}x${n}/apps"
      echo "catav-desktop/icons/hicolor/${n}x${n}/apps/catav.png"
    done
  } | sort >"$WORK/want"
  diff "$WORK/want" "$WORK/got"
}

test_the_icons_state_their_sizes() {
  pack
  mkdir "$WORK/x"
  tar -xzf "$TARBALL" -C "$WORK/x"
  for n in 16 32 64 128 256 512; do
    got=$(png_size "$WORK/x/catav-desktop/icons/hicolor/${n}x${n}/apps/catav.png")
    [ "$got" = "${n}x${n}" ] || { echo "icon $n is $got"; return 1; }
  done
}

test_the_binary_is_executable_and_the_notices_are_the_given_ones() {
  pack
  mkdir "$WORK/x"
  tar -xzf "$TARBALL" -C "$WORK/x"
  [ -x "$WORK/x/catav-desktop/catav-desktop" ]
  [ "$(cat "$WORK/x/catav-desktop/THIRD-PARTY-NOTICES.txt")" = "fake notices" ]
  cmp "$WORK/x/catav-desktop/70-catav-input.rules" "$SCRIPTS/../packaging/linux/70-catav-input.rules"
}

test_a_missing_binary_fails() {
  WORK=$(mktemp -d)
  echo n >"$WORK/notices.txt"
  rc=0
  CATAV_NOTICES="$WORK/notices.txt" "$SCRIPTS/package-linux.sh" "$WORK/nope" 1.0.0 x86_64 "$WORK" >"$WORK/log" 2>&1 || rc=$?
  [ "$rc" -eq 1 ] || { echo "exit $rc, not 1"; return 1; }
  grep -q "no binary" "$WORK/log"
}
