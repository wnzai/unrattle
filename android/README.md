# Android test APK · v0.5.0

Download **unrattle-android-test-apk** from the [CI run](https://github.com/wunianze666-netizen/unrattle/actions/workflows/ci.yml) for the desired commit. Extract the artifact and install `unrattle-test.apk` on a test device with Android 8+ and an up-to-date Android System WebView (Chromium 114+ recommended for deflated ZIPs). WebView 91 lacks required WASM support. Each build has a new temporary signing identity, so uninstall an earlier test build first. This artifact is for sideloading and has no production signing key.

The APK includes examples, the editor and the same WASM module tested by CI. It requests no permissions. Open a local UTF-8 .rt or .rs file or a ZIP through the Android document picker. Choose **Download .zip** to save the generated project or a report-only ZIP through the system dialog. The app limits exports to 12 MiB. It does not persist edits or request access to an entire folder. The system picker may offer third-party storage providers. Use device storage for offline work.

Use the [browser PWA or Node kit](../docs/repository-import.md) for GitHub imports and directory selection. The APK disables remote navigation, file URLs, network loads and sharing. Only bundled assets are served at the app's internal HTTPS origin. The JavaScript bridge accepts a ZIP for user-directed export and exposes no read operation.

## Build from a checkout

Use macOS or Linux with JDK 17, zip, unzip, Android SDK command-line tools on PATH and ANDROID_HOME set to the SDK root. The app icon comes from `docs/assets/icon.png`. CI reuses the exact WASM artifact produced by the parity and Chrome job.

```sh
rustup toolchain install 1.88 --profile minimal --target wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
RUSTUP_TOOLCHAIN=1.88.0 sh scripts/build-wasm.sh
sdkmanager "platforms;android-35" "build-tools;35.0.0"
sh scripts/build-android.sh
adb install target/unrattle-test.apk
adb shell am start -n net.unrattle.playground/.MainActivity
```

The script compiles resources, Java and DEX, aligns and signs the APK, then verifies its signature, version, launcher, absence of permissions and embedded WASM bytes. The workflow is repeatable. Fresh keys and archive timestamps make APK hashes differ between builds.
