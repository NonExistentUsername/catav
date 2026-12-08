# Tests for scripts/aur-files.sh and packaging/aur/PKGBUILD.in (sourced by run.sh).
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

test_the_pkgbuild_is_filled() {
  local work want
  work=$(mktemp -d)
  printf 'not really a tarball\n' >"$work/fixture.tar.gz"
  want=$(shasum -a 256 "$work/fixture.tar.gz" 2>/dev/null || sha256sum "$work/fixture.tar.gz")
  want=${want%% *}
  "$SCRIPTS/aur-files.sh" 2.0.0 "$work/fixture.tar.gz" some-owner/some-repo "$work/out" >/dev/null
  ! grep -q '@[A-Z0-9_]*@' "$work/out/PKGBUILD"
  grep -qx 'pkgver=2.0.0' "$work/out/PKGBUILD"
  grep -qx "sha256sums=('$want')" "$work/out/PKGBUILD"
  grep -q 'https://github.com/some-owner/some-repo/releases/download/v\$pkgver/catav-\$pkgver-linux-x86_64.tar.gz' "$work/out/PKGBUILD"
  grep -qx 'pkgname=catav-bin' "$work/out/PKGBUILD"
  grep -qx 'provides=(catav)' "$work/out/PKGBUILD"
  grep -qx 'conflicts=(catav)' "$work/out/PKGBUILD"
}

test_no_repository_is_committed() {
  local hits
  cd "$SCRIPTS/.."
  # Only the placeholder form may name a GitHub repository. Not searched: this test itself, and the
  # historical notes under docs/superpowers/notes (one names a placeholder account, not ours).
  hits=$(git grep -n "github.com/[A-Za-z0-9-]*/catav" -- . ':!scripts/tests/aur.test.sh' ':!docs/superpowers/notes' || true)
  [ -z "$hits" ] || { echo "a repository URL is committed:"; echo "$hits"; false; }
}
