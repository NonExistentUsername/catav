#!/bin/sh
# Loads the keyboard rule the package installed, so a keyboard already plugged in gets it now
# (otherwise the next login or replug does). Runs on install and on upgrade.
if command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload || true
    udevadm trigger --subsystem-match=input --action=change || true
fi
exit 0
