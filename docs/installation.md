# Install, update, and release UnRattle

## Prebuilt binaries

Use the archive for your platform from [GitHub Releases](https://github.com/wnzai/unrattle/releases). Each archive (and the official signed Android release APK) has a companion `.sha256` file. The release also includes `SHA256SUMS.txt` covering all three CLI archives and the official signed Android release APK. On Linux, run `sha256sum --check --ignore-missing SHA256SUMS.txt` in the directory containing the files you downloaded (or `sha256sum --check SHA256SUMS.txt` when all four are present). Linux x86_64 builds target glibc on Ubuntu 22.04, macOS arm64 builds target Apple Silicon (built on macOS 15), and Windows x86_64 builds target MSVC.

On Linux x86_64 or macOS arm64, without a checkout:

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.35/scripts/install.sh | sh -s -- v0.6.35
export PATH="$HOME/.local/bin:$PATH"
```

Or from a checkout of this repository:

```sh
sh scripts/install.sh
# Or choose an explicitly published version:
sh scripts/install.sh v0.6.35
"$HOME/.local/bin/unrattle" --version
```

The installer uses public HTTPS downloads and verifies SHA-256 before replacing the executable. It installs to `$HOME/.local/bin` by default. Set `UNRATTLE_BIN_DIR` to an absolute path to use a different directory. Add the chosen directory to `PATH` to run `unrattle` by name. No API key is required. Building the converted project needs a Rust toolchain with `cargo` (Rust 1.88 or later), for example from [rustup](https://rustup.rs).

### Signatures and OS prompts (macOS & Windows)

- **macOS (Apple Silicon):** Prebuilt CLI binaries are linker ad-hoc signed (not Apple-notarized). Installing via `curl ... | sh` in a terminal avoids browser download quarantine. If you download the `.tar.gz` through a web browser, macOS Gatekeeper may block launching the extracted binary — prefer `scripts/install.sh`, build from source with Cargo, or explicitly allow the verified binary in **System Settings → Privacy & Security** after checking its SHA-256.
- **Windows (x86_64):** Prebuilt Windows binaries are not Authenticode-signed, so Windows SmartScreen may show a warning on first run. Verify the `.zip.sha256` digest before extracting, or build from source with Cargo.
- **Android APK:** Official release APKs are signed with the pinned long-term release key documented in [`android/SIGNING.md`](../android/SIGNING.md) (`android/release-cert.sha256`) and request zero permissions.

On Windows, download the `.zip` and its matching `.zip.sha256` into the same directory. Use PowerShell from that directory and set `$archive` to the filename for the published version you downloaded:

```powershell
$archive = 'unrattle-v0.6.35-x86_64-pc-windows-msvc.zip'
$digest = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
$expected = (Get-Content -LiteralPath "$archive.sha256" -Raw).TrimEnd()
if ($expected -cne "$digest  $archive") { throw 'SHA-256 verification failed' }
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\UnRattle'
Expand-Archive -LiteralPath $archive -DestinationPath $installDir -Force
& (Join-Path $installDir 'unrattle.exe') --version
```

Add the installation directory to your user `Path` to run `unrattle` by name.

## Install from source

Use Rust 1.88 or later. Run the Cargo command from the checkout root so Cargo uses the included configuration and vendored dependencies.

```sh
git clone --branch v0.6.35 --depth 1 https://github.com/wnzai/unrattle.git
cd unrattle
cargo install --locked --offline --path .
unrattle --version
```

This package uses GitHub distribution and has Cargo registry publishing disabled.

## Checking for updates & upgrading

UnRattle never performs silent installations and never uploads source code or user telemetry.

### CLI (`unrattle`)

- **Manual check, toolchain doctor & verified upgrade steps:**
  ```sh
  unrattle update          # or: unrattle check-update [--offline] [--json]
  unrattle doctor          # check CLI updates + local rustc (1.88+), cargo, and curl readiness
  ```
  Queries GitHub Releases (`https://api.github.com/repos/wnzai/unrattle/releases/latest`, ignoring prereleases and drafts) and prints the SHA-256-verified upgrade command and release URL. Add `--offline` to skip network checks or `--json` for machine-readable output.
- **Non-intrusive 6-hour interactive reminder:** On interactive TTY runs (`convert` / `new`), UnRattle checks at most once every 6 hours (cached in your OS user cache directory, e.g. `$XDG_CACHE_HOME/unrattle`, `~/Library/Caches/unrattle`, or `%LOCALAPPDATA%\unrattle\cache`; overridable via `UNRATTLE_CACHE_DIR` / `UNRATTLE_CONFIG_DIR`) with a `<= 2s` timeout and prints one concise upgrade line to `stderr` only when a newer stable version is published. Offline errors, timeouts, 404s, and API rate limits degrade silently and never block local conversion. `--json`, `--offline`, `--quiet`, `--version`, `--help`, `CI=true`, `NO_UPDATE_NOTIFIER=1`, `UNRATTLE_NO_UPDATE_CHECK=1`, `UNRATTLE_OFFLINE=1`, and non-TTY pipes emit zero update traffic and zero extra output.
- **Managing preferences (preserved across upgrades):**
  ```sh
  unrattle update --status         # Show current config, cache path, and cached release info (offline)
  unrattle update --disable        # Turn off automatic reminders
  unrattle update --enable         # Turn automatic reminders back on
  unrattle update --skip 0.6.35     # Skip reminders for a specific stable version
  unrattle update --clear-skip     # Clear the skipped version
  ```
  Settings are saved in `config.toml` under `$XDG_CONFIG_HOME/unrattle/` (or `~/.config/unrattle/` on macOS/Linux, `%APPDATA%\unrattle\` on Windows, overridable via `UNRATTLE_CONFIG_DIR`) and remain intact when upgrading the binary.

### Browser Playground & offline PWA

- Open [unrattle.online/playground/](https://unrattle.online/playground/) (or the [GitHub Pages mirror](https://wnzai.github.io/unrattle/playground/)).
- When a newer Service Worker bundle or stable GitHub release is available, a non-intrusive banner offers **Refresh now** (verifying draft persistence before reload and restoring edits across subsequent reloads), **Release notes ↗**, **Skip**, **Dismiss (×)**, and an **Auto-check** toggle. Long-lived tabs also re-check the Service Worker when returning to focus or coming back online (throttled to avoid noise).
- Refresh uses a verified one-time session snapshot of the current project (plus other edited example drafts and multi-crate state when within the 256 Ki UTF-16 limit). If the serialized project exceeds 256 Ki UTF-16 code units or the browser cannot verify the snapshot, the Playground pauses the refresh. Choose **Save source ZIP**, verify the download, close the Playground tabs, reopen and import the ZIP. The normal import limits still apply (256 files and 1 MiB of source). For larger edits, extract the ZIP locally and open the files separately.
- Older pages already open in a browser cannot protect edits during their first upgrade. Before refreshing those pages, save edited files locally. The Cargo ZIP contains conversion output, so keep the original source separately.
- Click **Check updates** in the footer at any time to check manually. Automatic release checks are rate-limited to once per 6 hours, respect offline mode, ignore prereleases, and upload zero user data.

### Android APK

- The Android APK requests **zero permissions** (no `INTERNET` permission) and performs no background network requests.
- Tap **Releases / Updates ↗** in the app footer to open `https://github.com/wnzai/unrattle/releases/latest` in your device's system browser, compare the footer version (`vX.Y.Z`) with the latest release, and download the matching signed `.apk` + `.sha256`.
- Official release APKs (`v0.6.0+`) share the same pinned release signing key (`android/release-cert.sha256`), so installing a newer official APK upgrades cleanly in place and preserves stored language preferences.

### Upgrading from older versions (`v0.1.0` – `v0.6.3`)

Versions prior to `v0.6.4` did not include built-in update checks:

- **CLI (macOS arm64 / Linux x86_64):** Run the verified installer targeting the new release (or omit the tag from a checkout to install latest stable):
  ```sh
  curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.4/scripts/install.sh | sh -s -- v0.6.4
  ```
- **CLI (Windows x86_64):** Download the v0.6.4 `.zip` and `.zip.sha256`, verify SHA-256, and re-run `Expand-Archive ... -Force` into `%LOCALAPPDATA%\Programs\UnRattle`.
- **CLI (source build):** Pull or clone `v0.6.4` and re-run `cargo install --locked --offline --path .`.
- **Browser Playground / offline PWA:** Visit the Playground while online and close/reopen the tab once so the pre-v0.6.4 Service Worker hands over control to `unrattle-playground-0.6.4-1` (subsequent updates show the in-page **Refresh now** banner automatically).
- **Android APK:**
  - From official release APKs (`v0.6.0`–`v0.6.3`): download `unrattle-android-v0.6.4-vc604-release.apk` + `.sha256`, verify the checksum, and install directly over the existing app (`adb install -r` or tap the APK).
  - From disposable CI `unrattle-test.apk` builds: export any open work first, uninstall the test APK, then install the official release APK.

## Release workflow

[Release](../.github/workflows/release.yml) runs the integration suite and a locked, offline release build on each platform using Rust 1.88.0. It checks each executable's help and version before packaging it with the license and printing exact asset byte/KB sizes. A manual run produces downloadable workflow artifacts. A push of a matching stable `vMAJOR.MINOR.PATCH` tag builds the archives, verifies the three CLI artifact pairs, and creates a draft GitHub Release. The tag must match the version in `Cargo.toml`. The publishing job alone receives write permission.

To the draft, attach the offline-signed Android release APK using `bash scripts/attach-android-release.sh <tag> <signed-apk>` (which uploads the `.apk` and `.apk.sha256` and updates `SHA256SUMS.txt` to include all four assets, then downloads the manifest and assets back and runs `sha256sum --check --strict`). If an APK was attached by hand, run `bash scripts/attach-android-release.sh --manifest-only <tag>` to replace only `SHA256SUMS.txt`. Verify all four packages against the manifest, then publish with `gh release edit <tag> --draft=false`. Calibrate documented download sizes across all 8 READMEs, `site/index.html`, and `site/home.js` with `python3 scripts/sync-release-sizes.py --apply --from-release <tag>` and verify with `--check --from-release <tag>` in the follow-up documentation PR. CI checks the measured sizes when the Cargo version matches the latest stable release. Pages keeps the release checkout pinned and applies the published sizes before staging, including when redeploying the latest tag from the main workflow.

A failed publication can leave a draft. Inspect the draft and its assets before retrying. The workflow refuses to overwrite an existing release. CI status and workflow artifacts are separate from published releases.
