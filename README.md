<div align="center">

**English** · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

<br />

<a href="https://unrattle.online/?lang=en">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg" />
    <img src="docs/assets/banner-light.svg" width="100%" alt="UnRattle — Rattle locks code in. UnRattle breaks it out. Animated conversion pipeline from .rt + BUILD.bazel to standard Rust Cargo.toml + src/*.rs" />
  </picture>
</a>

<br />

### **Anthropic’s Rattle locks your code behind `.rt` and Bazel. UnRattle rips the lock off in milliseconds.**

**Want to run Anthropic Rattle’s example code without installing Bazel? Paste a GitHub subdirectory URL and get a standard Rust project ready for `cargo run` — conversion takes milliseconds (~1–2 s including GitHub download, excluding Cargo compile).**

**Pure Rust · Zero Bazel · Zero upload — `26/26 (100%)` official `first_programs` byte-for-byte identical, `84/97` upstream runnable programs with `0` build failures and `0` output mismatches, `690` crates (`76,595` lines) converted in `3.92 s`.**

Drop a `.rt` file, folder, ZIP, or GitHub URL to export plain `Cargo.toml` + `src/*.rs` + `MIGRATION.md` — formal proofs and `unsafe` are pinned to exact `file:line` blockers, never silently dropped.

[![Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle) [![Release](https://img.shields.io/github/v/release/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases/latest) [![Downloads](https://img.shields.io/github/downloads/wnzai/unrattle/total?style=for-the-badge&color=0284c7&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases) [![License](https://img.shields.io/badge/License-MIT-10b981?style=for-the-badge&labelColor=0b0b0e)](LICENSE) [![Rust](https://img.shields.io/badge/Pure-Rust_%2F_WASM-1d4ed8?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b0b0e)](src) [![Playground](https://img.shields.io/badge/Playground-Try_Online-0ea5e9?style=for-the-badge&logo=webassembly&logoColor=white&labelColor=0b0b0e)](https://unrattle.online/playground/) [![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)

**[▶ Launch Browser Playground](https://unrattle.online/playground/)** &nbsp;·&nbsp; **[🌐 Official Website](https://unrattle.online/?lang=en)** &nbsp;·&nbsp; **[📦 v0.6.36 Release](https://github.com/wnzai/unrattle/releases/tag/v0.6.36)** &nbsp;·&nbsp; **[⚡ Why UnRattle](#why-unrattle)**

**[Try without installing (faster in mainland China)](https://unrattle.pages.dev/playground/) · [First run & OS warnings](docs/first-run.md)**<br>
macOS builds are not notarized. Windows builds are unsigned. Managed devices may block them.

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.36/scripts/install.sh | sh -s -- v0.6.36
export PATH="$HOME/.local/bin:$PATH"
unrattle https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/word_frequency --run
```

<sub>Installs to <code>~/.local/bin</code>; add <code>export PATH="$HOME/.local/bin:$PATH"</code> to your shell config (e.g. <code>~/.zshrc</code> or <code>~/.bashrc</code>) to keep it on <code>PATH</code>.</sub>

[Why UnRattle](#why-unrattle) · [Quick Start](#quick-start) · [Playground](#playground) · [Upstream Measurements](#upstream-measurements) · [Support Matrix](docs/support-matrix.md) · [Migration Guide](docs/migration-guide.md) · [Android APK](android/README.md) · [FAQ](#faq)

<br />

<a href="https://unrattle.online/playground/?lang=en&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.gif" />
    <img src="docs/assets/demo-light.gif" width="960" alt="UnRattle live conversion stage: luminous scan beam strips .rt and BUILD.bazel into standard Rust Cargo.toml + src/*.rs with live telemetry counter (lines, ms, byte-identical checkmark) and strict file:line proof blockers" />
  </picture>
</a>
<br />
<sub>Recorded from the live <a href="https://unrattle.online/?lang=en">unrattle.online</a> stage: <b>Word Frequency</b> sheds <code>#![dialect(Rust)]</code> and <code>BUILD.bazel</code> with byte-identical stdout, <b>Nested Crate</b> becomes a Cargo path dependency, and <b>Proof Blocker</b> pins lines 3 and 5 of <code>contract.rt</code> in strict mode. Click to run it live in WebAssembly.</sub>

</div>

### 🤖 One-sentence install for your AI agent

Paste this into Claude Code, Codex or any coding agent:

```text
Install UnRattle from the official GitHub release at https://github.com/wnzai/unrattle (run scripts/install.sh, which verifies the SHA-256), then convert the current Rattle directory into a new sibling Cargo project in strict mode without running it, and summarize MIGRATION.md.
```

## Reproducible example: `word_frequency` (`.rt` → Cargo ZIP) & line-level blockers

1. **Try in browser (zero install):** Open [`word_frequency` in Playground](https://unrattle.online/playground/?lang=en&example=word_frequency), inspect the generated Rust, `MIGRATION.md`, and `Cargo.toml`, then click **Download Cargo ZIP** and run `cargo run --offline`.
2. **Or run the CLI on the upstream file** from [`anthropics/rattle`](https://github.com/anthropics/rattle) (`3237c14`):

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

Verified stdout (matches upstream [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt) byte for byte; first 4 summary lines shown, followed by the top-5 word frequency histogram and `Used only once` list):

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
...
```

3. **When recognized proofs or verification attributes are present, UnRattle stops and pinpoints each blocking line** (writes nothing in strict mode; lists recognized blockers in `MIGRATION.md`):

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="Live UnRattle Playground highlighting contract.rt line 3 (#[total]) and line 5 (ensures) as conversion blockers" />
  </picture>
  <br />
  <sub>Live v0.6.10 Playground on <code>rejected/contract</code> (Strict mode): lines 3 and 5 are highlighted as blockers; no files are written.</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures clause needs migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **Proofs do not carry over.** Generated Rust carries none of Rattle's formal guarantees. AnTT files, ghost syntax, verification attributes, and complex proofs must be migrated by hand; UnRattle reports recognized blockers with file, line, and reason instead of translating or silently dropping them.

**[v0.6.36 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.36) · [Website](https://unrattle.online/?lang=en) ([GitHub Pages mirror](https://wnzai.github.io/unrattle/?lang=en)) · [Repo / ZIP import](docs/repository-import.md) · [Android APK (release-signed)](android/README.md) · [Quick start](#quick-start) · [Install](docs/installation.md) · [Support matrix](docs/support-matrix.md) · [Upstream measurements](#upstream-measurements) · [Offline demo](demo/index.html) · [Changelog](CHANGELOG.md) · [Discussions](https://github.com/wnzai/unrattle/discussions)** · [pages.dev mirror (faster in mainland China)](https://unrattle.pages.dev/playground/)

## `unrattle <target>` · v0.6.36

Omit `--out` to create a new sibling directory (`hello` → `hello-rs`, `foo.rt` → `foo-rs`). URLs write under the current directory. If the destination exists, choose another with `--out`. Use `--check` to compile-check or `--run` to run after conversion. Cargo failure returns 1 and keeps the project. Neither option works with `--audit`.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **Only check or run trusted code. Cargo runs offline without a sandbox.** Local files stay in this browser. Only GitHub imports contact api.github.com + raw.githubusercontent.com.

- CLI · `curl` · HTTPS · `/tree/<ref>/<dir>` (GitHub API + `raw.githubusercontent.com` on demand; 60/hr anonymous, `GITHUB_TOKEN` raises limit) · `github.com/<owner>/<repo>` (`codeload.github.com` ZIP, ≤ 256 MiB) · `blob`/`raw` `.rt` (≤ 1 MiB)
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## Playground

[https://unrattle.online/playground/](https://unrattle.online/playground/) runs the converter in the browser. It is the
same `unrattle::project::migrate` code as the CLI, compiled to WebAssembly
(`wasm/`), with local processing.

- Edit Rattle source on the left; the generated Rust, `MIGRATION.md` and
  `Cargo.toml` update on the right. Rejected lines are highlighted with their reason.
- Switch between strict, checked and audit. Pick one of 14 samples, 6 upstream
  `first_programs`, or 5 inputs that are rejected on purpose.
- Download the generated Cargo project as a `.zip`, or share the code in the URL hash.
- Eight languages on both pages. The browser language is the default. Select a language or use `?lang=ja` to remember a preference. Light and dark follow the system.

Build sizes and conversion measurements:

| | |
| --- | --- |
| WebAssembly size | macOS arm64 (Rust 1.88, Binaryen 134) · `unrattle_wasm_bg.wasm` · 804,409 B → **313 KB** (313,402 B, gzip -9, 1 KB = 1,000 B) + 2,776 B JS |
| Speed in the browser | `rattle/library/std`, 76,975 lines: 1.61 s, **21.0 ms per 1,000 lines** (CLI: 30.2 ms) |
| wasm vs CLI | Byte-identical report, `Cargo.toml` and sources in all 3 modes: 213/213 runs over every fixture (checked in CI) and 2,070/2,070 runs over all 690 upstream crate directories |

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

<a id="why-unrattle"></a>

## Why UnRattle?

Official [`anthropics/rattle`](https://github.com/anthropics/rattle) targets `x86_64-linux` with Bazel, and community multi-platform ports (such as PR #1704 for Windows/ARM64/macOS) document unproved OS layers. For eligible `#![dialect(Rust)]` code, UnRattle offers a local escape hatch to portable standard Rust and Cargo — syntax-checked conversion only (compile and test with `cargo`; proofs do not carry over):

| Dimension | Stay in Rattle / Bazel | Manual Rewrite | **UnRattle (WASM + CLI + Android)** |
| --- | --- | --- | --- |
| **Target platforms** | Official `x86_64-linux` (community ports unproved) | Any Rust target | **Standard Cargo project for macOS, Linux, Windows & ARM64** |
| **What you install** | Bazel + Rattle checkout + C++/Rust build toolchain | Editor + manual porting | **Nothing in browser (WASM)** · or **1 offline CLI binary** |
| **Download footprint** | Bazel binary + full Rattle repo + build cache | N/A | **313 KB** gzip WASM · **871 KB** macOS CLI · **999 KB** Linux CLI · **530 KB** APK |
| **Conversion speed** | Cold Bazel setup (minutes) | Hours to days by hand | **3.92 s** for **690 crates (76,595 lines)** · **21.0 ms / 1k lines** in WASM |
| **Official `first_programs`** | Rattle toolchain only | Manual regression tests | **26/26 (100%)** direct to runnable Rust, **byte-for-byte identical** |
| **Upstream runnable corpus** | Rattle toolchain only | Error-prone manual pass | **84/97** byte-identical · **0** build failures · **0** output mismatches |
| **Proofs & `unsafe` safety** | Verified inside Rattle | Easy to drop silently | **Exact `file:line` blocker report** — strict mode writes nothing |
| **Privacy & offline use** | Local toolchain | Local | **0 B uploaded** · 100% local WASM, offline CLI & offline Android APK |
| **Lock-in & portability** | Locked to `.rt` + `BUILD.bazel` | Standard Cargo | **One-click standard `Cargo.toml` + `src/*.rs` ZIP** — runs anywhere |

<sub>All figures are real and reproducible: upstream corpus measured on <code>anthropics/rattle@3237c14</code> via <code>sh scripts/measure-upstream.sh</code>; release archive sizes from <code>gh release view v0.6.36</code>; WASM gzip size from <code>sh scripts/build-wasm.sh</code>.</sub>

## Quick start

You need a Rust toolchain (`cargo`, Rust 1.88 or later, from
[rustup](https://rustup.rs)) to build the generated project. UnRattle itself is
a single binary with no other dependencies.

**1. Install** the release binary (Linux x86_64, macOS Apple Silicon). The
script verifies the archive's SHA-256 and installs to `~/.local/bin`:

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.36/scripts/install.sh | sh -s -- v0.6.36
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

On Windows, or to build from source, see the [installation guide](docs/installation.md).

**2. Create** an example Rattle crate, or use your own crate directory
(`src/main.rt` or `src/lib.rt`, each `.rt` file starting with `#![dialect(Rust)]`):

```sh
unrattle new hello
```

v0.6.36 includes `unrattle new` and migration fixes. [Build from source](docs/installation.md#install-from-source).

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
| `unrattle update` (`--check`, `--status`, `--disable`, `--skip <ver>`) | Checks for newer stable releases and prints verified upgrade steps (never silently installs) |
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
- **Measured on upstream.** On Rattle commit `3237c14`, **26/26 (100%)** official
  `tests/first_programs` convert directly to runnable standard Rust with byte-identical
  stdout, and **84/97** upstream runnable programs with `expected.txt` and `src/`
  convert, build, and match output byte for byte with **0** build failures and **0**
  output mismatches. The remaining **13** contain formal proofs, `unsafe`, or Rattle-only
  non-Rust semantics and are proactively blocked with exact file-and-line diagnostics
  (including `many_awaits` at `src/main.rs:41`). See [Upstream measurements](#upstream-measurements).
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
The converter keeps source-relative module paths (including local `#[path = "..."]`
and `#[cfg_attr(..., path = "...")]` targets in `.rs` files inside the crate source
root) and changes `.rt` extensions to `.rs`. Each crate-root or standalone `.rt`
file must declare `#![dialect(Rust)]` explicitly; submodule `.rt` files inside a
crate inherit `#![dialect(Rust)]` from the crate root. Eligible plain top-level
`fn main() -> u8` entry points are lowered to `std::process::ExitCode`.
A single input file is treated as a standalone Cargo target, so a file with
`mod name;` or `#[path = "..."] mod name;` is rejected; convert its crate directory
instead. Every `mod name;` without `#[path]` must have a matching `name.rt`,
`name.rs` or `name/mod.*` file. Symlinked source files are followed. The Cargo
package is named after the input directory when that is a valid crate name,
otherwise `migrated-rattle`.

Self-contained direct nested library crates in the input (`name/src/lib.{rt,rs}`)
are converted recursively into Cargo path dependencies under `crates/<name>/`
when their own sources, `BUILD.bazel`, and `.antt` checks pass; blocked nested
crates and external Bazel `deps` remain rejected with exact locations. In `BUILD.bazel`, compatible `crate_edition`
values (`"2015"`, `"2018"`, `"2021"`, `"2024"`) on `.rs` crates are carried over
to `Cargo.toml`, and built-in stdlib `deps` (`std`/`core`/`alloc`) and auxiliary
`errors_test` rules are accepted; non-stdlib crate `deps`, mixed `.rt` + older
`crate_edition`, `crate_features`, `crate_env` and `debug_assertions` are rejected.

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
contracts.rt:1: #![dialect(Rust)] removed; edition is set in Cargo.toml. [lowered]
contracts.rt:4: requires clause needs migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

### JSON errors (`--json`, exit code 2)

When a run fails with exit code 2 (usage error, missing input, rejected
symlink, path deeper than 256 segments, output conflict, network or I/O
error), `--json` still prints exactly one JSON object on stdout. Stderr keeps
the human-readable `unrattle: <message>` line and the exit code stays `2`:

```json
{"status":"error","exit_code":2,"code":"symlink","message":"<same text as stderr>","path":"src/link.rt","ignored_files":[{"path":"stray.rt","reason":"outside the selected source root"}]}
```

- `code`: `symlink`, `path_depth` or `not_regular_file` for a rejected local, ZIP or GitHub entry; `usage` for bad arguments; `error` for everything else.
- `path`: the rejected entry relative to the selected input (control characters escaped as `\u{…}`), or `null`.
- `ignored_files`: for a rejected local directory, the same `{"path","reason"}` list a successful `--json` run reports; otherwise `[]`.

Exit codes `0` and `1` keep the conversion JSON described above.

## Limitations

Output is syntax-checked only. Cargo dependency resolution, macro expansion,
module resolution, target-specific behavior, and Rattle standard-library
differences still need review. There is no proof carryover. Ghost syntax, AnTT
files, Rattle verification attributes, unsafe code, and ineligible numeric `main`
exit statuses (non-`u8` or `#![no_std]`) are reported for manual migration. For
directory inputs the converter looks for AnTT sidecars throughout the tree.
Single-file inputs cover the given file.

## Offline tests

Cargo dependencies are vendored under `vendor/` and `.cargo/config.toml`
redirects crates.io to them, so no network access is needed.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

`tests/cli.rs` holds 18 integration tests. They build and run generated projects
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

Measured against [anthropics/rattle](https://github.com/anthropics/rattle)
at `3237c1496bb7566637d2bacf51c67d8c984d4e56`, on an Apple M5 with a release build:

| Corpus | Result |
| --- | --- |
| Official starter programs (`tests/first_programs`, 26) | **26/26 (100%)** convert directly to runnable standard Rust and match upstream `expected.txt` byte for byte (**0** build failures, **0** output mismatches) |
| All runnable programs with `expected.txt` and `src/` under `rattle/tests` and `rattle/examples` (97) | **84/97 (86%)** convert and match upstream output byte for byte, **0** build failures, **0** output mismatches; the remaining **13** contain formal proofs, `unsafe`, or Rattle-only non-Rust semantics and are proactively blocked with exact file and line diagnostics |
| All crate directories (`src/main.*` or `src/lib.*`) under `rattle/tests` and `rattle/examples` (690) | **201/690 (29%)** pass strict conversion; most others are plain Rattle crates containing formal contracts and proofs |

Every one of the 13 blocked runnable programs is rejected deliberately rather than silently miscompiled—for example, `language/futures/many_awaits` is blocked early at `src/main.rs:41` (because `rustc`'s `Send` check treats a reassigned `!Send` `mut` local as live across `.await` unlike Rattle's precise liveness) and `language/hidden/stores` is blocked at `src/main.rs:56`.

Speed: converting all 690 crate directories, 76,595 source lines, takes 3.92 s,
51.2 ms per 1,000 lines including one process start per crate. On a single large
input, `rattle/library/std` (76,975 lines, audit mode), it takes 2.33 s, 30.2 ms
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
<https://unrattle.online/>. It loads its CSS, scripts and images from the same origin, and makes no third-party requests. [site/README.md](site/README.md)
explains local preview, the Pages workflow, and the brand assets.

[demo/index.html](demo/index.html) is a single static page with no external
requests. Open it straight from disk. Its code samples come from
`tests/fixtures/` and the converter's output for those files. Nothing on the
page is computed live.

Logo, hero, terminal recording and the 1280×640 social preview are in
[docs/assets/](docs/assets/). The generators are in [scripts/brand/](scripts/brand/),
and [site/README.md](site/README.md#brand-assets) lists each file.

## FAQ

<details>
<summary><strong>Does UnRattle upload my code to any server?</strong></summary>

No. Both the native CLI and the browser Playground run 100% locally — the Playground runs the exact same Rust converter compiled to WebAssembly in your browser. Network traffic only occurs if you explicitly paste a public GitHub URL to import (`api.github.com` and `raw.githubusercontent.com`).

</details>

<details>
<summary><strong>How are formal proofs, contracts (<code>requires</code> / <code>ensures</code>), and <code>unsafe</code> handled?</strong></summary>

UnRattle never silently strips proofs or writes broken Rust. In default `strict` mode, formal contracts, Rattle verification attributes (such as `#[total]`), `.antt` proof files, ghost syntax, and `unsafe` blocks are reported with exact `file:line` diagnostics and zero files are written. Use `--audit` to inspect the full `MIGRATION.md` report, or `--checked` to lower supported unsigned equality contracts to runtime assertions.

</details>

<details>
<summary><strong>Can the generated Rust Cargo project build and run completely offline?</strong></summary>

Yes. UnRattle emits a standard, self-contained `Cargo.toml` (overflow checks and panic abort enabled) plus `src/*.rs` with zero Bazel or Rattle runtime lock-in. Standard-library projects compile and run directly with `cargo run --offline`.

</details>

<details>
<summary><strong>Do the browser Playground (WASM) and the CLI produce identical output?</strong></summary>

Yes, byte for byte. Both are built from the same Rust core crate, and CI continuously checks byte-for-byte parity between the WebAssembly module and the native CLI across the entire fixture suite (`wasm/tests/parity.mjs`).

</details>

<details>
<summary><strong>Will UnRattle ever overwrite my existing files?</strong></summary>

No. `--out` must point to a new or empty directory outside the input tree, and if any blocker occurs in `strict` or `checked` mode, UnRattle exits non-zero without writing partial output.

</details>

## Documentation

| Document | Description |
| --- | --- |
| [Architecture](docs/architecture.md) | Converter pipeline, crate layout, and design invariants |
| [Support Matrix](docs/support-matrix.md) | Supported constructs, official samples, and deliberate rejections |
| [Migration Guide](docs/migration-guide.md) | How to migrate blocked Rattle constructs to standard Rust |
| [Installation & Releases](docs/installation.md) | Offline source builds, prebuilt binaries, and SHA-256 verification |
| [Repository Import](docs/repository-import.md) | Importing local folders, ZIP archives, and public GitHub repositories |
| [Website & Playground](site/README.md) | Local preview, GitHub Pages workflow, and brand assets |
| [Changelog](CHANGELOG.md) | Release history and notable changes |
| [Security Policy](SECURITY.md) | Offline guarantees, threat model, and vulnerability reporting |

## Contributing & Community

Contributions are very welcome — whether you are adding upstream Rattle syntax samples, conversion regression tests, bug fixes, or documentation and UI translations. See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

Run the local verification check before opening a pull request:

```sh
cargo fmt --check && cargo test --locked
```

- Questions & ideas: [GitHub Discussions](https://github.com/wnzai/unrattle/discussions)
- Bug reports & feature requests: [GitHub Issues](https://github.com/wnzai/unrattle/issues)

## Related Projects & Acknowledgments

### More Projects by `@wnzai`

- **[Magpie-Rust](https://github.com/wnzai/magpie-rust)** — Ultra-lightweight pure-Rust local gateway for Claude Code / Codex / OpenCode (bidirectional protocol bridging, budget loop protection, and one-tap mobile kill switch).
- **[Curtain](https://github.com/wnzai/curtain)** — See and mask what computer-use agents view on your Mac screen (local audit and redaction layer for Skydive / Claude Computer Use).
- **[Parachute](https://github.com/wnzai/parachute)** — Automatically redact sensitive text and screenshots locally before sending them to AI, and scan web pages for hidden prompt injections.
- **[PortaPlug](https://github.com/wnzai/portaplug)** — Seamlessly convert and run OpenAI/Codex plugins in Claude Code, Cursor, and OpenCode.

### Upstream Acknowledgments

- **[`anthropics/rattle`](https://github.com/anthropics/rattle)** — Upstream Rattle language, compiler, and Apache-2.0 official test corpus (`tests/first_programs`) used for byte-for-byte verification.
- **Rust & WebAssembly ecosystem** — `rustc`, `cargo`, and `wasm-bindgen` for powering identical native CLI and zero-upload browser execution from a single pure-Rust crate.

Community · [LINUX DO](https://linux.do/)

[More tools ↗](https://github.com/wnzai) · [PixelPatch](https://github.com/wnzai/pixelpatch) · [Kerf3D](https://github.com/wnzai/kerf3d)

## ⭐ Star History

<a href="https://www.star-history.com/?repos=wnzai%2Funrattle&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&theme=dark&legend=top-left" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
    <img alt="Star History Chart for wnzai/unrattle" src="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
  </picture>
</a>

## License

MIT, see [LICENSE](LICENSE). Upstream fixtures keep their Apache-2.0 license
and notice in `tests/fixtures/official/`.

---

<sub>Independent open-source project; not affiliated with or endorsed by Anthropic.</sub>

### Symlink policy

UnRattle does not support symbolic links in local inputs, GitHub trees, or ZIP archives. The CLI and Playground name the rejected entry and explain how to replace it with a regular file before retrying. This prevents links from escaping the selected source root and keeps CLI and WASM imports consistent.
