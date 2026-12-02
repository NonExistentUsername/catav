#!/usr/bin/env bash
# check-version.sh vX.Y.Z: fails unless the tag is "v" plus the app's version (project.yml's
# CFBundleShortVersionString), so a release can't ship with the wrong number inside.
set -euo pipefail
TAG="${1:?usage: check-version.sh vX.Y.Z}"
APP=$(sed -n 's/^ *CFBundleShortVersionString: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p' "$(dirname "$0")/../project.yml" | head -1)
if [ "$TAG" != "v$APP" ]; then
  echo "Tag $TAG doesn't match the app's version $APP (project.yml). Bump one of them." >&2
  exit 1
fi
echo "Version $APP matches $TAG."
