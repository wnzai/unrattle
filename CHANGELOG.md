# Changelog

All notable changes are documented here using [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.2.0] - 2026-12-22

### Added

- `unrattle new <dir>` creates a small multi-file example without overwriting existing files.
- The [Playground](https://wunianze666-netizen.github.io/unrattle/playground/) runs the CLI conversion library as WebAssembly. Edit examples, inspect rejected lines, switch modes, download a Cargo project or share code in a URL fragment.
- English, Simplified and Traditional Chinese, Japanese, Korean, Spanish, German and French READMEs, website and Playground. Both pages remember language choices and accept `?lang=`. Structured counts keep browser summaries localized.
- A new logo, light and dark previews, terminal GIF, expanded support matrix, 12 runnable samples, 10 rejection cases and integration coverage for all 26 upstream first programs.
- Contribution and security guides, plus a combined `SHA256SUMS.txt` alongside individual release checksums.

### Changed

- Help includes examples and exit codes. Options can appear in any order, including `--out=<dir>`. Conflicting modes and output inside the input directory are refused. Successful conversions print the next command.
- Source symlinks are followed. Pinned references now receive a specific diagnostic. Browser and CLI artifacts use remapped source paths in release builds.

### Fixed

Five cases that previously reported success despite a broken build or changed behavior:

1. Reject an external module declaration in a standalone file and direct the user to convert its crate.
2. Reject module declarations with no matching source in a directory.
3. Reject references to nested library crates that cannot be reproduced as Cargo dependencies.
4. Reject Bazel settings that change edition, features, environment or debug assertions.
5. Preserve a valid input directory name as the Cargo package name so `module_path!` and `type_name` reflect it.

### Measurements

- On Rattle `3237c14`, 76/97 runnable programs matched upstream output, 19 were blocked and 2 failed to build. Strict conversion accepted 166/690 crate directories.
- On Apple M5, the standard library audit took 10.7 ms per 1,000 lines in the CLI and 21.0 ms in headless Chrome. The shared converter matched byte for byte in 177/177 fixture runs and 2,070/2,070 upstream runs.
- The multilingual Pages build at `c5c2edb` measured 831,411 bytes raw, 265,897 bytes with gzip -9 and 272,889 bytes transferred with gzip. See [reproduction steps](README.md#playground).

## [0.1.0] - 2026-12-22

### Added

- Initial offline conversion of a limited Rattle Rust dialect subset into Rust 2024 Cargo projects. Strict, checked and audit modes record changes and rejections in `MIGRATION.md`. Formal proofs do not transfer.
- Vendored dependencies, upstream fixtures, a static demo and installation instructions.
- Linux x86_64, macOS arm64 and Windows x86_64 binaries with individual SHA-256 files and a shell installer for Linux and macOS.

[Unreleased]: https://github.com/wunianze666-netizen/unrattle/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/wunianze666-netizen/unrattle/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/wunianze666-netizen/unrattle/releases/tag/v0.1.0
