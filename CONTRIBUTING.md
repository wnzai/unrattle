# Contributing to UnRattle

Use [GitHub issues](https://github.com/wunianze666-netizen/unrattle/issues) for bugs and proposals. For sensitive reports, follow [SECURITY.md](SECURITY.md).

## Build and test offline

Run commands from the repository root. Install Rust 1.88 with rustfmt before disconnecting. Cargo uses the checked-in configuration, lockfiles and `vendor/` directory.

```sh
rustup toolchain install 1.88 --profile minimal --component rustfmt
export RUSTUP_TOOLCHAIN=1.88
cargo fmt --check
cargo test --offline --locked
cargo build --release --offline --locked
```

The integration suite builds and executes generated Rust from repository fixtures. Review changes to executable inputs before running tests.

## Check WebAssembly and the browser

Use Node.js 22, Python 3, Chrome or Chromium, `unzip` and `diff`. The first two commands require network access if the target and tool are missing. The remaining builds use vendored dependencies. Set `CHROME` to your browser executable.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
sh scripts/build-wasm.sh
node wasm/tests/parity.mjs site/playground/pkg target/release/unrattle \
  tests/fixtures/samples/* tests/fixtures/rejected/* tests/fixtures/*.rt \
  tests/fixtures/official/*.rt tests/fixtures/official/first_programs/* \
  tests/fixtures/project tests/fixtures/relative-entry tests/fixtures/proof.antt
```

Follow [the local preview steps](site/README.md#preview-locally) to stage the images, demo and Playground. Leave the server running and use a second terminal at the repository root.

```sh
CHROME="$(command -v google-chrome || command -v chromium)"
node site/playground/tests/e2e.mjs "$CHROME" http://127.0.0.1:8000/ target/release/unrattle
```

On macOS, set `CHROME='/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'` instead. The test runs headless. It intercepts the pinned GitHub URL and supplies a local HTTP fixture. Set `UNRATTLE_LIVE_GITHUB=1` for a real public download. The test also unpacks and runs a locally supplied sample ZIP after comparing its contents to CLI output. Append a temporary output directory to capture light and dark screenshots and check image loading and layout.

## Pull requests

- Explain the user-visible problem, the proposed behavior and how you tested it. Include a minimal example and regression test for conversion changes.
- Keep the CLI and WebAssembly output byte-identical. Add explicit diagnostics for unsupported inputs. Never imply that generated Rust inherits a proof.
- Update the support matrix, translations and changelog when behavior changes. Preserve fixture provenance and licenses.
- Keep generated packages, local paths, private input and credentials out of commits. For browser changes, verify both themes, narrow layouts and the same-origin policy.
