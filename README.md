# UnRattle

**`unrattle convert` turns Rattle `.rt` sources into a plain Rust 2024 Cargo
project, locally and offline, and writes a `MIGRATION.md` that records every
edit and every rejection.** No network, no Rattle compiler, and no proof
carryover.

[中文说明](README.zh-CN.md) · [Website source](site/index.html) ·
[Install](docs/installation.md) · [Offline demo](demo/index.html) ·
[Fixture provenance](tests/fixtures/official/README.md)

![UnRattle: migrate Rattle to portable Rust](docs/assets/social-preview.svg)

> **Proofs are not inherited.** The generated Rust carries none of Rattle's
> formal guarantees. AnTT files and complex proofs must be migrated by hand;
> UnRattle reports them and does not translate them.

Install from source (Rust 1.88+, offline) or use a release archive, see the
[installation guide](docs/installation.md):

```sh
cargo install --locked --offline --path .
```

```sh
cargo build --offline --locked
./target/debug/unrattle convert input.rt --out migrated      # strict (default)
./target/debug/unrattle convert input-dir --out checked --checked
./target/debug/unrattle convert input-dir --out audit --audit
```

What it is, at a glance:

- **Narrow scope.** It handles a restricted subset of Rattle's *Rust dialect*
  (`#![dialect(Rust)]`). AnTT files, ghost syntax, verification attributes and
  complex proofs are reported for manual migration. They are not translated.
- **Auditable.** Each retained attribute, lowered marker, added assertion and
  rejected construct is listed with its file, line and reason.
- **Measured on a small corpus.** Six unmodified upstream Rattle samples are
  checked by the integration tests. Four convert and run in strict mode, with
  stdout identical to upstream's expected output. Two are
  rejected as expected: one uses a numeric `main` exit status, the other has
  verification attributes, postconditions and no `#![dialect(Rust)]`
  declaration.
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
A single input file is treated as a standalone Cargo target.

The output path must be new or empty. A converted project contains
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

`tests/cli.rs` holds 8 integration tests. They also build and run generated
projects offline. The pinned upstream corpus includes six unmodified sources.
Four converted and ran successfully in strict mode, and each program's stdout
matches the upstream `expected.txt` byte for byte. Two were blocked:
`early_return.rt` uses Rattle's numeric entry point, and `unwrapping-sure.rt`
has verification attributes and `ensures` postconditions and no explicit
`#![dialect(Rust)]` declaration. See [fixture provenance](tests/fixtures/official/README.md).

CI: [.github/workflows/ci.yml](.github/workflows/ci.yml) runs the same two
commands.

[Installation and release guide](docs/installation.md) · [Architecture](docs/architecture.md) ·
[Support matrix](docs/support-matrix.md) · [Migration guide](docs/migration-guide.md) ·
[Website and Pages deployment](site/README.md)

## Website and demo

[site/index.html](site/index.html) is a self-contained landing page with inline
CSS and SVG and no network requests. [site/README.md](site/README.md) explains
local preview and the optional GitHub Pages workflow.

[demo/index.html](demo/index.html) is a single static page with no external
requests. Open it straight from disk. Its code samples come from
`tests/fixtures/` and the converter's output for those files. Nothing on the
page is computed live. `docs/assets/social-preview.svg` and `docs/assets/social-preview.png`
(1280×640) are the GitHub social preview, abridged from the same fixture. The
earlier `demo/social-preview.*` images are kept for existing links.

## License

MIT, see [LICENSE](LICENSE). Upstream fixtures keep their Apache-2.0 license
and notice in `tests/fixtures/official/`.
