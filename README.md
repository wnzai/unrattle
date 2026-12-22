<div align="center">

**English** · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg" />
  <img src="docs/assets/logo.svg" alt="UnRattle" width="320" />
</picture>

### Convert Rattle to a runnable Rust 2024 Cargo project in one command.

Drop a file or folder into the browser, or import a public GitHub .rt link, preview the files and download the ZIP.

Local files work offline · `MIGRATION.md` · `#![dialect(Rust)]`

**`unrattle new hello && unrattle hello --run`**

[![CI](https://github.com/wunianze666-netizen/unrattle/actions/workflows/ci.yml/badge.svg)](https://github.com/wunianze666-netizen/unrattle/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/wunianze666-netizen/unrattle?label=Release&color=b4470f)](https://github.com/wunianze666-netizen/unrattle/releases/latest)
[![License](https://img.shields.io/github/license/wunianze666-netizen/unrattle?label=License&color=4a505b)](LICENSE)
[![Rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fwunianze666-netizen%2Funrattle%2Fmain%2FCargo.toml&query=%24.package%5B%27rust-version%27%5D&label=Rust&suffix=%2B&color=b4470f)](Cargo.toml)

**[▶ Try in browser](https://wunianze666-netizen.github.io/unrattle/playground/) · [Quick start](#quick-start) · [Install](docs/installation.md) · [Website](https://wunianze666-netizen.github.io/unrattle/) · [Support matrix](docs/support-matrix.md) · [Upstream measurements](#upstream-measurements) · [Offline demo](demo/index.html)**

[Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

</div>

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.svg" />
  <img src="docs/assets/hero.svg" alt="Upstream Rattle word_frequency source next to the Rust that UnRattle generates; only the dialect line changes. 76 of 97 upstream programs print identical output after conversion, at 10.7 ms per 1,000 lines." width="1200" />
</picture>
</div>

<p align="center">
  <a href="https://wunianze666-netizen.github.io/unrattle/playground/"><b>▶ Try it in your browser</b></a>
  <br />
  <sub>No install. The converter runs locally as WebAssembly; your code is never uploaded.</sub>
</p>

<p align="center">
  <a href="https://wunianze666-netizen.github.io/unrattle/playground/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-dark.png" />
      <img src="docs/assets/playground.png" alt="UnRattle Playground: Rattle source on the left with rejected lines 3 and 5 highlighted, the strict-mode report on the right, and strict, checked and audit mode switches." width="900" />
    </picture>
  </a>
</p>

<p align="center">
  <img src="docs/assets/terminal.gif" alt="Animated terminal recording: unrattle new, unrattle convert, cargo run, output identical to upstream expected.txt, and a strict-mode rejection naming linear_drop.rt line 3." width="860" />
  <br />
  <sub>Recording rendered with <a href="https://github.com/asciinema/agg">agg</a> from real command output (<a href="scripts/brand/gif.sh"><code>scripts/brand/gif.sh</code></a>): <code>new</code>, convert, <code>cargo run</code> matching upstream, and a strict rejection with its line number.</sub>
</p>

> **Proofs are not inherited.** The generated Rust carries none of Rattle's
> formal guarantees. AnTT files and complex proofs must be migrated by hand;
> UnRattle reports them and does not translate them.

## `unrattle <target>` · v0.3.0

Omit `--out` to create a new sibling directory (`hello` → `hello-rs`, `foo.rt` → `foo-rs`). URLs write under the current directory. If the destination exists, choose another with `--out`. Use `--check` to compile-check or `--run` to run after conversion. Cargo failure returns 1 and keeps the project. Neither option works with `--audit`.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **Only check or run trusted code. Cargo runs offline without a sandbox.** Local files stay in this browser. Only GitHub imports contact raw.githubusercontent.com.

- CLI · `curl` · HTTPS · `github.com/…/blob/…/*.rt` / `raw.githubusercontent.com/…/*.rt` · 1 MiB · 15 s
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## Playground

[https://wunianze666-netizen.github.io/unrattle/playground/](https://wunianze666-netizen.github.io/unrattle/playground/) runs the converter in the browser. It is the
same `unrattle::project::migrate` code as the CLI, compiled to WebAssembly
(`wasm/`), with local processing.

- Edit Rattle source on the left; the generated Rust, `MIGRATION.md` and
  `Cargo.toml` update on the right. Rejected lines are highlighted with their reason.
- Switch between strict, checked and audit. Pick one of 12 samples, 6 upstream
  `first_programs`, or 4 inputs that are rejected on purpose.
- Download the generated Cargo project as a `.zip`, or share the code in the URL hash.
- Eight languages on both pages. The browser language is the default. Select a language or use `?lang=ja` to remember a preference. Light and dark follow the system.

Baseline measured on 2026-12-22, Apple M5, headless Chrome, against the deployed build:

| | |
| --- | --- |
| WebAssembly size | Deployed v0.2.0 `unrattle_wasm_bg.wasm` (built by the Pages workflow on Linux): 830,131 bytes, **266 KB with gzip -9** (265,802 bytes), 273 KB (272,852 bytes) as served by GitHub Pages with gzip; plus 2.8 KB gzipped JS glue. The local macOS v0.3.0 build is 830,131 bytes, 266 KB (265,859 bytes) with gzip -9. |
| Speed in the browser | `rattle/library/std`, 76,975 lines: 1.61 s, **21.0 ms per 1,000 lines** (CLI: 10.7 ms) |
| wasm vs CLI | Byte-identical report, `Cargo.toml` and sources in all 3 modes: 177/177 runs over every fixture (checked in CI) and 2,070/2,070 runs over all 690 upstream crate directories |

Reproduce:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
cargo build --release --offline --locked
sh scripts/build-wasm.sh                      # prints raw and gzip sizes
node wasm/tests/parity.mjs site/playground/pkg target/release/unrattle tests/fixtures/samples/*
node site/playground/tests/bench.mjs "<chrome>" site/playground/pkg /tmp/rattle/rattle/library/std audit
python3 -m http.server 8770 --directory site &
node site/playground/tests/e2e.mjs "<chrome>" http://127.0.0.1:8770/ target/release/unrattle
```

## Quick start

You need a Rust toolchain (`cargo`, Rust 1.88 or later, from
[rustup](https://rustup.rs)) to build the generated project. UnRattle itself is
a single binary with no other dependencies.

**1. Install** the release binary (Linux x86_64, macOS Apple Silicon). The
script verifies the archive's SHA-256 and installs to `~/.local/bin`:

```sh
curl -fsSL https://raw.githubusercontent.com/wunianze666-netizen/unrattle/main/scripts/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

On Windows, or to build from source, see the [installation guide](docs/installation.md).

**2. Create** an example Rattle crate, or use your own crate directory
(`src/main.rt` or `src/lib.rt`, each `.rt` file starting with `#![dialect(Rust)]`):

```sh
unrattle new hello
```

v0.3.0 includes `unrattle new` and migration fixes. [Build from source](docs/installation.md#install-from-source).

**3. Convert and run:**

```sh
unrattle convert hello --out hello-rs
cd hello-rs && cargo run
```

If a file uses something UnRattle cannot translate, `convert` writes nothing,
prints each blocker as `file:line: reason [rejected]` and exits with status 1.
Add `--audit` to write that report to `MIGRATION.md` instead.

| Command | Result |
| --- | --- |
| `unrattle convert <file-or-dir> --out <dir>` | Strict conversion (default) |
| `unrattle convert <file-or-dir> --out <dir> --checked` | Also lowers simple contracts to runtime assertions |
| `unrattle convert <file-or-dir> --out <dir> --audit` | Writes only `MIGRATION.md` |
| `unrattle new <dir>` | Writes an example crate |
| `unrattle --help`, `unrattle --version` | Usage, version |

Exit status is 0 on success, 1 when conversion is blocked, and 2 for usage or
I/O errors. `--out` must be a new or empty directory outside the input, and
UnRattle never overwrites existing files.

## At a glance

- **Narrow scope.** It handles a restricted subset of Rattle's *Rust dialect*
  (`#![dialect(Rust)]` or `.rs` files). AnTT files, ghost syntax, verification
  attributes and complex proofs are reported for manual migration. They are not translated.
- **Auditable.** Each retained attribute, lowered marker, added assertion and
  rejected construct is listed with its file, line and reason.
- **Measured on upstream.** On Rattle commit `3237c14`, 76 of the 97 upstream
  programs that have an `expected.txt` and a `src/` convert, build and print
  exactly the expected output. 19 are blocked with a report and 2 convert but
  fail to build. See [Upstream measurements](#upstream-measurements).
- **No proof carryover.** Rattle's formal guarantees do not transfer to the
  generated Rust. Checked mode adds runtime assertions for one narrow contract
  pattern, and they only fire on executed calls.

## Modes

| Mode | Flag | Writes | Exit code |
| --- | --- | --- | --- |
| Strict | (default) | Cargo project + `MIGRATION.md`, only if every input is eligible | nonzero on any blocker, report on stderr, nothing written |
| Checked | `--checked` | Same as strict, but lowers supported contracts to runtime assertions | nonzero on remaining blockers |
| Audit | `--audit` | `MIGRATION.md` only, with strict eligibility | `0` once the audit completes, even with blockers |

**Checked** accepts `requires { x ≡ 7 }` for a plain unsigned integer
parameter and `ensures { result ≡ 7 }` for an unsigned return type with a
single integer literal or identifier as its body. The constant must fit the
parameter or return type. These patterns require whitespace around `≡`. Checks are limited to plain free functions and remain
active in release builds. Other contracts still block conversion.

## Input and output

The converter builds with Rust 1.88 or later. A directory should contain a
`main.rt`, `lib.rt`, `main.rs` or `lib.rs` at its root or under `src/`.
A directory with exactly one top-level source in either location can use a
custom entry filename. A custom entry with a top-level `main` becomes a binary.
Other custom entries become libraries. Generated Cargo targets use project-relative paths.
The converter keeps source-relative module paths and changes `.rt` extensions
to `.rs`. Each `.rt` file must declare `#![dialect(Rust)]` explicitly.
A single input file is treated as a standalone Cargo target, so a file with
`mod name;` is rejected; convert its crate directory instead. Every `mod name;`
must have a matching `name.rt`, `name.rs` or `name/mod.*` file. Symlinked source
files are followed. The Cargo package is named after the input directory when
that is a valid crate name, otherwise `migrated-rattle`.

Library crates nested in the input, such as Bazel dependencies under
`name/src/lib.rs`, are not converted as dependencies. A source that refers to
one (`name::item`) is rejected. A `BUILD.bazel` next to the input that sets
`crate_edition`, `crate_features`, `crate_env` or `debug_assertions` is rejected
too, because those settings change the program's meaning.

The output path must be new or empty and outside the input directory. A converted project contains
`Cargo.toml`, `src/…` and `MIGRATION.md`. Generated projects enable overflow
checks and abort on panics in Cargo's dev and release profiles:

```toml
[profile.dev]
overflow-checks = true
panic = "abort"

[profile.release]
overflow-checks = true
panic = "abort"
```

The report records retained attributes, lowered dialect markers and assertions,
and rejected constructs with input-relative file paths, line numbers, and reasons.
Example lines from `tests/fixtures/contracts.rt` in strict mode:

```text
contracts.rt:1: #![dialect(Rust)] expressed by the Cargo Rust 2024 edition and replaced with a source comment. [lowered]
contracts.rt:4: requires requires migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

## Limitations

Output is syntax-checked only. Cargo dependency resolution, macro expansion,
module resolution, target-specific behavior, and Rattle standard-library
differences still need review. There is no proof carryover. Ghost syntax, AnTT
files, Rattle verification attributes, unsafe code, and Rattle's numeric `main`
exit status are reported for manual migration. For directory inputs the
converter looks for AnTT sidecars throughout the tree. Single-file inputs cover
the given file.

## Offline tests

Cargo dependencies are vendored under `vendor/` and `.cargo/config.toml`
redirects crates.io to them, so no network access is needed.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

`tests/cli.rs` holds 15 integration tests. They build and run generated projects
offline:

- all 26 upstream `tests/first_programs`, unmodified, whose stdout must match
  upstream's `expected.txt` byte for byte ([provenance](tests/fixtures/official/README.md));
- the 12 example crates in [`tests/fixtures/samples`](tests/fixtures/samples), one per
  language area, against their `expected.txt`;
- the 10 inputs in [`tests/fixtures/rejected`](tests/fixtures/rejected), each of which must
  fail with a specific line and reason and write nothing;
- CLI help, version, usage errors, exit codes, `unrattle new` and overwrite protection.

The [support matrix](docs/support-matrix.md) lists each sample and rejection.

CI: [.github/workflows/ci.yml](.github/workflows/ci.yml) runs the same two
commands.

## Upstream measurements

Measured on 2026-12-22 against [anthropics/rattle](https://github.com/anthropics/rattle)
at `3237c1496bb7566637d2bacf51c67d8c984d4e56`, on an Apple M5 with a release build:

| Corpus | Result |
| --- | --- |
| Programs with `expected.txt` and `src/` under `rattle/tests` and `rattle/examples` (97) | 76/97 match upstream output (78%), 19 blocked with a report, 2 convert but fail to build, 0 print different output |
| `tests/first_programs` (26) | 26 match upstream output |
| All crate directories (`src/main.*` or `src/lib.*`) under `rattle/tests` and `rattle/examples` (690) | 166/690 pass strict conversion (24%); most others are plain Rattle with contracts and proofs |

The two build failures are `language/futures/many_awaits` (a future that is
`Send` in Rattle but not in Rust) and `language/hidden/stores` (an `async fn` in
a trait used as `dyn`). UnRattle checks syntax only, so it cannot detect these.

Speed: converting all 690 crate directories, 76,595 source lines, takes 2.97 s,
38.8 ms per 1,000 lines including one process start per crate. On a single large
input, `rattle/library/std` (76,975 lines, audit mode), it takes 0.82 s, 10.7 ms
per 1,000 lines.

To reproduce:

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

[Installation and release guide](docs/installation.md) · [Architecture](docs/architecture.md) ·
[Support matrix](docs/support-matrix.md) · [Migration guide](docs/migration-guide.md) ·
[Website and Pages deployment](site/README.md)

## Website and demo

[site/index.html](site/index.html) is the landing page, published at
<https://wunianze666-netizen.github.io/unrattle/>. It loads its CSS, scripts and images from the same origin, and makes no third-party requests. [site/README.md](site/README.md)
explains local preview, the Pages workflow, and the brand assets.

[demo/index.html](demo/index.html) is a single static page with no external
requests. Open it straight from disk. Its code samples come from
`tests/fixtures/` and the converter's output for those files. Nothing on the
page is computed live.

Logo, hero, terminal recording and the 1280×640 social preview are in
[docs/assets/](docs/assets/). The generators are in [scripts/brand/](scripts/brand/),
and [site/README.md](site/README.md#brand-assets) lists each file.

## License

MIT, see [LICENSE](LICENSE). Upstream fixtures keep their Apache-2.0 license
and notice in `tests/fixtures/official/`.
