#!/usr/bin/env bash
# Attach a locally signed Android release APK and its .sha256 to an existing
# GitHub Release, and update SHA256SUMS.txt to include the APK
# alongside the three CLI archives (while retaining the standalone .apk.sha256).
#
# Usage: bash scripts/attach-android-release.sh <vMAJOR.MINOR.PATCH> <path/to/unrattle-android-vX.Y.Z-vcNNN-release.apk>
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "Usage: bash scripts/attach-android-release.sh <vMAJOR.MINOR.PATCH> <signed-release.apk>" >&2
  exit 2
fi

tag="$1"
apk="$2"
repo_root="$(cd "$(dirname "$0")/.." && pwd)"
apk_name="$(basename "$apk")"
apk_sha="${apk}.sha256"

if [[ ! "$tag" =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]; then
  echo "error: invalid stable tag: $tag" >&2
  exit 1
fi
if [[ ! "$apk_name" =~ ^unrattle-android-${tag}-vc[0-9]+-release\.apk$ ]]; then
  echo "error: APK filename ($apk_name) does not match tag $tag" >&2
  exit 1
fi
if [[ ! -f "$apk" || ! -f "$apk_sha" ]]; then
  echo "error: missing APK ($apk) or checksum ($apk_sha)" >&2
  exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
  (cd "$(dirname "$apk")" && sha256sum --check --strict "$apk_name.sha256")
else
  (cd "$(dirname "$apk")" && shasum -a 256 -c "$apk_name.sha256")
fi

ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
apksigner="$ANDROID_HOME/build-tools/35.0.0/apksigner"
if [[ ! -x "$apksigner" ]]; then
  echo "error: apksigner is required to verify the release certificate" >&2
  exit 1
fi
expected_cert=$(tr -d '[:space:]' < "$repo_root/android/release-cert.sha256" | tr '[:upper:]' '[:lower:]')
actual_cert=$("$apksigner" verify --verbose --print-certs "$apk" | sed -n 's/.*Signer #1 certificate SHA-256 digest: \([0-9a-fA-F]\{64\}\).*/\1/p' | head -n 1 | tr '[:upper:]' '[:lower:]')
if [[ "$actual_cert" != "$expected_cert" ]]; then
  echo "error: APK signing certificate mismatch (expected $expected_cert, got ${actual_cert:-<none>})" >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

download_manifest() {
  local url
  url=$(gh release view "$tag" --json assets --jq '.assets[] | select(.name == "SHA256SUMS.txt") | .apiUrl')
  test -n "$url"
  gh api -H 'Accept: application/octet-stream' "$url" > "$work/SHA256SUMS.txt"
}
download_manifest
python3 "$repo_root/scripts/merge-sha256sums.py" \
  --base "$work/SHA256SUMS.txt" \
  --add "$apk_sha" \
  --require-release-set "$tag" \
  --output "$work/SHA256SUMS.merged.txt"
cp "$work/SHA256SUMS.merged.txt" "$work/SHA256SUMS.txt"

# Verify the APK entry in the merged SHA256SUMS.txt directly against the APK bytes.
awk -v f="$apk_name" '$2==f {print}' "$work/SHA256SUMS.txt" > "$work/selected-apk.sha256"
test "$(wc -l < "$work/selected-apk.sha256")" -eq 1
cp "$apk" "$work/$apk_name"
if command -v sha256sum >/dev/null 2>&1; then
  (cd "$work" && sha256sum --check --strict selected-apk.sha256)
else
  (cd "$work" && shasum -a 256 -c selected-apk.sha256)
fi

gh release upload "$tag" --clobber "$apk" "$apk_sha" "$work/SHA256SUMS.txt"

# Re-download SHA256SUMS.txt from GitHub Release and validate the published 4-asset manifest.
rm -f "$work/SHA256SUMS.txt"
download_manifest
python3 "$repo_root/scripts/merge-sha256sums.py" \
  --base "$work/SHA256SUMS.txt" \
  --require-release-set "$tag" \
  --output "$work/SHA256SUMS.verified.txt"

cmp "$work/SHA256SUMS.merged.txt" "$work/SHA256SUMS.txt"

echo "Uploaded $apk_name, $apk_name.sha256, and updated SHA256SUMS.txt for $tag:"
cat "$work/SHA256SUMS.txt"
