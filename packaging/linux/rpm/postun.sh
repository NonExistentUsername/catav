#!/bin/sh
# The rule is gone on removal: reload, so keyboards lose the tag at once. rpm also runs this on
# upgrade ($1 = 1, after the new files are in place); reloading then is harmless (the new
# version's rule is already there and %post reloads again), so it doesn't tell the cases apart.
if command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload || true
    udevadm trigger --subsystem-match=input --action=change || true
fi
exit 0
