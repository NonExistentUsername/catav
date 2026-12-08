# Tests for the install docs (sourced by run.sh): every file a release publishes is named, with
# <version> for the version, in README's Install section and in the release notes.
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

ASSETS="Catav-<version>.dmg
Catav-<version>.dmg.sha256
Catav-<version>-windows-x86_64.msi
Catav-<version>-windows-x86_64.zip
catav_<version>-1_amd64.deb
catav-<version>-1.x86_64.rpm
catav-<version>-linux-x86_64.tar.gz
catav-bin-<version>-aur.tar.gz
SHA256SUMS.txt"

test_every_asset_is_explained() {
  # README's Install section: from "## Install" up to the next "## " heading.
  sed -n '/^## Install$/,/^## Build from source$/p' "$ROOT/README.md" >"${TMPDIR:-/tmp}/install-section.$$"
  [ -s "${TMPDIR:-/tmp}/install-section.$$" ] || { echo "README has no Install section"; return 1; }
  missing=0
  while IFS= read -r asset; do
    grep -qF -- "$asset" "${TMPDIR:-/tmp}/install-section.$$" || { echo "README's Install section never names $asset"; missing=1; }
    grep -qF -- "$asset" "$ROOT/.github/release-notes.md" || { echo "release-notes.md never names $asset"; missing=1; }
  done <<EOT
$ASSETS
EOT
  rm -f "${TMPDIR:-/tmp}/install-section.$$"
  [ "$missing" -eq 0 ]
}
