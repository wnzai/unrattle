#!/bin/sh
# Run after scripts/build-wasm.sh with JDK 17 and Android SDK 35.
set -eu
cd "$(dirname "$0")/.."
tools="${ANDROID_HOME:?Set ANDROID_HOME}/build-tools/35.0.0"
platform="$ANDROID_HOME/platforms/android-35/android.jar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
assets="$work/assets"
app="$assets/playground"
mkdir -p "$app/pkg" "$work/res/drawable" "$work/classes" target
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
# Disposable test identity. No signing material leaves this temporary directory.
keytool -genkeypair -keystore "$work/test.p12" -storepass android -alias test \
  -keyalg RSA -keysize 2048 -validity 365 -dname "CN=UnRattle Test"
apk=target/unrattle-test.apk
"$tools/apksigner" sign --ks "$work/test.p12" --ks-pass pass:android --out "$apk" "$work/aligned.apk"
"$tools/apksigner" verify --verbose "$apk"
"$tools/aapt2" dump badging "$apk" > "$work/badging"
grep -F "versionName='$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)'" "$work/badging"
grep -F "launchable-activity: name='net.unrattle.playground.MainActivity'" "$work/badging"
if grep -q '^uses-permission:' "$work/badging"; then exit 1; fi
unzip -p "$apk" assets/playground/pkg/unrattle_wasm_bg.wasm | cmp - "$app/pkg/unrattle_wasm_bg.wasm"
