#!/usr/bin/env bash
# package-test.sh <deb|rpm|aur> <file>: runs as root inside a clean image of the package's own
# distribution. Installs the package with the image's package manager (so its dependencies
# resolve), then checks:
#   - /usr/bin/catav-desktop, the desktop entry (desktop-file-validate accepts it), the 256 px
#     icon, the udev rule, and the notices (/usr/share/doc/catav/, for aur /usr/share/licenses/catav-bin/);
#   - the package's declared dependencies name the X libraries the app loads at run time (it
#     dlopens them: no link-time dependency finds them, and Xvfb itself pulls only libX11 and
#     libxcb, so the probe alone would pass without libXcursor, libXrandr or libXi);
#   - installing only Xvfb besides, `xvfb-run -a catav-desktop --probe idle --seconds 2` prints
#     an "ENERGY idle catav" line;
#   - removing the package takes the binary and the rule away.
# The aur (Task 5) branch adds its names to the per-kind functions below.
set -euo pipefail
KIND=${1:-}
FILE=${2:-}
[ -n "$KIND" ] && [ -f "$FILE" ] || { echo "usage: $0 <deb|rpm|aur> <file>" >&2; exit 2; }
[ "$(id -u)" -eq 0 ] || { echo "package-test.sh: run as root in a clean image" >&2; exit 2; }
FILE=$(cd "$(dirname "$FILE")" && pwd)/$(basename "$FILE")

fail() { echo "FAIL: $*" >&2; exit 1; }

# --- per kind: how to install, remove, ask for the declared dependencies, and what they are called.
DOC_DIR=/usr/share/doc/catav
case "$KIND" in
  deb)
    export DEBIAN_FRONTEND=noninteractive
    # The container images drop /usr/share/doc (ubuntu's dpkg excludes), which a real system keeps.
    pkg_update() { rm -f /etc/dpkg/dpkg.cfg.d/excludes; apt-get update -qq; }
    pkg_install_package() { apt-get install -y --no-install-recommends "$FILE"; }
    pkg_install_tools() { apt-get install -y --no-install-recommends "$@"; }
    pkg_remove() { apt-get remove -y catav; }
    pkg_depends() { dpkg-query -W -f='${Depends}' catav; }
    # The run-time-loaded X libraries' package names.
    REQUIRED_LIBS="libx11-6 libx11-xcb1 libxcb1 libxcursor1 libxrandr2 libxi6"
    TOOLS_X="xvfb xauth"
    TOOLS_VALIDATE="desktop-file-utils"
    ;;
  rpm)
    # dnf resolves the package's requirements from the image's repositories.
    pkg_update() { :; }
    pkg_install_package() { dnf install -y "$FILE"; }
    pkg_install_tools() { dnf install -y "$@"; }
    pkg_remove() { dnf remove -y catav; }
    pkg_depends() { rpm -qR catav; }
    REQUIRED_LIBS="libX11 libX11-xcb libxcb libXcursor libXrandr libXi"
    # xvfb-run is in xorg-x11-server-Xvfb on Fedora.
    TOOLS_X="xorg-x11-server-Xvfb xorg-x11-xauth"
    TOOLS_VALIDATE="desktop-file-utils"
    ;;
  aur)
    fail "$KIND is not supported by package-test.sh yet"
    ;;
  *)
    echo "usage: $0 <deb|rpm|aur> <file>" >&2
    exit 2
    ;;
esac

echo "== $KIND: installing $FILE"
pkg_update
pkg_install_package

echo "== files"
for f in \
  /usr/bin/catav-desktop \
  /usr/share/applications/catav.desktop \
  /usr/share/icons/hicolor/256x256/apps/catav.png \
  /usr/lib/udev/rules.d/70-catav-input.rules \
  "$DOC_DIR/LICENSE.txt" "$DOC_DIR/OFL-NotoSans.txt" "$DOC_DIR/THIRD-PARTY-NOTICES.txt"; do
  [ -e "$f" ] || fail "$f is not installed"
done
[ -x /usr/bin/catav-desktop ] || fail "/usr/bin/catav-desktop is not executable"

echo "== declared dependencies"
DEPENDS=$(pkg_depends)
echo "$DEPENDS"
for lib in $REQUIRED_LIBS; do
  # A whole name in the list (not a prefix of a longer one).
  printf '%s\n' "$DEPENDS" | tr ' ,|()' '\n\n\n\n\n' | grep -qx "$lib" || fail "the package does not depend on $lib"
done

echo "== the probe"
pkg_install_tools $TOOLS_X
OUT=$(mktemp)
xvfb-run -a catav-desktop --probe idle --seconds 2 | tee "$OUT"
grep -q '^ENERGY idle catav' "$OUT" || fail "the probe printed no ENERGY line"

echo "== the desktop entry"
pkg_install_tools $TOOLS_VALIDATE
desktop-file-validate /usr/share/applications/catav.desktop

echo "== removal"
pkg_remove
[ ! -e /usr/bin/catav-desktop ] || fail "the binary is still there after removal"
[ ! -e /usr/lib/udev/rules.d/70-catav-input.rules ] || fail "the udev rule is still there after removal"
echo "PASS: $KIND package"
