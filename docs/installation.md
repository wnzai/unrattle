# Install and release UnRattle

## Prebuilt binaries

Use the archive for your platform from [GitHub Releases](https://github.com/wunianze666-netizen/unrattle/releases). Each archive has a companion `.sha256` file. The release also includes `SHA256SUMS.txt` for all three archives. On Linux, run `sha256sum --check SHA256SUMS.txt` in the directory containing all three downloads. Linux x86_64 builds target glibc on Ubuntu 22.04, macOS arm64 builds target Apple Silicon (built on macOS 15), and Windows x86_64 builds target MSVC.

On Linux x86_64 or macOS arm64, without a checkout:

```sh
curl -fsSL https://raw.githubusercontent.com/wunianze666-netizen/unrattle/v0.5.1/scripts/install.sh | sh -s -- v0.5.1
```

Or from a checkout of this repository:

```sh
sh scripts/install.sh
# Or choose an explicitly published version:
sh scripts/install.sh v0.5.1
"$HOME/.local/bin/unrattle" --version
```

The installer uses public HTTPS downloads and verifies SHA-256 before replacing the executable. It installs to `$HOME/.local/bin` by default. Set `UNRATTLE_BIN_DIR` to an absolute path to use a different directory. Add the chosen directory to `PATH` to run `unrattle` by name. No API key is required. Building the converted project needs a Rust toolchain with `cargo` (Rust 1.88 or later), for example from [rustup](https://rustup.rs).

On Windows, download the `.zip` and its matching `.zip.sha256` into the same directory. Use PowerShell from that directory and set `$archive` to the filename for the published version you downloaded:

```powershell
$archive = 'unrattle-v0.5.1-x86_64-pc-windows-msvc.zip'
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
git clone https://github.com/wunianze666-netizen/unrattle.git
cd unrattle
cargo install --locked --offline --path .
unrattle --version
```

Each published release will include a tag-specific version of this command. This package uses GitHub distribution and has Cargo registry publishing disabled.

## Release workflow

[Release](../.github/workflows/release.yml) runs the integration suite and a locked, offline release build on each platform using Rust 1.88.0. It checks each executable's help and version before packaging it with the license. A manual run produces downloadable workflow artifacts. A push of a matching stable `vMAJOR.MINOR.PATCH` tag builds the archives, verifies the three artifact pairs, and publishes the GitHub Release. The tag must match the version in `Cargo.toml`. The publishing job alone receives write permission.

A failed publication can leave a draft. Inspect the draft and its assets before retrying. The workflow refuses to overwrite an existing release. CI status and workflow artifacts are separate from published releases.
