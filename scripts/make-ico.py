#!/usr/bin/env python3
"""Packs the Mac app icon's PNGs (16, 32, 64, 128 and 256 px) into a Windows icon file, each entry
stored as the PNG itself (PNG-compressed icons, Windows Vista and later). The exe's icon
(packaging/windows/catav.rc), the Start Menu shortcut's and Add/Remove Programs' (catav.wxs).

    scripts/make-ico.py packaging/windows/catav.ico

Same PNGs, same bytes out. Standard library only.
"""

import os
import struct
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ICONS = os.path.join(ROOT, "Catav", "Resources", "Assets.xcassets", "AppIcon.appiconset")
# Size in pixels: the file. 64 px is the 32 pt icon at 2x.
SOURCES = [
    (16, "icon_16x16.png"),
    (32, "icon_32x32.png"),
    (64, "icon_32x32@2x.png"),
    (128, "icon_128x128.png"),
    (256, "icon_256x256.png"),
]
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def png(path, size):
    """The PNG's bytes, after checking its header states size x size."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:8] != PNG_SIGNATURE or data[12:16] != b"IHDR":
        sys.exit("make-ico.py: %s is not a PNG" % path)
    width, height = struct.unpack(">II", data[16:24])
    if (width, height) != (size, size):
        sys.exit("make-ico.py: %s is %dx%d, not %dx%d" % (path, width, height, size, size))
    return data


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: make-ico.py <out.ico>")
    images = [(size, png(os.path.join(ICONS, name), size)) for size, name in SOURCES]
    # ICONDIR (reserved 0, type 1 = icon, count), then one 16-byte ICONDIRENTRY per image: width
    # and height (0 means 256), no palette, reserved, 1 plane, 32 bits per pixel, the data's
    # length and offset. The images follow in the same order.
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = len(header) + 16 * len(images)
    entries = b""
    for size, data in images:
        side = 0 if size == 256 else size
        entries += struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    with open(sys.argv[1], "wb") as f:
        f.write(header + entries + b"".join(data for _, data in images))
    print(sys.argv[1])


if __name__ == "__main__":
    main()
