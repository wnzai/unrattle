#!/usr/bin/env bash
# Offline local release build & signing for UnRattle Android (net.unrattle.playground).
# Run after scripts/build-wasm.sh with JDK 17+, Android SDK 35 (build-tools;35.0.0,
# platforms;android-35), and the local protected release keystore.
set -euo pipefail

cd "$(dirname "$0")/.."

ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
tools="$ANDROID_HOME/build-tools/35.0.0"
platform="$ANDROID_HOME/platforms/android-35/android.jar"

if [[ ! -x "$tools/apksigner" || ! -f "$platform" ]]; then
  echo "error: Android SDK 35 (platforms;android-35 and build-tools;35.0.0) not found under $ANDROID_HOME" >&2
  exit 1
fi

if [[ ! -f site/playground/pkg/unrattle_wasm.js || ! -f site/playground/pkg/unrattle_wasm_bg.wasm ]]; then
  echo "error: WASM artifacts missing under site/playground/pkg/; run scripts/build-wasm.sh first" >&2
  exit 1
fi

KEYSTORE="${UNRATTLE_RELEASE_KEYSTORE:-$HOME/Library/Application Support/wnzai-android-signing/unrattle-release.p12}"
KEY_ALIAS="${UNRATTLE_RELEASE_KEY_ALIAS:-unrattle-release}"
KEYCHAIN_SERVICE="${UNRATTLE_KEYCHAIN_SERVICE:-net.unrattle.playground.android-release-keystore}"
OUT_DIR="${UNRATTLE_ANDROID_OUT_DIR:-target}"

if [[ ! -f "$KEYSTORE" ]]; then
  echo "error: release keystore not found at: $KEYSTORE" >&2
  echo "Set UNRATTLE_RELEASE_KEYSTORE to the protected local PKCS12 keystore path." >&2
  exit 1
fi

version_code=$(sed -n 's/.*android:versionCode="\([0-9][0-9]*\)".*/\1/p' android/AndroidManifest.xml | head -n 1)
version_name=$(sed -n 's/.*android:versionName="\([^"]*\)".*/\1/p' android/AndroidManifest.xml | head -n 1)
cargo_version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
if [[ -z "$version_code" || -z "$version_name" ]]; then
  echo "error: could not parse versionCode/versionName from android/AndroidManifest.xml" >&2
  exit 1
fi
if [[ "${UNRATTLE_ALLOW_VERSION_MISMATCH:-0}" != "1" && "$version_name" != "$cargo_version" ]]; then
  echo "error: AndroidManifest.xml versionName ($version_name) != Cargo.toml version ($cargo_version)" >&2
  exit 1
fi

expected_cert=$(tr -d '[:space:]' < android/release-cert.sha256 | tr '[:upper:]' '[:lower:]')
if [[ ! "$expected_cert" =~ ^[0-9a-f]{64}$ ]]; then
  echo "error: invalid pinned certificate digest in android/release-cert.sha256" >&2
  exit 1
fi

work=$(mktemp -d)
cleanup() {
  unset UNRATTLE_KS_PASS 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

assets="$work/assets"
app="$assets/playground"
mkdir -p "$app/pkg" "$work/res/drawable" "$work/classes" "$OUT_DIR"
cp docs/assets/icon.png "$work/res/drawable/"
cp site/apple-touch-icon.png site/favicon.ico site/language.js "$assets/"
cp site/playground/*.js site/playground/*.css site/playground/index.html site/playground/manifest.webmanifest site/playground/logo-mark.svg "$app/"
cp site/playground/pkg/unrattle_wasm.js site/playground/pkg/unrattle_wasm_bg.wasm "$app/pkg/"

"$tools/aapt2" compile --dir "$work/res" -o "$work/res.zip"
"$tools/aapt2" link -I "$platform" --manifest android/AndroidManifest.xml \
  -A "$assets" -o "$work/base.apk" "$work/res.zip"
javac --release 8 -classpath "$platform" -d "$work/classes" android/MainActivity.java
"$tools/d8" --min-api 26 --lib "$platform" --output "$work" "$work"/classes/net/unrattle/playground/*.class
(cd "$work" && zip -q base.apk classes.dex)
"$tools/zipalign" -f 4 "$work/base.apk" "$work/aligned.apk"

apk="$OUT_DIR/unrattle-android-v${version_name}-vc${version_code}-release.apk"

sign_args=(
  sign
  --ks "$KEYSTORE"
  --ks-key-alias "$KEY_ALIAS"
  --v1-signing-enabled true
  --v2-signing-enabled true
  --v3-signing-enabled true
  --out "$apk"
)

if [[ -n "${UNRATTLE_RELEASE_KS_PASS_FILE:-}" ]]; then
  if [[ ! -r "$UNRATTLE_RELEASE_KS_PASS_FILE" ]]; then
    echo "error: UNRATTLE_RELEASE_KS_PASS_FILE is not readable" >&2
    exit 1
  fi
  sign_args+=(--ks-pass "file:$UNRATTLE_RELEASE_KS_PASS_FILE")
elif [[ "$(uname -s)" == "Darwin" ]]; then
  UNRATTLE_KS_PASS=$(/usr/bin/security find-generic-password -a "$KEY_ALIAS" -s "$KEYCHAIN_SERVICE" -w)
  export UNRATTLE_KS_PASS
  sign_args+=(--ks-pass "env:UNRATTLE_KS_PASS")
else
  echo "error: set UNRATTLE_RELEASE_KS_PASS_FILE on non-macOS systems" >&2
  exit 1
fi

"$tools/apksigner" "${sign_args[@]}" "$work/aligned.apk"
unset UNRATTLE_KS_PASS

verify_out=$("$tools/apksigner" verify --verbose --print-certs "$apk")
printf '%s\n' "$verify_out"

actual_cert=$(printf '%s\n' "$verify_out" | sed -n 's/.*Signer #1 certificate SHA-256 digest: \([0-9a-fA-F]\{64\}\).*/\1/p' | head -n 1 | tr '[:upper:]' '[:lower:]')
if [[ "$actual_cert" != "$expected_cert" ]]; then
  echo "error: signing certificate SHA-256 mismatch!" >&2
  echo "  expected: $expected_cert" >&2
  echo "  actual:   ${actual_cert:-<none>}" >&2
  rm -f "$apk"
  exit 1
fi

"$tools/aapt2" dump badging "$apk" > "$work/badging"
grep -F "package: name='net.unrattle.playground' versionCode='${version_code}' versionName='${version_name}'" "$work/badging" >/dev/null
grep -F "launchable-activity: name='net.unrattle.playground.MainActivity'" "$work/badging" >/dev/null
if grep -q '^uses-permission:' "$work/badging"; then
  echo "error: unexpected Android permission found in release APK" >&2
  rm -f "$apk"
  exit 1
fi
unzip -p "$apk" assets/playground/pkg/unrattle_wasm_bg.wasm | cmp - "$app/pkg/unrattle_wasm_bg.wasm"

if command -v sha256sum >/dev/null 2>&1; then
  (cd "$OUT_DIR" && sha256sum "$(basename "$apk")" > "$(basename "$apk").sha256")
else
  (cd "$OUT_DIR" && shasum -a 256 "$(basename "$apk")" > "$(basename "$apk").sha256")
fi

echo "Release APK ready: $apk"
cat "${apk}.sha256"
