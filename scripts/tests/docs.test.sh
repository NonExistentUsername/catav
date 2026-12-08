# Tests for the install docs (sourced by run.sh): every file a release publishes is named, with
# <version> for the version, in README's Install section and in the release notes. CATAV_ROOT
# points at another tree (the tests' own fixtures).
ROOT_DEFAULT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

ASSETS="Catav-<version>.dmg
Catav-<version>.dmg.sha256
Catav-<version>-windows-x86_64.msi
Catav-<version>-windows-x86_64.zip
catav_<version>-1_amd64.deb
catav-<version>-1.x86_64.rpm
catav-<version>-linux-x86_64.tar.gz
catav-bin-<version>-aur.tar.gz
SHA256SUMS.txt"

# The lines of $1's Install section: from "## Install" up to the next "## " heading (one in a code
# block isn't a heading). Fails if there is no Install section, or no heading after it.
install_section() {
  awk '
    /^```/ { fence = !fence }
    !fence && /^## / {
      if (inside) { ended = 1; exit }
      if ($0 == "## Install") { inside = 1; found = 1; next }
    }
    inside { print }
    END { if (!found || !ended) exit 1 }' "$1"
}

test_every_asset_is_explained() {
  local root=${CATAV_ROOT:-$ROOT_DEFAULT} missing=0 asset section
  section=$(install_section "$root/README.md") ||
    { echo "README has no Install section ending at a next \"## \" heading"; return 1; }
  while IFS= read -r asset; do
    printf '%s\n' "$section" | grep -qF -- "$asset" || { echo "README's Install section never names $asset"; missing=1; }
    grep -qF -- "$asset" "$root/.github/release-notes.md" || { echo "release-notes.md never names $asset"; missing=1; }
  done <<EOT
$ASSETS
EOT
  [ "$missing" -eq 0 ]
}

# A fixture tree whose README.md is $1 and whose release notes name every asset; prints the root.
docs_fixture() {
  local root
  root=$(mktemp -d)
  mkdir -p "$root/.github"
  printf '%s\n' "$ASSETS" >"$root/.github/release-notes.md"
  printf '%s\n' "$1" >"$root/README.md"
  printf '%s' "$root"
}

# The check passes on a README whose Install section names every asset (the fixtures below would
# otherwise fail for any reason at all).
test_a_readme_naming_every_asset_passes() {
  local root rc=0
  root=$(docs_fixture "# Catav
## Install
$ASSETS
## Using it")
  CATAV_ROOT=$root test_every_asset_is_explained || rc=$?
  rm -rf "$root"
  [ "$rc" -eq 0 ]
}

# An Install section with no "## " heading after it fails: read to the end of the file, it would
# take in whatever the rest of the README names.
test_the_install_section_must_end() {
  local root rc=0
  root=$(docs_fixture "# Catav
## Install
$ASSETS")
  CATAV_ROOT=$root test_every_asset_is_explained >/dev/null || rc=$?
  rm -rf "$root"
  [ "$rc" -ne 0 ]
}

# An asset named only after the Install section's end doesn't count.
test_an_asset_named_after_the_install_section_does_not_count() {
  local root rc=0
  root=$(docs_fixture "## Install
$(printf '%s\n' "$ASSETS" | grep -vxF SHA256SUMS.txt)
## Privacy
SHA256SUMS.txt")
  CATAV_ROOT=$root test_every_asset_is_explained >/dev/null || rc=$?
  rm -rf "$root"
  [ "$rc" -ne 0 ]
}
