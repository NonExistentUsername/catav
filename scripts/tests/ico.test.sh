# Tests for scripts/make-ico.py and packaging/windows/catav.ico (sourced by run.sh).
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# Makes an icon in a temp dir. Sets WORK and ICO.
make_ico() {
  WORK=$(mktemp -d)
  ICO=$WORK/catav.ico
  python3 -I "$SCRIPTS/make-ico.py" "$ICO" >/dev/null
}

# One line per directory entry, "<width> <height> <data's PNG width>x<height>", the directory's
# sizes as stored (256 is 0); fails unless the header is an icon's and every entry is a PNG.
ico_entries() {
  python3 -I -c '
import struct, sys
d = open(sys.argv[1], "rb").read()
reserved, kind, count = struct.unpack("<HHH", d[:6])
assert (reserved, kind) == (0, 1), "not an icon file"
for i in range(count):
    w, h, _, _, _, _, size, offset = struct.unpack("<BBBBHHII", d[6 + 16 * i:22 + 16 * i])
    data = d[offset:offset + size]
    assert len(data) == size, "entry %d runs past the end" % i
    assert data[:8] == b"\x89PNG\r\n\x1a\n", "entry %d is not a PNG" % i
    print("%d %d %dx%d" % ((w, h) + struct.unpack(">II", data[16:24])))' "$1"
}

test_the_icon_has_every_size() {
  make_ico
  ico_entries "$ICO" >"$WORK/got"
  printf '%s\n' "16 16 16x16" "32 32 32x32" "64 64 64x64" "128 128 128x128" "0 0 256x256" >"$WORK/want"
  diff "$WORK/want" "$WORK/got"
}

test_the_committed_icon_is_the_scripts_output() {
  make_ico
  cmp "$ICO" "$SCRIPTS/../packaging/windows/catav.ico"
}
