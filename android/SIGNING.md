# UnRattle Android Release Signing & Upgrades

UnRattle (`net.unrattle.playground`) uses an **offline, local-only release signing key**. Private keys and keystore passwords are never committed to Git, logged, or uploaded to GitHub Actions CI.

CI (`ci.yml`) continues to build disposable `unrattle-test.apk` artifacts for automated checks only.

## Official Release Certificate (Public Fingerprint)

Every official release APK must be signed by the same long-term RSA-4096 certificate:

- **Package**: `net.unrattle.playground`
- **Alias**: `unrattle-release`
- **Subject / Issuer**: `CN=UnRattle Android Release, O=wnzai`
- **Algorithm**: `SHA256withRSA` (4096-bit RSA, PKCS12, 10,000-day validity)
- **SHA-256 Digest**: `B0:34:94:A5:0F:8E:AA:3B:30:65:8E:4C:B5:33:00:34:A9:B2:63:A7:D3:09:A6:B4:28:40:CF:97:BD:47:85:59`
- **SHA-1 Digest**: `DA:CF:1E:7F:CE:E6:3C:4F:D9:7D:67:44:FC:0D:AD:1E:75:DD:41:3C`

The pinned SHA-256 digest is stored in [`release-cert.sha256`](release-cert.sha256) and verified automatically by `scripts/build-android-release.sh`.

Users can independently verify any downloaded APK:

```sh
apksigner verify --verbose --print-certs unrattle-android-v0.6.37-vc637-release.apk
shasum -a 256 -c unrattle-android-v0.6.37-vc637-release.apk.sha256
```

## Offline Local Build & Sign Workflow

### Prerequisites

- Rust 1.88+ with `wasm32-unknown-unknown` target and `wasm-bindgen-cli 0.2.130`
- JDK 17+ (`javac`, `keytool`)
- Android SDK 35 (`platforms;android-35` and `build-tools;35.0.0`)
- Local protected keystore at `~/Library/Application Support/wnzai-android-signing/unrattle-release.p12` (`chmod 600` inside `chmod 700` directory)
- macOS Keychain entry: service `net.unrattle.playground.android-release-keystore`, account `unrattle-release` (or on Linux/offline machines, set `UNRATTLE_RELEASE_KS_PASS_FILE` to a `0400` file containing the password)

### Build and Sign

```sh
export JAVA_HOME=/opt/homebrew/opt/openjdk@17
export PATH="$JAVA_HOME/bin:$PATH"
export ANDROID_HOME="$HOME/Library/Android/sdk"
RUSTUP_TOOLCHAIN=1.88 sh scripts/build-wasm.sh
bash scripts/build-android-release.sh
```

Outputs (gitignored under `target/`):
- `target/unrattle-android-v<versionName>-vc<versionCode>-release.apk`
- `target/unrattle-android-v<versionName>-vc<versionCode>-release.apk.sha256`

Attach the signed APK to the draft GitHub Release and merge its digest into `SHA256SUMS.txt` (while keeping the standalone `.apk.sha256` asset):

```sh
bash scripts/attach-android-release.sh "v<versionName>" "target/unrattle-android-v<versionName>-vc<versionCode>-release.apk"
```

The script uploads the APK, re-uploads the merged 4-line `SHA256SUMS.txt` with `--clobber`, downloads the manifest and all four assets back, and runs `sha256sum --check --strict`. It exits non-zero if any step fails. If an APK was attached by hand, repair only the manifest with `bash scripts/attach-android-release.sh --manifest-only "v<versionName>"`.

## Version Upgrades

1. Increment `android:versionCode` strictly monotonically in `android/AndroidManifest.xml` (e.g. `501` -> `502`) and update `android:versionName` to match `Cargo.toml`.
2. Build WASM (`scripts/build-wasm.sh`) and sign with the same `unrattle-release.p12` keystore.
3. Verify both fresh installation and in-place upgrade (`adb install -r`) on an isolated emulator before publishing.

## Migration from Test APKs (`unrattle-test.apk`)

Earlier CI builds (`unrattle-test.apk`) used a disposable per-build test key (`CN=UnRattle Test`). Android enforces signature continuity per package name, so installing a release-signed APK directly over `unrattle-test.apk` fails with `INSTALL_FAILED_UPDATE_INCOMPATIBLE`.

**One-time migration steps:**
1. If you have any unsaved work open in the UnRattle editor, tap **Download .zip** to export your generated project to device storage first. (UnRattle does not persist edits internally and sets `android:allowBackup="false"`, so exported ZIPs and source `.rt` files in device storage are unaffected by uninstall.)
2. Uninstall the test build (`Settings -> Apps -> UnRattle -> Uninstall`, or `adb uninstall net.unrattle.playground`).
3. Install the official release-signed APK.
4. All subsequent release builds signed with the official release key upgrade cleanly in place.

## Keystore Backup & Disaster Recovery

- **Storage**: Keep `unrattle-release.p12` only on the maintainer's encrypted local disk (`chmod 600` inside `chmod 700` directory) and store its passphrase in the OS keychain (`login.keychain-db`).
- **Offline Backup**: Maintain at least two encrypted offline backups (e.g., encrypted USB drive in a secure location + encrypted password manager vault) storing:
  1. `unrattle-release.p12` (verified via `shasum -a 256`)
  2. The keystore passphrase (stored separately from the `.p12` file)
  3. The public certificate fingerprint (`android/release-cert.sha256`)
- **Restore on a New Maintainer Machine**:
  1. Copy `unrattle-release.p12` into `~/Library/Application Support/wnzai-android-signing/` with `chmod 700` on the directory and `chmod 600` on the file.
  2. Import the passphrase into macOS Keychain under service `net.unrattle.playground.android-release-keystore` and account `unrattle-release` (via `security -i` stdin, never in shell history or CLI arguments).
  3. Run `bash scripts/build-android-release.sh` and confirm `apksigner verify` matches `android/release-cert.sha256`.
- **If the Private Key Is Permanently Lost or Compromised**:
  - Android cannot perform an in-place signature replacement without the previous private key.
  - Generate a new release key, update `android/release-cert.sha256`, publish a security/migration advisory with the new public fingerprint, and instruct users to export any open work and perform a clean uninstall/reinstall (or migrate to a new `package` ID if side-by-side migration is required).
