#!/usr/bin/env bash
# subset-fonts.sh: rebuilds the fonts the desktop app bundles (rust/catav-draw/assets/fonts/),
# from Noto Sans and Noto Sans JP as the notofonts projects publish them. Downloads into a temp
# folder, checks every file's SHA-256, subsets with fontTools (pyftsubset and
# fonttools varLib.instancer, 4.63 here), and removes the downloads when done.
#
#   NotoSans-Subset.ttf  Noto Sans 2.015, variable: width pinned at 100, weight 400-900 (every
#                        weight Catav draws, Rounded's step heavier included). Basic Latin,
#                        Latin-1, Latin Extended-A, Romanian Ș ș Ț ț, Cyrillic (U+0400-045F)
#                        with Ukrainian Ґ ґ, General Punctuation, € ₴ №. GPOS kerning only.
#   NotoSansJP-JIS.ttf   Noto Sans JP 2.004, variable, weight 400-900: the JIS keys' 英数 かな
#                        カナ, and the arrows ← ↑ → ↓ the PC keycaps show (Noto Sans has none).
#   OFL.txt              Both fonts' copyright notices and the SIL Open Font License 1.1.
#
# Needs curl, unzip, and fontTools on PATH (pip install fonttools).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT="$ROOT/rust/catav-draw/assets/fonts"
# Run the tools from the repository (pyenv picks its Python per folder) and never from inside
# the download folder.
cd "$ROOT"
# fontTools stamps head.modified with this instead of the clock, so a rerun is byte-identical:
# Noto Sans 2.015's release day.
export SOURCE_DATE_EPOCH=1732060800

# Noto Sans v2.015: the release's zip (https://github.com/notofonts/latin-greek-cyrillic).
NOTO_ZIP_URL="https://github.com/notofonts/latin-greek-cyrillic/releases/download/NotoSans-v2.015/NotoSans-v2.015.zip"
NOTO_ZIP_SHA="0c34df072a3fa7efbb7cbf34950e1f971a4447cffe365d3a359e2d4089b958f5"
NOTO_TTF="NotoSans/unhinted/variable-ttf/NotoSans[wdth,wght].ttf"
NOTO_TTF_SHA="511cc04b442ffcc3b24d65c2cc780bdffaf482b20ba0aebdc8f27b37017ff0f5"
NOTO_OFL_SHA="cee9892f9f0cc8fe882c9e9537ee6a89621d86ee7ceaf70b02e2b2b1c25c061a"
# Noto Sans JP 2.004: the variable TTF at the noto-cjk release tag Sans2.004
# (https://github.com/notofonts/noto-cjk/releases/tag/Sans2.004; the release's own zip of the
# variable TTFs is 277 MB), and the repository's license at that tag.
JP_URL="https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/Variable/TTF/Subset/NotoSansJP-VF.ttf"
JP_SHA="f4b373b226668ee33a6e54b02823dcd2d1209f17159f777421ae8c2275160369"
JP_LICENSE_URL="https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/LICENSE"
JP_LICENSE_SHA="6a73f9541c2de74158c0e7cf6b0a58ef774f5a780bf191f2d7ec9cc53efe2bf2"

# What fontTools 4.63.0 makes of them; another version may subset differently (a warning).
OUT_SHA_LATIN="4ff720f6c4e3d1ffbb75f28fb77c420254004736424d4782b268281e89b16d32"
OUT_SHA_JIS="bb47d485155d4f2e53a91b5191edd5c551b8b5719abe7bdedc43a890b9ad100a"

LATIN="U+0020-007E,U+00A0-00FF,U+0100-017F,U+0218-021B,U+0400-045F,U+0490-0491,U+2000-206F,U+20AC,U+20B4,U+2116"
JIS="英数かなカナ←↑→↓"

for tool in curl unzip pyftsubset fonttools; do
  command -v "$tool" >/dev/null || { echo "subset-fonts.sh needs $tool on PATH" >&2; exit 1; }
done

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}

# check FILE SHA: stops unless FILE's SHA-256 is SHA.
check() {
  local got
  got=$(sha256 "$1")
  if [ "$got" != "$2" ]; then
    echo "SHA-256 mismatch for $1: got $got, want $2" >&2
    exit 1
  fi
}

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
mkdir "$TMP/dl" "$TMP/src" "$TMP/work"

curl -fsSL -o "$TMP/dl/NotoSans.zip" "$NOTO_ZIP_URL"
check "$TMP/dl/NotoSans.zip" "$NOTO_ZIP_SHA"
# unzip reads [ ] as a pattern: escape them.
unzip -q -j "$TMP/dl/NotoSans.zip" "$(printf '%s' "$NOTO_TTF" | sed 's/\[/\\[/g; s/\]/\\]/g')" OFL.txt -d "$TMP/src"
check "$TMP/src/NotoSans[wdth,wght].ttf" "$NOTO_TTF_SHA"
check "$TMP/src/OFL.txt" "$NOTO_OFL_SHA"

curl -fsSL -o "$TMP/dl/NotoSansJP-VF.ttf" "$JP_URL"
check "$TMP/dl/NotoSansJP-VF.ttf" "$JP_SHA"
curl -fsSL -o "$TMP/dl/noto-cjk-LICENSE" "$JP_LICENSE_URL"
check "$TMP/dl/noto-cjk-LICENSE" "$JP_LICENSE_SHA"

fonttools varLib.instancer -q -o "$TMP/work/NotoSans.ttf" "$TMP/src/NotoSans[wdth,wght].ttf" wdth=100 wght=400:900
pyftsubset "$TMP/work/NotoSans.ttf" --unicodes="$LATIN" \
  --layout-features=kern --no-hinting "--name-IDs+=13,14" "--drop-tables+=GSUB" \
  --output-file="$TMP/work/NotoSans-Subset.ttf"

fonttools varLib.instancer -q -o "$TMP/work/NotoSansJP.ttf" "$TMP/dl/NotoSansJP-VF.ttf" wght=400:900
pyftsubset "$TMP/work/NotoSansJP.ttf" --text="$JIS" \
  --layout-features= --no-hinting "--name-IDs+=13,14" "--drop-tables+=GSUB,GPOS,BASE,vhea,vmtx,VVAR" \
  --output-file="$TMP/work/NotoSansJP-JIS.ttf"

{
  cat <<'EOF'
The fonts in this folder are subsets, made by scripts/subset-fonts.sh, of two fonts licensed
under the SIL Open Font License, Version 1.1, which follows. Noto Sans has no Reserved Font
Name; Noto Sans JP's is "Source", which neither subset's name uses.

NotoSans-Subset.ttf, from Noto Sans 2.015 (https://github.com/notofonts/latin-greek-cyrillic):
Copyright 2022 The Noto Project Authors (https://github.com/notofonts/latin-greek-cyrillic)

NotoSansJP-JIS.ttf, from Noto Sans JP 2.004 (https://github.com/notofonts/noto-cjk):
© 2014-2021 Adobe (http://www.adobe.com/), with Reserved Font Name 'Source'.

EOF
  # Noto Sans's OFL.txt after its copyright line: the license's text.
  sed '1,2d' "$TMP/src/OFL.txt"
} > "$TMP/work/OFL.txt"

mkdir -p "$OUT"
for f in NotoSans-Subset.ttf NotoSansJP-JIS.ttf OFL.txt; do
  cp "$TMP/work/$f" "$OUT/$f"
  printf '%-20s %7d bytes  %s\n' "$f" "$(wc -c < "$OUT/$f" | tr -d ' ')" "$(sha256 "$OUT/$f")"
done
[ "$(sha256 "$OUT/NotoSans-Subset.ttf")" = "$OUT_SHA_LATIN" ] && [ "$(sha256 "$OUT/NotoSansJP-JIS.ttf")" = "$OUT_SHA_JIS" ] ||
  echo "warning: the subsets differ from fontTools 4.63.0's; check them before committing." >&2
