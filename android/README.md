# Android APK · v0.6.25

Official release APKs (`unrattle-android-v0.6.25-vc625-release.apk` and its `.sha256` checksum) are published on [GitHub Releases](https://github.com/wnzai/unrattle/releases/tag/v0.6.25) and signed offline with a dedicated long-term release key so future versions upgrade cleanly in place — see [SIGNING.md](SIGNING.md) for the pinned public certificate fingerprint, offline signing workflow, migration from test APKs, and keystore recovery. CI continues to build a separate disposable **unrattle-android-test-apk** (`unrattle-test.apk`, fresh key per build) from [CI runs](https://github.com/wnzai/unrattle/actions/workflows/ci.yml) for automated verification only.

Install on a device with Android 8+ and an up-to-date Android System WebView (Chromium 114+ recommended for deflated ZIPs). WebView 91 lacks required WASM support. If switching from a disposable `unrattle-test.apk` to an official release APK, export any open work and uninstall the test build first.

The APK includes examples, the editor and the same WASM module tested by CI. It requests no permissions. Open a local UTF-8 .rt or .rs file or a ZIP through the Android document picker. Choose **Download .zip** to save the generated project or a report-only ZIP through the system dialog. The app limits exports to 12 MiB. It does not persist edits or request access to an entire folder. The system picker may offer third-party storage providers. Use device storage for offline work.

Use the [browser PWA](https://unrattle.pages.dev/playground/) (faster in mainland China, with [unrattle.online](https://unrattle.online/playground/) and [GitHub Pages](https://wnzai.github.io/unrattle/playground/) mirrors) or [Node kit](../docs/repository-import.md) for GitHub imports and directory selection. The APK disables remote navigation, file URLs, network loads and sharing. Only bundled assets are served at the app's internal HTTPS origin. The JavaScript bridge accepts a ZIP for user-directed export, exposes a manual **Releases / Updates ↗** button in the footer (next to the installed `vX.Y.Z` version badge) that opens `https://github.com/wnzai/unrattle/releases/latest` in the system browser via `Intent.ACTION_VIEW` (requiring zero network permissions), and exposes no file read operation. Official release APKs (`v0.6.0`+) share the pinned signing key in `android/release-cert.sha256` and upgrade cleanly in place while preserving your stored language preference; export any unsaved edits via **Download .zip** before installing an update.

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
