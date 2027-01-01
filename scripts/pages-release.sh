#!/usr/bin/env bash
# Both deployment jobs depend on a build pinned to this output.
set -euo pipefail
tag=${1:?}
version=${2:?}
release=${3:?}
head=${4:?}
if [[ "$tag" != "v$version" || "$head" != "$release" ]]; then
  echo "Skipping Pages: HEAD $head (v$version) differs from latest release $tag ($release)."
  exit 0
fi
echo "Deploying $tag at $release."
printf 'commit=%s\ntag=%s\n' "$release" "$tag" >> "$GITHUB_OUTPUT"
