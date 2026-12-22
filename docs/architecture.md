# Architecture

UnRattle is a local source-to-source converter for a narrow subset of Rattle's Rust dialect. It uses vendored Rust dependencies and runs without a Rattle toolchain or network access.

1. The CLI discovers `.rt`, `.rs`, `.antt`, nested `BUILD.bazel`, and local `#[path]`-referenced module files and selects a Cargo entry point. Directory input preserves source-relative module paths, converts self-contained local nested library crates into Cargo path dependencies under `crates/<name>/`, and includes visible AnTT sidecars in the audit.
2. The converter uses `rustc_lexer` to inspect tokens and `syn` to parse generated Rust syntax. Supported changes include lowering the Rust dialect marker, lowering eligible `fn main() -> u8` exit codes to `std::process::ExitCode`, carrying compatible `BUILD.bazel` `crate_edition` settings to `Cargo.toml`, and, in checked mode, inserting assertions for specific integer equality contracts.
3. Findings are recorded with a source path, line and reason. Audit mode writes only `MIGRATION.md`. Strict and checked modes write a Cargo project (edition 2024 by default, or the crate's compatible `crate_edition`, plus any `crates/<name>/` path dependencies) plus the report when the inputs pass their eligibility checks. Blockers in those modes produce a report on stderr.

Generated output is syntax-checked. Build and run it in your target environment to check crate and module resolution, macro expansion, library compatibility and behavior. Runtime assertions cover only calls that execute. Formal proofs require separate migration and verification.

See the [support matrix](support-matrix.md) and [migration guide](migration-guide.md).
