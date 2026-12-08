# Tests for scripts/package-windows.sh and packaging/windows/catav.wxs (sourced by run.sh). WiX runs
# only on Windows: a stand-in records how it was called and what it found, and writes the .msi.
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# Packages a fake exe as version $1 (default 9.8.7) into a temp dir. Sets WORK (with out/, and
# wix-args and wix-files: the stand-in's arguments, one a line, and its working folder's files).
pack() {
  WORK=$(mktemp -d)
  printf 'MZ fake\n' >"$WORK/catav-desktop.exe"
  echo "fake notices" >"$WORK/notices.txt"
  cat >"$WORK/wix" <<EOF
#!/usr/bin/env bash
printf '%s\n' "\$@" >"$WORK/wix-args"
ls >"$WORK/wix-files"
while [ \$# -gt 0 ]; do
  if [ "\$1" = -o ]; then echo "fake msi" >"\$2"; fi
  shift
done
EOF
  chmod +x "$WORK/wix"
  CATAV_NOTICES="$WORK/notices.txt" CATAV_WIX="$WORK/wix" \
    "$SCRIPTS/package-windows.sh" "$WORK/catav-desktop.exe" "${1:-9.8.7}" "$WORK/out" >/dev/null
}

test_the_zip_holds_exactly_the_layout() {
  pack
  python3 -I -c '
import sys, zipfile
for name in sorted(zipfile.ZipFile(sys.argv[1]).namelist()):
    print(name)' "$WORK/out/Catav-9.8.7-windows-x86_64.zip" >"$WORK/got"
  printf 'catav-desktop/%s\n' LICENSE.txt OFL-NotoSans.txt THIRD-PARTY-NOTICES.txt catav-desktop.exe >"$WORK/want"
  diff "$WORK/want" "$WORK/got"
  mkdir "$WORK/x"
  python3 -I -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' \
    "$WORK/out/Catav-9.8.7-windows-x86_64.zip" "$WORK/x"
  cmp "$WORK/x/catav-desktop/catav-desktop.exe" "$WORK/catav-desktop.exe"
  [ "$(cat "$WORK/x/catav-desktop/THIRD-PARTY-NOTICES.txt")" = "fake notices" ]
  cmp "$WORK/x/catav-desktop/LICENSE.txt" "$SCRIPTS/../LICENSE"
}

test_wix_builds_the_msi_for_the_version() {
  pack 2.0.1
  printf '%s\n' build -arch x64 -d Version=2.0.1 -o catav.msi catav.wxs >"$WORK/want"
  diff "$WORK/want" "$WORK/wix-args"
  [ "$(cat "$WORK/out/Catav-2.0.1-windows-x86_64.msi")" = "fake msi" ]
}

# Every file the .wxs names (File/@Source, Icon/@SourceFile) is in the folder wix builds in, and the
# .wxs is well-formed XML.
test_the_wxs_names_only_files_wix_is_given() {
  local wxs=$SCRIPTS/../packaging/windows/catav.wxs names name
  pack
  python3 -I -c 'import sys, xml.etree.ElementTree as E; E.parse(sys.argv[1])' "$wxs"
  names=$(sed -n 's/.*Source\(File\)\{0,1\}="\([^"]*\)".*/\2/p' "$wxs")
  [ "$(printf '%s\n' "$names" | wc -l | tr -d ' ')" -eq 5 ]
  for name in $names; do
    grep -qx "$name" "$WORK/wix-files" || { echo "the .wxs names $name, which wix isn't given"; return 1; }
  done
}

test_a_version_that_is_not_three_numbers_fails() {
  WORK=$(mktemp -d)
  printf 'MZ fake\n' >"$WORK/catav-desktop.exe"
  echo "fake notices" >"$WORK/notices.txt"
  if CATAV_NOTICES="$WORK/notices.txt" CATAV_WIX=false \
    "$SCRIPTS/package-windows.sh" "$WORK/catav-desktop.exe" 2.0 "$WORK/out" 2>/dev/null; then
    echo "version 2.0 was accepted"
    return 1
  fi
  [ ! -e "$WORK/out" ]
}
