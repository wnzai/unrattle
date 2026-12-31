#!/usr/bin/env bash
# Attach a locally signed Android release APK and its .sha256 to an existing
# GitHub Release, then merge the APK digest into SHA256SUMS.txt alongside the
# three CLI archives (the standalone .apk.sha256 asset is kept).
#
# Usage:
#   bash scripts/attach-android-release.sh <vX.Y.Z> <path/to/unrattle-android-vX.Y.Z-vcNNN-release.apk>
#   bash scripts/attach-android-release.sh --manifest-only <vX.Y.Z>
#
# --manifest-only repairs a release whose APK is already attached: it merges the
# published .apk.sha256 into SHA256SUMS.txt and replaces only SHA256SUMS.txt.
#
# Both modes finish by downloading the published SHA256SUMS.txt and all four
# assets it lists, then run `sha256sum --check --strict`. Any failure exits non-zero.
set -euo pipefail

usage() {
  echo "Usage: bash scripts/attach-android-release.sh <vMAJOR.MINOR.PATCH> <signed-release.apk>" >&2
  echo "       bash scripts/attach-android-release.sh --manifest-only <vMAJOR.MINOR.PATCH>" >&2
  exit 2
}

manifest_only=0
if [[ $# -eq 2 && "$1" == "--manifest-only" ]]; then
  manifest_only=1
  tag="$2"
  apk=""
elif [[ $# -eq 2 ]]; then
  tag="$1"
  apk="$2"
else
  usage
fi
repo_root="$(cd "$(dirname "$0")/.." && pwd)"

if [[ ! "$tag" =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]; then
  echo "error: invalid stable tag: $tag" >&2
  exit 1
fi

sha256_check() {
  # Run in the directory holding the files; argument is the checksum list.
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum --check --strict "$1"
  else
    shasum -a 256 -c "$1"
  fi
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

asset_url() {
  gh release view "$tag" --json assets --jq ".assets[] | select(.name == \"$1\") | .apiUrl"
}
download_asset() {
  local url
  url=$(asset_url "$1")
  if [[ -z "$url" ]]; then
    echo "error: release $tag has no asset named $1" >&2
    exit 1
  fi
  gh api -H 'Accept: application/octet-stream' "$url" > "$2"
}

if [[ "$manifest_only" -eq 1 ]]; then
  apk_name=$(gh release view "$tag" --json assets --jq '.assets[].name' \
    | grep -E "^unrattle-android-${tag//./\\.}-vc[0-9]+-release\.apk$" || true)
  if [[ "$(printf '%s\n' "$apk_name" | grep -c .)" -ne 1 ]]; then
    echo "error: expected exactly one signed APK on release $tag, found: ${apk_name:-none}" >&2
    exit 1
  fi
  apk_sha="$work/$apk_name.sha256"
  download_asset "$apk_name.sha256" "$apk_sha"
  # The published .apk.sha256 must match the published APK bytes.
  mkdir "$work/apk"
  download_asset "$apk_name" "$work/apk/$apk_name"
  cp "$apk_sha" "$work/apk/"
  (cd "$work/apk" && sha256_check "$apk_name.sha256")
  apk="$work/apk/$apk_name"
else
  apk_name="$(basename "$apk")"
  apk_sha="${apk}.sha256"
  if [[ ! "$apk_name" =~ ^unrattle-android-${tag}-vc[0-9]+-release\.apk$ ]]; then
    echo "error: APK filename ($apk_name) does not match tag $tag" >&2
    exit 1
  fi
  if [[ ! -f "$apk" || ! -f "$apk_sha" ]]; then
    echo "error: missing APK ($apk) or checksum ($apk_sha)" >&2
    exit 1
  fi
  (cd "$(dirname "$apk")" && sha256_check "$apk_name.sha256")
fi

ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
apksigner="$ANDROID_HOME/build-tools/35.0.0/apksigner"
if [[ ! -x "$apksigner" ]]; then
  echo "error: apksigner is required to verify the release certificate" >&2
  exit 1
fi
if ! java -version >/dev/null 2>&1; then
  echo "error: apksigner needs a Java runtime; put JDK 17 on PATH (e.g. export PATH=/opt/homebrew/opt/openjdk@17/bin:\$PATH)" >&2
  exit 1
fi
expected_cert=$(tr -d '[:space:]' < "$repo_root/android/release-cert.sha256" | tr '[:upper:]' '[:lower:]')
actual_cert=$("$apksigner" verify --verbose --print-certs "$apk" | sed -n 's/.*Signer #1 certificate SHA-256 digest: \([0-9a-fA-F]\{64\}\).*/\1/p' | head -n 1 | tr '[:upper:]' '[:lower:]')
if [[ "$actual_cert" != "$expected_cert" ]]; then
  echo "error: APK signing certificate mismatch (expected $expected_cert, got ${actual_cert:-<none>})" >&2
  exit 1
fi

download_asset SHA256SUMS.txt "$work/SHA256SUMS.base.txt"
python3 "$repo_root/scripts/merge-sha256sums.py" \
  --base "$work/SHA256SUMS.base.txt" \
  --add "$apk_sha" \
  --require-release-set "$tag" \
  --output "$work/SHA256SUMS.txt"

# The merged APK line must match the APK bytes before anything is published.
awk -v f="$apk_name" '$2==f {print}' "$work/SHA256SUMS.txt" > "$work/selected-apk.sha256"
test "$(wc -l < "$work/selected-apk.sha256")" -eq 1
mkdir "$work/selected"
cp "$apk" "$work/selected/$apk_name"
cp "$work/selected-apk.sha256" "$work/selected/"
(cd "$work/selected" && sha256_check selected-apk.sha256)

if [[ "$manifest_only" -eq 0 ]]; then
  gh release upload "$tag" --clobber "$apk" "$apk_sha"
fi
# Always replace SHA256SUMS.txt after the APK is in place, so the manifest never
# stays at the 3-line CLI-only version that release.yml creates.
gh release upload "$tag" --clobber "$work/SHA256SUMS.txt"

# Download the published manifest and every asset it lists, then verify them all.
mkdir "$work/published"
download_asset SHA256SUMS.txt "$work/published/SHA256SUMS.txt"
cmp "$work/SHA256SUMS.txt" "$work/published/SHA256SUMS.txt"
python3 "$repo_root/scripts/merge-sha256sums.py" \
  --base "$work/published/SHA256SUMS.txt" \
  --require-release-set "$tag" \
  --output "$work/SHA256SUMS.verified.txt"
test "$(wc -l < "$work/published/SHA256SUMS.txt")" -eq 4
while read -r _ name; do
  download_asset "$name" "$work/published/$name"
done < "$work/published/SHA256SUMS.txt"
(cd "$work/published" && sha256_check SHA256SUMS.txt)

echo "Published SHA256SUMS.txt for $tag (4 entries, sha256 --check passed):"
cat "$work/published/SHA256SUMS.txt"
