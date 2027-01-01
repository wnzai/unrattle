#!/usr/bin/env bash
set -euo pipefail
export GITHUB_OUTPUT=$(mktemp)
trap 'unlink "$GITHUB_OUTPUT"' EXIT
# A later main commit can still carry the released Cargo version.
bash scripts/pages-release.sh v1.2.3 1.2.3 abc def
test ! -s "$GITHUB_OUTPUT"
bash scripts/pages-release.sh v1.2.3 1.2.4 abc abc
test ! -s "$GITHUB_OUTPUT"
bash scripts/pages-release.sh v1.2.3 1.2.3 abc abc
test "$(cat "$GITHUB_OUTPUT")" = $'commit=abc\ntag=v1.2.3'
