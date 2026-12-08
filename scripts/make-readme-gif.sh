#!/usr/bin/env bash
# make-readme-gif.sh [out.gif]: renders the README's GIF (docs/images/catav.gif by default) from
# Catav's own renderer: the cat asleep, woken by typing "hello catav", Return, dozing off again,
# looping without a jump (rust/catav-snap/examples/readme_gif.rs). Needs ffmpeg (brew install ffmpeg).
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="${1:-docs/images/catav.gif}"
FPS=20
command -v ffmpeg >/dev/null || { echo "ffmpeg is needed: brew install ffmpeg" >&2; exit 1; }
RUSTUP_BIN="$(command -v brew >/dev/null 2>&1 && echo "$(brew --prefix rustup 2>/dev/null)/bin" || echo /opt/homebrew/opt/rustup/bin)"
export PATH="$PATH:$RUSTUP_BIN"

FRAMES=$(mktemp -d)
trap 'rm -rf "$FRAMES"' EXIT
(cd rust && cargo run --release -q --locked -p catav-snap --example readme_gif -- "$FRAMES" "$FPS")

mkdir -p "$(dirname "$OUT")"
# One palette for the whole loop (the cat, its keyboard and the yellow keys need few colours),
# then only the changed rectangle of each frame is stored.
ffmpeg -v error -y -framerate "$FPS" -i "$FRAMES/frame-%04d.png" \
  -filter_complex "split[a][b];[a]palettegen=max_colors=96:stats_mode=full[p];[b][p]paletteuse=dither=sierra2_4a:diff_mode=rectangle" \
  -loop 0 "$OUT"
echo "Wrote $OUT ($(du -h "$OUT" | cut -f1))"
