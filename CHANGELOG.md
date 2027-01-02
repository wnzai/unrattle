# Changelog

All notable changes are documented here using [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## v0.6.25 — Run50 integrity fixes

- Report skipped source files with reasons and next steps.
- Reject symbolic links consistently across CLI, GitHub, ZIP, and Playground imports.
- Escape bidi and control characters in diagnostic paths.

## [Unreleased]

## [0.6.37] - 2027-01-02

### Fixed

- Checked `requires` and `ensures` assertions no longer introduce local bindings. This prevents Rust E0005 when a macro defined in another file expands to a constant named `value`. Supported unsigned equality checks still evaluate the expression once with its original type.

## [0.6.36] - 2027-01-02

### Fixed

- Checked contracts compile even when a constant named `value` is in scope. Contract matching now bounds repeated work and reports reuse memory.
- The Playground scrolls distant diagnostics into view and preserves keyboard focus.
- Pinned site builds display package sizes from the corresponding release assets.

## [0.6.35] - 2027-01-02

### Fixed

- Returning to the Playground in the same tab restores edits, even after visiting the homepage. Opening an explicit example or share keeps the previous draft available for a plain visit.
- Rapid language changes keep the menu, interface and diagnostic suggestions in sync even when the browser limits history updates.

## [0.6.34] - 2027-01-02

### Fixed

- The offline Node packer now reports invalid input on one line with the offending path and recovery instructions. It exits nonzero without creating a ZIP.
- Failed Playground imports dismiss the previous success banner while keeping the open project and its skipped-file report.

## [0.6.33] - 2027-01-02

### Fixed

- Playground fix suggestions now follow the interface language in the problem list, the jump bar and Copy fix, for every suggestion the converter emits. Names, paths and code such as `#[total]` stay unchanged. MIGRATION.md, downloads and the CLI keep the English text.

## [0.6.32] - 2027-01-02

### Fixed

- Deploy the Playground to both hosts only from the latest stable release commit.
- Press Ctrl-C or send SIGTERM to stop a conversion, even during a stalled download. UnRattle removes the temporary project and exits with code 130. A second signal forces an immediate exit and stops curl. The next run clears abandoned staging directories, ZIP files and response headers (#124, #126, #127).
- UnRattle now scans nested crate references once and recognizes paths in type annotations and paths with raw identifiers such as `r#type` (#125).
- Name each contract clause once in strict diagnostics and point users to Cargo errors and MIGRATION.md after a failed check or run.

## [0.6.31] - 2027-01-01

### Fixed

- Unicode module subtrees now inherit parent `#[cfg]` conditions. Conversion retains UR4005 as a warning for conditional paths, omits it for unreachable paths and still rejects unconditional conflicts (#121).
- Playground diagnostic links restore focus reliably on mobile and desktop, including after rapid navigation (#121, #122).
- The Playground recovers drafts after offline retries and clears stale project drafts when opening a new shared fragment (#122).

## [0.6.30] - 2027-01-01

This release brings the public CLI in line with the Playground already deployed from `main`.

### Fixed

- Module `#[cfg]` guards are now checked across target keys (`target_os`, `target_arch`, `unix`, `windows` and related target properties), so impossible or malformed module predicates are reported with source locations instead of being accepted silently (#116).
- Unicode module subtrees respect cfg liveness, and numeric `main` return tails are cleaned up with exact source locations (#119).

### Changed

- Multi-file conversion reuses module spans and bounds staged writes, so large inline-module projects convert faster and a failed write never commits a partial project (#119).
- Playground: cfg diagnostics link across files to the reported source location, and mobile diagnostic navigation is more compact with larger tap targets (#117).
- Download sizes in the website and READMEs match the v0.6.29 packages and deployed WASM in all eight languages (#118).

## [0.6.29] - 2026-12-31

### Fixed

- The CLI and WASM converter now reject output paths that collide after Unicode NFC normalization and lowercasing. Both files get a diagnostic at line 1, column 1 with a rename or removal suggestion.
- The Playground distinguishes Unicode spelling conflicts from case-only conflicts in all eight languages.

## [0.6.28] - 2026-12-31

### Fixed

- Directory conversion now lists skipped non-source files in MIGRATION.md and JSON `ignored_files`. The CLI suggests renaming files intended as source to use a lowercase ASCII extension.

## [0.6.27] - 2026-12-31

### Fixed

- Playground: in Safari/WebKit, Open folder can silently leave out files nested about 250 or more folders deep (WebKit's own folder enumeration drops them before the page sees the list). Every WebKit Open folder import now shows a warning in the status line and in MIGRATION.md that points to drag and drop, ZIP import or the CLI, instead of a clean "Converted." Dropped folders are walked with the Entries API in both engines and report deep paths.
- CLI: with `--json`, exit code 2 failures (rejected symlink, path depth, usage, missing input, I/O) print one JSON error object on stdout with `code`, `message`, `path` and `ignored_files`. Stderr and the exit code are unchanged.

## [0.6.26] - 2026-12-31

### Fixed

- Playground file lists, labels, reports and errors escape bidi controls and zero-width or invisible format characters (such as U+200B, U+200D, U+2060, U+061C) the same way as the CLI.
- GitHub tree imports in the CLI and Playground reject every symbolic link by entry name, including `.antt` proof files.
- CLI and Playground share a 256-segment path depth limit and report the entry path when it is exceeded.
- `convert --json` and batch JSON list `ignored_files` with `path` and `reason`.
- Symbolic link errors are translated in all eight Playground languages.
- `scripts/attach-android-release.sh` republishes `SHA256SUMS.txt` after attaching the APK and verifies all four assets with `sha256sum --check`. The v0.6.25 manifest was repaired to list the APK.

### Fixed

- Missing hashed site files now return HTTP 404 with a new `404.html` instead of the home page with HTTP 200. Only files that exist are marked `immutable` in `_headers`, so a missing file is never cached for a year.
- The Playground's offline cache and WebAssembly loader reject 404 responses, HTML served in place of JS/CSS/WASM, and truncated or invalid modules. A bad download no longer replaces a working cache, and Retry recovers as soon as the server returns the correct file.

## [0.6.25] - 2026-12-30

### Fixed

- Reject percent-encoded, double-encoded, and encoded separator ZIP traversal paths in the Playground and CLI.
- Preserve the current Playground project when an unsafe or empty ZIP import fails, with an actionable error message.

## [0.6.23] - 2026-12-29

This release includes all changes listed under 0.6.22 and fixes the Windows release test by using valid quotation marks in its directory name.

## [0.6.22] - 2026-12-29 (tag only, unpublished)

The Windows release test used a directory name containing ASCII double quotes, which Windows rejects. The tag remains available, but no release packages were published.

### Fixed

- Diagnose inner attributes in block expressions, including values and guards in `matches!`, and link findings to source locations.
- Preserve Playground drafts across example changes and recover from incomplete cached WebAssembly downloads.

### Changed

- Improve ZIP handling, multi-module readiness reports and checked conversion performance.

## [0.6.21] - 2026-12-28

### Fixed

- **CLI shell quoting for all copy-pasteable paths (`src/main.rs`):**
  - Quoted the `MIGRATION.md` path in `convert --run` (`Next: edit in <dir> or review <dir/MIGRATION.md>`), `--audit`, `Wrote ...` summaries, Cargo failure retry hints, missing-Cargo hints, batch summaries, and `unrattle new` output using `shell_quote`, so paths containing spaces, non-ASCII/Chinese characters, or single quotes can be pasted directly into a shell.
  - Added unit and CLI integration regression tests verifying shell-safe quoting across spaces, Chinese characters, and single quotes.
- **Playground blocked & audit report ZIP filename (`site/playground/playground.js`):**
  - Named report-only ZIP downloads `<name>-migration-report.zip` (containing `<name>-migration-report/MIGRATION.md`) when conversion is blocked or run in `--audit` mode, while keeping runnable Cargo project downloads as `<name>-rs.zip`.
  - Updated headless Chrome E2E coverage to assert `<name>-migration-report.zip` in both blocked and audit states.
- **ZIP/folder import boundary hardening & Playground workflow UX (#69):**
  - Normalized Windows backslash (`\`) separators inside ZIP archives, rejected path traversal, absolute/UNC paths, drive letters, control characters, reserved Windows device names, and deeply nested paths (`> 32` segments), and distinguished exact duplicates from case-colliding entries across ZIP and folder imports.
  - Hardened deflate zip-bomb bounds, EOCD tail scanning, ZIP64 sentinel rejection, `__MACOSX`/hidden/wrapper-folder stripping, and unsaved draft preservation on cancelled/failed imports across all 8 languages.
  - Added the dismissible `#import-banner` summary and Prev/Next diagnostic quick-stepper inside `#source-jump-bar`, plus multi-viewport contrast and line-highlight alignment polish.
- **ZIP/JS boundary hardening & parity expansion (#71):**
  - Hardened `Object.hasOwn` lookups against prototype-key names in Playground URL hashes and file chips, resolved multi-crate draft/attributed `use`/`extern crate`/vertical-tab anchor edge cases, and expanded CLI ↔ WASM parity and cross-validation tests.

### Changed

- **Engine RSS & WASM size optimization (#71):**
  - Optimized conversion memory footprint and WebAssembly bundle size, reducing `unrattle_wasm_bg.wasm` substantially from prior releases while keeping CLI and WASM outputs byte-identical.
- **Release & WASM size documentation calibration (#70, v0.6.21):**
  - Updated documented WASM raw/gzip/JS sizes across all 8 READMEs, website pages, and banners to match the measured CI build output.

## [0.6.20] - 2026-12-27

### Fixed

- **GitHub mid-transfer drop & proxy tunnel failure hardening:**
  - Always fail in `http_get_with_timeouts` when `curl` exits non-zero (even when partial bytes or proxy `200 Connection Established` headers were already written to stdout), preventing mid-transfer network drops or truncated bodies from being silently treated as empty or truncated HTTP 200 `.rt`/`.rs` files.
  - Reject orphan interim (`1xx`) or proxy `200 Connection Established` headers without a final HTTP response in `parse_http_response`.
  - Report oversized responses cleanly when `curl` hits the read cap or exits with code 63 (`CURLE_FILESIZE_EXCEEDED`).
- **Actionable next-step guidance on GitHub network & proxy errors:**
  - Append clear recovery guidance (`Next: check your network or proxy (HTTPS_PROXY) settings and retry, or convert a local checkout.`) to GitHub request and repository archive transport/proxy/timeout errors while keeping output directories untouched.
- **Regression tests:**
  - Added unit/mock-server regression tests in `src/github.rs` covering orphan proxy/interim headers, mid-transfer truncated bodies, stalling timeouts, and mid-transfer raw file drops during `/tree/` imports.

## [0.6.19] - 2026-12-27

### Fixed

- **Case-insensitive output target collision guard (#66):**
  - Track case-folded output paths (`destinations_ci`) across converted Rust targets and `#[path]` extra files in `src/project.rs` so inputs differing only by letter case (such as `src/Foo.rt` + `src/foo.rt` or `src/Foo.rt` + `src/foo.rs` from Linux checkouts, remote GitHub trees/ZIP archives, or WASM) are rejected at `file:1:1` with a concrete rename/remove `Fix:` suggestion instead of silently overwriting each other on macOS and Windows.
- **Symlinked subdirectory & broken source symlink diagnostics (#66):**
  - Reject symlinked subdirectories inside an input crate (including directory symlink loops and external directory symlinks) with `<path>:1:` location and recovery guidance instead of silently skipping them during directory collection in `src/main.rs`.
  - Add actionable recovery guidance to broken `.rt` / `.rs` / `.antt` source symlink errors (`fix or remove the symlink or replace it with a regular file`).
- **WASM parity & regression coverage (#66):**
  - Added CLI, project unit, archive, and WASM unit regression tests verifying case-collision rejection and symlink diagnostics stay aligned across CLI and Playground.

## [0.6.18] - 2026-12-27

### Fixed

- **Conversion engine hardening & adversarial Rattle→Rust edge cases (#64):**
  - Unified `next_token_raw` lexing for Rust 2021+/2024 raw lifetimes (`'r#unsafe`, `'r#ghost`, `'r#async`, `'r#type`) and C-string literals (`c"..."`, `cr#"..."#`) across the converter and inner `#![doc = ...]` attribute skipping, preventing false rejections on valid Rust 2024 syntax.
  - Cleared `in_as_type` / `in_type_context` on binary `-`, `*`, `&`, `|`, and `>`/`>=`/`>>` operators in `DepthTracker`, eliminating false stack-safety overflows on comparisons after `as` casts.
  - Lowered all top-level `#[cfg(...)] fn main() -> u8` branches to `std::process::ExitCode` instead of only the first `fn main`.
  - Extended `async_send_reassignments` to analyze Rust 2024 `async || { ... }` closures and track nested delimiter depth in closure parameter lists.
  - Added nested `#[cfg_attr(..., path = "...")]` parsing (up to depth 8), conditional inline `cfg_attr` module gating, and raw-string `#[path = r#"..."#]` discovery across CLI, Playground, and parity harnesses.
  - Fixed multi-line and single-line `BUILD.bazel` parser edge cases (`deps` / `crate_edition` continuation lines with comments, closing paren alignment, and single-line `errors_test(...)` rules).
- **CLI `--help` & Playground ZIP i18n polish (#64):**
  - Documented `unrattle convert ... --run` clearly in `unrattle --help` (Usage, Commands, Convert options, and Example) with CLI regression coverage.
  - Localized corrupted/unsafe/unsupported ZIP import errors (`badZip`) across all 8 Playground languages (`en`, `zh-CN`, `zh-TW`, `ja`, `ko`, `es`, `de`, `fr`) with zero trailing English text leakage.

### Changed

- **WASM & CLI memory/hot-path optimizations (#64):**
  - Called `proc_macro2::extra::invalidate_current_thread_spans()` after resolving byte spans, eliminating unbounded `SOURCE_MAP` memory retention across long-lived WASM sessions (0.00 MB growth over 21 consecutive runs vs +0.44 MB previously) and cutting CLI peak RSS by up to 11.3% on skewed multi-file projects.
  - Merged `IdentRef` into `Functions` (cutting raw WASM size by ~15.9 KB / -2.44%, gzip -1.17%), switched `path_root_location` to zero-allocation token streaming, avoided cloning nested subcrate sources, and sized parallel CLI workers to non-dominant bytes.

## [0.6.17] - 2026-12-27

### Fixed

- **CommonMark backtick escaping in `readiness.md` suggestions & diagnostics (#62):**
  - Use CommonMark §6.1 multi-backtick code spans (`md_code_span` / `md_prose_path` backed by `push_md_code_span`) when rendering dynamic `#[path]` string literals and file/directory paths in diagnostic `Fix:` / `Next:` suggestions and diagnostic prose across CLI (`--json` / `readiness.markdown`), WASM (`Export .md`), and `MIGRATION.md`, preventing broken inline code spans when `#[path]` literals contain single, leading/trailing, or triple backticks.
  - Normal paths without backticks remain byte-identical across CLI, JSON, UI, and `MIGRATION.md`.

## [0.6.16] - 2026-12-27

### Added

- **Deterministic multi-file readiness diagnostics & `file:line:col` precision (#59):**
  - Pinpoint exact `(line, col)` for external crate usage (`path_root_location`), circular module dependencies (`mod` / `#[path]`), and single-line `BUILD.bazel` rule clauses (`deps`, `crate_edition`, `crate_features`, `crate_env`, `debug_assertions`).
  - Include line-1 context snippets for colliding targets, invalid Cargo target paths, and nested library crate entries, and forward `ConvertOpts` (`--json` / `--quiet`) through remote tree/archive single-crate conversions.
  - Add explicit `severity` (`"blocker"` | `"review"`) to `Entry` JSON (shared by CLI `--json` and WASM), canonically sort multi-file `Migration::entries` by `(file, line, col, severity_rank, label, message)` independent of input order, and extend readiness JSON and `readiness_markdown()` with `compatible_files`, `review_files`, per-file `files: [{file, status, blockers, reviews}]`, and `## Compatible files (no edits needed)`.
- **Playground diagnostic jump, source copy & Markdown export (#59):**
  - Clicking any diagnostic highlights both the line and exact column token (`.col-target` with horizontal auto-scroll) and shows a compact `#source-jump-bar` above the source editor (`file:line:col`, severity tag, fix guidance, `Copy fix`, mobile `← Diagnostics`, and dismiss).
  - Add one-click Rattle source copy (`#copy-source`), one-click `Export .md` (`#export-report` downloading `<name>-readiness.md`), keyboard `ArrowLeft`/`ArrowRight`/`Home`/`End` tab navigation, and non-destructive copy/toast feedback across all 8 languages.

### Changed

- **Multi-viewport visual, contrast & responsive polish (#59):** raised `.problems .entry-jump` contrast above WCAG AA (removed `opacity: .65` and `.file-chip .fc-badge` opacity dimming), tightened desktop readiness/problems heights, eliminated narrow-mobile (`390px`/`320px`) orphan header rows, and fixed rapid double-click copy button label clobbering on the homepage.

## [0.6.15] - 2026-12-27

### Changed

- **Hot-path scanner, streaming AST & graph optimizations (#57):** replaced upfront `Vec<Token>` allocation on the common sync path with a single-pass `TokenKind`-dispatched streaming scanner, an `O(N)` `DelimMatcher` bracket-table fallback, and brace-depth-bounded contract signature tracking; streamed item-by-item `syn::Item` parsing with zero-copy `convert_owned_with_dialect` and borrowed readiness JSON serialization (`LazyLines`, ASCII fast paths in `LineIndex`); upgraded `#[path]` discovery to an `O(N)` `VecDeque` worklist, replaced recursive cycle DFS with iterative dense-index 3-color DFS, switched multi-file parallel conversion to a size-sorted LPT work-stealing queue, and cached created output directories.
- **Measured impact (#57, macOS arm64, `rustc 1.100.1`, Node `v26.9.0`, interleaved A/B 9-run median):** peak RSS dropped **44.2%** on `single_5k_lines` (`15.69 MB → 8.75 MB`) and **17.0%** on `50_files` (`6.70 MB → 5.56 MB`); skewed multi-file latency improved **-16.1%** (`23.70 ms → 19.89 ms`); pathological inputs improved **5.7×** (`quad_spec_1000`: `41.52 ms → 7.29 ms`) and **16.5×** (`unclosed_attrs_10000`: `65.73 ms → 3.99 ms`); single-threaded WASM throughput improved **-5.6%** on `50_files` (`32.89 ms → 31.04 ms`) and **-4.5%** on `200_files` (`95.15 ms → 90.84 ms`).
- **Package size calibration (#56):** calibrated documented download sizes across all 8 READMEs, `site/index.html`, and `site/home.js` from published `v0.6.14` release assets.

### Fixed

- **Stack-safety guard (`DepthTracker`, `MAX_SYNTAX_NESTING_DEPTH = 128`) (#57):** tracks delimiter (`() [] {}`), type/turbofish generic (`< >`), and consecutive unary prefix depth before recursive `syn` parsing, returning structured `file:line` `[rejected]` diagnostics instead of WASM traps or CLI stack overflows.
- **CLI ↔ WASM `usize` contract parity & `--checked` inner docs (#57):** aligned `fits("usize", n)` to portable `u32::MAX` across 64-bit CLI and 32-bit WASM, and inserted `--checked` `requires` assertions after leading inner doc comments (`//!` / `/*! ... */` / `#![doc = ...]`).
- **Async `Send` scoping & diagnostic precision (#57):** skipped nested `async fn`, nested sync `fn`, and Rust 2024 `async` closures during outer `Send` scans; fixed `dyn Trait` column calculation with multi-byte UTF-8 masking, post-shebang byte-offset alignment, `cr#...` raw C-string detection, raw identifiers (`r#ident`), and UTF-8 BOM stripping on `.antt` and `BUILD.bazel` snippets. Expanded automated adversarial coverage (78 CLI/lib tests, 5 WASM tests, 201/201 parity, 123/123 cross-validation).

## [0.6.14] - 2026-12-27

### Fixed

- **Installation `PATH` guidance (8 READMEs + website):** add `export PATH="$HOME/.local/bin:$PATH"` and shell-profile persistence guidance directly under the first-screen install command in all 8 READMEs and the website install section so fresh environments do not hit `command not found` after `scripts/install.sh` installs to `~/.local/bin`.
- **GitHub `/tree/<ref>/<dir>` transport docs (8 READMEs):** align all 8 READMEs with `unrattle --help` and `src/github.rs` — `/tree/<ref>/<dir>` fetches only needed files via GitHub API + `raw.githubusercontent.com` (60/hr anonymous, `GITHUB_TOKEN` raises limit), while `codeload.github.com` ZIP (≤ 256 MiB) is used for repository root URLs.
- **CLI next-step prompts & Playground readiness badge:** after `convert --run` succeeds (`cargo run: OK`), suggest editing the generated crate or reviewing `MIGRATION.md` instead of repeating `cd ... && cargo run`; unify `unrattle new <dir>`'s next-step hint to `unrattle convert <dir> --run`; and reword the Playground readiness badge across all 8 languages (`可转换` / `可轉換` / `convertible` / `konvertierbar`, replacing overstrong `可直编` / `可直編`) so syntax conversion readiness is never conflated with compilation or formal proof.

## [0.6.13] - 2026-12-26

### Fixed

- **Playground imported-project draft slot:** preserve imported projects and their unsaved edits in a dedicated draft slot when switching `#example` to a built-in sample (including mid-conversion), keep a localized switch-back entry in `#example` across all 8 languages, persist the imported draft across tab reloads and Service Worker refreshes, and confirm before overwriting a dirty imported draft when re-importing from a built-in example.
- **Documentation:** clarify in all 8 READMEs that the `word_frequency` stdout block shows the first 4 summary lines of upstream `expected.txt` (followed by the top-5 frequency histogram and `Used only once` list).

## [0.6.12] - 2026-12-26

### Changed

- Resolve raw identifiers and out-of-line test modules, including non-ASCII module paths. Checked mode supports documented contracts, and reserved package names fall back to `migrated-rattle`.
- Diagnostics include source context and repair suggestions. Invalid UTF-8 reports the first affected line. The Playground names duplicate ZIP entries and oversized archives, and asks before replacing an imported draft.
- Diagnostic jumps follow generated lines after inserted attributes, retain highlights after edits and handle emoji in source columns. Narrow screens wrap long diagnostics, and the homepage improves text contrast.
- **Rust library API:** `SourceFile.text` now uses `SourceError` instead of `String` for errors. `Entry` adds an `output` field for the generated path and line. The crate is unpublished. The CLI JSON schema is unchanged. (#48)

## [0.6.11] - 2026-12-26

### Fixed

- The homepage sample ZIP now matches the CLI and Playground exports, including the `word_frequency-rs/` directory and Cargo package and binary names (#47).
- Blocked conversions suggest repairs or `--audit`. Local ZIP inputs suggest extracting the archive or importing it in the Playground. Report-only downloads have a distinct label in all eight languages (#47).
- Download sizes use the measured release assets. The aggregate SHA-256 manifest includes the signed Android APK alongside the three CLI archives (#47).

## [0.6.10] - 2026-12-25

### Changed

- **Conversion pipeline & WASM bundle optimization (#43)**: eliminated redundant `syn::parse_file` re-parsing on unchanged files, added lazy masking buffers, `O(log L)` `LineIndex` (`col` and trimmed `snippet` in JSON findings/entries), deterministic native multi-file parallel conversion (`std::thread::scope` for `>= 16` files), zero-copy streaming JSON serialization, and trimmed `syn`/`proc-macro2` features plus WASM debuginfo/name-section stripping (~43% smaller raw WASM, `225 KB` gzip -9).
- **Playground & homepage readiness UX polish (#43, #44)**: fixed light-mode WCAG AA contrast (`>= 4.5:1`) on blocker pills and file labels, added line/gutter jump highlighting (`aria-current="true"`) when navigating from Readiness Strip / diagnostic entries, refined narrow-mobile action/readiness layouts across all 8 languages, and synced measured WASM size copy across the homepage, banners, and 8-language READMEs.

### Fixed

- **Ambiguous ASCII module layouts & circular `#[path]` dependencies (#44)**: rejected dual-layout ASCII modules (`src/dup.rt` + `src/dup/mod.rt`) with an exact `file:line` (`rustc E0761`) diagnostic, and added deterministic 3-color DFS cycle detection across `Standard`, `ExplicitPath`, and `ConditionalPaths` module edges so 2-node, multi-node, and self-loop cycles fail cleanly with the cycle path while diamond DAGs remain valid.
- **Zero-warning `--checked` `u128` contracts (#44)**: emitted `value == <N>u128` directly without redundant `as ::core::primitive::u128` casts so generated crates pass `cargo clippy --all-targets -- -D warnings` with 0 warnings.
- **Single-file CLI/Playground `Cargo.toml` parity & nested `.rt` crate diagnostics (#44)**: unified single-file package name derivation (`project::package_name(file_stem)` with `migrated-rattle` fallback) across CLI and WASM/Playground, pointed nested `.rt` library diagnostics to the real `src/lib.rt` entry file instead of hardcoding `src/lib.rs`, and improved boundary Rattle diagnostics for `Fn() -> T` impl headers and `fn f(pin mut self)` (#43).

## [0.6.9] - 2026-12-25

### Added

- **CLI `unrattle doctor` & enhanced update checks**: added `unrattle doctor [--offline] [--json]` and enhanced `unrattle check-update` / `--check-update` to check latest stable release status alongside local Rust (`>= 1.88`), Cargo, and curl readiness. Default auto-check cache TTL shortened from 24 hours to **6 hours** in the OS user cache directory (`UNRATTLE_CACHE_DIR` / `UNRATTLE_CONFIG_DIR` override), emitting a single actionable `stderr` reminder with platform-matched upgrade command on interactive TTYs while staying strictly silent in non-TTY pipes, `--json`, `--offline`, `--quiet`, `CI=1`, `NO_UPDATE_NOTIFIER=1`, and `UNRATTLE_NO_UPDATE_CHECK=1`.
- **Migration Readiness Summary (CLI + WASM + Playground)**: added shared `Migration::readiness()` and `Migration::readiness_markdown()` exposed via `unrattle convert --json`, WASM, and the new Playground **Readiness Strip** (`#readiness`) showing directly convertible percentage (`% ready (convertible/total)`), clickable `file:line` blocker/review toggles, and one-click **Copy report (.md)** across all 8 languages.

### Changed

- **Playground & Android update resilience**: aligned Playground auto-check TTL to **6 hours**, added rate-limited `visibilitychange` + `online` Service Worker re-checks that trigger `swReg.update()` when a newer release is discovered, preserved secondary example drafts & multi-crate state across SW update reloads (within the 256 KiB verified snapshot limit), and synced `docs/installation.md` and `android/README.md` update guidance.

## [0.6.8] - 2026-12-25

### Added

- **Non-ASCII out-of-line module lowering (`rustc` E0754)**: automatically emits `#[path = "..."]` on eligible non-ASCII `mod <ident>;` declarations (`src/数学.rt`, `src/sub/辅助.rt`, `src/目录/mod.rt`) with a `[lowered]` diagnostic so generated crates pass `cargo check`/`clippy`/`test`, and reports exact `file:line` E0754 guidance when a non-ASCII file module has out-of-line submodules or ambiguous `foo.rt` + `foo/mod.rt` layouts.
- **Playground non-`.rs` `#[path = "..."]` import parity & side-by-side gutter**: `site/playground/archive.js` and `site/playground/import.js` now load local relative `#[path = "..."]` targets across folder, ZIP, and GitHub imports under the same security and size limits as the CLI; Playground adds a separate aligned `#out-gutter` line-number gutter, `.diff-note` highlighting across all lowered edits, and keyboard-accessible `#problems` items that open `MIGRATION.md` for project-level blockers.

### Fixed

- **Complete structured `migration.entries` parity**: project-level rejections (`no .rt or .rs source files`, missing conventional `main`/`lib` entry, invalid Cargo target path) now emit structured `Entry` items so CLI, WASM, and Playground diagnostics align 1:1 instead of showing `Blocked (0)`.
- **Cleaner `&pin` diagnostics**: suppressed cascading `Unsupported or invalid Rust syntax` parse noise on the same line where `&pin` was already reported.
- **Zero-warning clippy & expanded CLI/WASM cross-validation**: resolved remaining `clippy` lints cleanly (MSRV 1.88 compatible) and added `wasm/tests/cross-validate.mjs` plus `[rejected]` entry-count assertions to CI.

## [0.6.7] - 2026-12-25

### Fixed

- **CLI disk-full (`ENOSPC` / `StorageFull`) actionable guidance & atomic `new` staging**: when `--out` or `unrattle new` runs out of disk space, atomic staging guarantees no half-written output or leftover `.unrattle-*` staging directory remains, and the CLI now reports a clear next step (`free disk space or choose a --out path on another filesystem (no partial output was kept)`) instead of a raw OS `No space left on device` error.
- **Android APK docs version sync**: updated `android/README.md` (linked directly from the website and all 8 READMEs) and `android/SIGNING.md` verification examples from stale `v0.6.4` (`vc604`) references to `v0.6.7` (`vc607`).

## [0.6.6] - 2026-12-25

### Fixed

- **CLI concurrent `--out` conflict guidance**: when two `unrattle convert` processes race on the same `--out` directory, atomic staging still guarantees uncorrupted output and preserves user files, and the losing process now reports an actionable next step (`output already exists and is not an empty directory (possibly written by another process); choose a new --out path or remove it yourself (UnRattle never overwrites files)`) instead of a raw OS `Directory not empty` error.
- **Playground resilience under restricted browser storage**: resolved `globalThis.localStorage` inside `try/catch` in `site/playground/update.js` so disabled storage (`SecurityError` getter in hardened/privacy profiles) no longer crashes Playground startup; when browser storage is disabled or quota-full (`QuotaExceededError`), editing, converting, and ZIP download remain fully functional while `#draft-banner` displays a clear localized warning (all 8 languages) with a one-click **Save source ZIP** button and `beforeunload` protection against silent edit loss.

## [0.6.5] - 2026-12-25

### Fixed

- **CLI read-only output directory diagnostics**: `PermissionDenied` and `ReadOnlyFilesystem` errors on `--out` (including existing empty read-only directories and read-only parent directories) and `unrattle new` now always report both the failing path and an actionable next step (`check directory permissions or choose a writable --out path`).
- **Atomic multi-crate batch output staging**: multi-crate GitHub `/tree/<ref>/<dir>` and repository batch conversions now stage into a sibling `.unrattle-<pid>-<index>` directory and atomically rename into `--out` only once all crates and `MIGRATION-SUMMARY.md` finish writing, so `SIGINT` (Ctrl-C) mid-batch never leaves half-written output directories that block reruns.
- **Accurate multi-crate `--audit` summary**: batch `--audit` mode now prints `Summary: N/N crate(s) audited (X convertible, Y blocked; MIGRATION.md only).` instead of falsely reporting `converted (0 blocked)` when crates have blockers and no Rust files are written.

## [0.6.4] - 2026-12-24

### Added

- **CLI non-intrusive stable release update checker (`unrattle update` / `unrattle check-update`)**: performs read-only HTTPS GET checks against `https://api.github.com/repos/wnzai/unrattle/releases/latest` (ignoring prereleases and drafts) with zero user data or telemetry uploaded. Interactive TTY runs (`convert` / `new`) check at most once per 24 hours with a 2-second timeout and print a concise reminder to `stderr` only; non-TTY pipes, `--version`, `--help`, `CI=1`, `NO_UPDATE_NOTIFIER=1`, `UNRATTLE_NO_UPDATE_CHECK=1`, and `UNRATTLE_OFFLINE=1` produce zero network calls and zero extra output. Never performs silent installs — prints SHA-256-verified upgrade instructions instead. Supports `--status`, `--disable`, `--enable`, `--skip <version>`, and `--clear-skip` persisted in `config.toml` across binary upgrades.
- **Browser Playground & offline PWA update banner**: adds `site/playground/update.js` and `SKIP_WAITING` Service Worker messaging (`unrattle-playground-0.6.4-1`) to detect waiting Service Worker bundles and newer stable GitHub releases, showing a non-intrusive banner with **Refresh now** (preserving unsaved editor edits and language preference), **Release notes ↗**, **Skip**, **Dismiss**, an **Auto-check** toggle, and a manual **Check updates** footer button across all 8 languages.
- **Android APK manual update entry**: adds a **Releases / Updates ↗** footer button that opens `https://github.com/wnzai/unrattle/releases/latest` in the device's system browser via `Intent.ACTION_VIEW` without adding any Android permissions (preserving zero network permissions and strictly offline local processing).

### Fixed

- **Android APK broken SVG logo & status bar readability**: added `image/svg+xml` (plus `.webmanifest` and `.ico`) to `MainActivity.shouldInterceptRequest` so `logo-mark.svg` renders cleanly instead of a broken image icon, improved Android 15 light status bar icon contrast, added `.modes label.active` fallback for WebViews without CSS `:has()`, and replaced the Android-only converter fallback message so it no longer references the hidden web recovery ZIP link.
- **Installation, signature & upgrade documentation**: documented macOS Gatekeeper (linker ad-hoc signing) and Windows SmartScreen prompts without bypassing OS protections, updated release artifact descriptions, and added explicit first-time upgrade instructions for existing `v0.1.0`–`v0.6.3` users.

## [0.6.3] - 2026-12-24

### Changed

- **Unified year-free generated dialect comment & `MIGRATION.md` wording**: `src/convert.rs` now replaces `#![dialect(Rust)]` with `/* UnRattle: #![dialect(Rust)] removed; edition is set in Cargo.toml. */` and records `#![dialect(Rust)] removed; edition is set in Cargo.toml.` in `MIGRATION.md` (preserving `edition = "2024"` in `Cargo.toml` and keeping all byte-identical upstream stdout results intact). Synced the CLI, WebAssembly Playground, site hero stage, offline demo, SVG/GIF brand assets, tests, and all 8 READMEs.
- **Website & Playground polish**: refined 390 px / 360 px mobile layout with a single-row scrollable nav strip and right-edge fade on horizontally scrollable install/command code blocks across EN/CJK/EU locales; prevented above-the-fold stat counters from resetting on initial load; expanded desktop Playground panes to fill full viewport height down to the pinned footer with internal scrolling; refreshed terminal/Playground demo GIFs and hero/social preview assets on the pure white `#FFFFFF` / cool gray `#F8FAFC` / obsidian `#0B0B0E` palette; and re-measured the current WebAssembly build baseline (`1,129,105 B` raw → **285 KB** gzip -9).

## [0.6.2] - 2026-12-23

### Changed

- **Fast per-file CLI `/tree/<ref>/<subdir>` & `/blob/` GitHub imports**: instead of downloading an entire repository codeload ZIP (~150 MB, ~55.8 s on `anthropics/rattle`), `/tree/<ref>/<subdir>` URLs now issue a single GitHub Git Trees API request (`/repos/{o}/{r}/git/trees/{ref}:{subdir}?recursive=1`) and concurrently fetch only needed `.rt`/`.rs`, `BUILD.bazel`, Cargo manifests, and test data from `raw.githubusercontent.com` (capped at 500 files / 1 MiB per file / 16 MiB total, skipping `.antt` payload downloads while keeping path-based proof blocking and safe relative symlink resolution). Honors `GITHUB_TOKEN` when set and provides a friendly hint when anonymous requests hit GitHub's 60/hr rate limit. Measured on `anthropics/rattle/tree/main/rattle/tests/first_programs/word_frequency`: **0.78 s** median (**2.16 s** cold) download + conversion without Cargo compile (**1.77 s** end-to-end with `--run`, stdout byte-identical), down from **55.8 s** in v0.6.1.
- **Repository root codeload ZIP size hint & progress**: full-repository ZIP downloads (`https://github.com/<owner>/<repo>` or `/tree/<ref>`) now query repository metadata best-effort to print an approximate size hint before downloading (suggesting a `/tree/<ref>/<subdir>` URL) and report live MB progress on stderr.
- **Playground single-request concurrent `/tree/` import**: browser GitHub import (`site/playground/import.js`) now resolves `/tree/<ref>/<subdir>` in a single `git/trees/{ref}:{subdir}?recursive=1` API request (down from 6 serial API requests) and fetches raw files concurrently with clear 403/429 rate-limit messages.
- **Truthful timing copy across 8 languages**: replaced "in 3 seconds" claims across all 8 READMEs and website hero copy with truthful millisecond conversion + ~1–2 s GitHub subdirectory download measurements.

## [0.6.1] - 2026-12-23

### Added

- **CLI GitHub repository & `/tree/<ref>/<subdir>` URL import**: `unrattle https://github.com/<owner>/<repo>` and `/tree/<ref>/<subdir>` URLs now download HTTPS-only ZIP archives from `codeload.github.com` using a pure-Rust zero-dependency ZIP/ZIP64 + RFC 1951 DEFLATE reader with strict size (256 MiB archive / 8 MiB per file / 128 MiB extracted), entry-count (100,000), CRC-32, and zip-slip / path-traversal checks. Automatically discovers all Rattle crates (`BUILD.bazel` with `rattle_binary` / `rattle_library` / `program_test` / `rattle_test`, or `src/main.rt` / `src/lib.rt`), safely resolves in-archive relative symlinks, batch-converts eligible crates, and prints a per-crate summary (`ok` / `blocked file:line`). Verified live on `anthropics/rattle`: **26/26** `first_programs` (`26/26 cargo check OK`) and **84/97** runnable `expected.txt` programs.
- **Playground multi-crate `/tree/<ref>/<subdir>` discovery**: browser GitHub import (`api.github.com` + `raw.githubusercontent.com`, noting `codeload.github.com` CORS limits) now automatically discovers multiple Rattle crates inside imported `/tree/` subdirectories, folders, and ZIPs with a per-crate selector showing pass/blocker `file:line` status, and clearly states supported URL formats in all 8 languages.
- **Friendly missing-Rust / rustup guidance for `--run` and `--check`**: probes `cargo --version` before invoking Cargo; when no working Rust toolchain or default rustup toolchain is configured, preserves the converted project and prints actionable setup instructions (`curl https://sh.rustup.rs -sSf | sh` or `rustup default stable`, followed by `cd <out> && cargo run`) instead of leaking raw rustup errors.
- **Community health files**: added `CODE_OF_CONDUCT.md`, `.github/ISSUE_TEMPLATE/bug_report.yml` (requiring `unrattle --version` and failing `.rt` snippet or URL), `.github/ISSUE_TEMPLATE/feature_request.yml`, and `.github/PULL_REQUEST_TEMPLATE.md`.

### Changed

- **8-language READMEs & website hero**: retained the anti-lock-in hook while grounding the second sentence in immediate practical use, added a copyable real `unrattle https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/word_frequency --run` command above the fold, removed calendar date strings from READMEs/site, and added an explicit non-affiliation disclaimer with Anthropic in footers.

## [0.6.0] - 2026-12-22

### Added

- **Local `#[path = "..."]` and `#[cfg_attr(..., path = "...")]` modules in `.rs` files**: resolves top-level and nested inline module paths (including `#[path = "dir"] mod m { ... }`, submodules beside `#[path]`-loaded files, and non-`.rs` local targets such as `parts/table.in` under full safety checks) while rejecting escaping `..`, absolute paths, `.rt` targets, `.rt`-file `#[path]`, and single-file mode.
- **Numeric `fn main() -> u8` lowering**: lowers eligible plain top-level `fn main() -> u8` entry points to `std::process::ExitCode` via a collision-free inner `fn` wrapper, preserving early returns, stdout flushing, inner attributes, drop order, and exit status. Non-`u8` integers, `#![no_std]`, contracts, and recursive `main()` calls remain rejected.
- **Compatible `BUILD.bazel` `crate_edition` carry-over**: carries `crate_edition = "2015" | "2018" | "2021" | "2024"` to `Cargo.toml` with a `[lowered]` finding for `.rs` crates (rejecting older editions on crates containing `.rt` files, conflicting editions, and unsupported edition values).
- **Local nested library crate conversion**: converts self-contained direct nested library crates (`<name>/src/lib.{rt,rs}`) into Cargo path dependencies under `crates/<name>/` with full recursive validation of nested sources, `BUILD.bazel`, and `.antt` proof files across CLI, WASM, Playground ZIP export, and `pack.mjs`.
- **Submodule `.rt` `#![dialect(Rust)]` inheritance & rule-aware `BUILD.bazel` `deps`**: submodule `.rt` files inherit `#![dialect(Rust)]` from the crate root; multi-line stdlib `deps` (`std`/`core`/`alloc`) and auxiliary `errors_test(...)` rules are accepted without false positives.
- **Actionable early diagnostics & recovery playbook**: detects `async` `Send` precise-liveness mismatches (`mut` `!Send` locals reassigned across `.await` under `Send` bounds, including inside `macro_rules!`, rejecting `many_awaits` early at line 41 rather than failing Cargo build), Rattle `pin` parameter modifiers (`pin self`, `pin x: T`), and named impl aliases (`impl Trait for T as Name`), with migration examples and `--audit` recovery paths in `docs/migration-guide.md`.
- **Official offline-signed Android release APK & public domain**: adds `scripts/build-android-release.sh` with certificate pinning (`android/release-cert.sha256`), publishes release-signed `unrattle-android-v0.6.0-vc600-release.apk` + `.sha256`, and points public site/Playground links to `https://unrattle.online/` (keeping GitHub Pages `https://wnzai.github.io/unrattle/` as a live mirror).

### Measurements (`anthropics/rattle@3237c14`, `rustc 1.100.1`, `scripts/measure-upstream.sh`)

| Revision | Runnable stdout matches (97) | Build fails | Blocked with report | Strict crate conversions (690) |
| --- | --- | --- | --- | --- |
| `94a0da8` (v0.4.0) | 76 (78%) | 1 (`many_awaits`) | 20 | 165 (23%) |
| `3ebcea6` (v0.5.1 + owner rename) | 71 (73%) | 1 (`many_awaits`) | 25 | 150 (21%) |
| `a8b11fd` (PR #5) | 80 (82%) | 0 | 17 | 194 (28%) |
| **v0.6.0** | **84 (86%)** | **0** | **13** | **201 (29%)** |

- All 84 passing runnable programs compile and match upstream `expected.txt` byte-for-byte with 0 output differences and 0 Cargo build failures (`many_awaits` is counted in the 13 blocked diagnostics, not as converted).
- Shared CLI/WASM converter verified byte-for-byte identical across all fixtures (`wasm/tests/parity.mjs`) and offline Playground ZIP export.

## [0.5.1] - 2026-12-22

- Correct release sizes (about 271 KB gzip WASM), pin downloads and clarify Android test signing and WebView support. No change to conversion semantics.

## [0.5.0] - 2026-12-22

- Import public repositories, GitHub tree URLs, local folders and ZIPs in the Playground or CI's offline Node kit. The PWA supports offline reload after caching. CI also publishes a [test-signed Android APK](android/README.md) with the converter bundled and no network permission. See the [limits and smoke tests](docs/repository-import.md).
- Flag unrecognized Bazel deps assignments with their source line. Preserve the report when strict conversion blocks.
- Release optimization level 2 produced a 1,115,920-byte macOS arm64 CLI. Two local seven-run medians measured 6.1–6.9 ms per 1,000 lines versus 9.0–10.8 ms with the earlier size-oriented build (754,320 bytes). Reproduce with `python3 scripts/bench-import.py target/release/unrattle`. This single-process audit covers 2,244 lines across 26 vendored samples, including startup and report writing. It is a different workload from the v0.4 standard library measurement. Local WASM measured 922,120 bytes, 244,067 bytes with gzip -9.

## [0.4.0] - 2026-12-22

- Strict conversion now reports local async trait objects at the `dyn` line across modules. The syntax check compares final trait names. It cannot resolve aliases, shadowing or conditional compilation. Methods restricted to `Self: Sized` are excluded.
- Cargo failures preserve compiler output and point to the migration report. New tests cover nested modules, Unicode, CRLF, comments, raw strings, empty inputs and large files.
- On Rattle `3237c14`, 76/97 programs match, 20 are blocked and one still fails to build (`many_awaits`, Rust `Send`). Strict mode catches `stores` at `src/main.rs:56`. CLI and WASM matched byte for byte across 192 fixture runs and 2,070 upstream runs.
- On Apple M5, the stripped macOS arm64 CLI is 771,040 bytes. First launch of a fresh copy took 579 ms in one trial. Median launch with `--version` was 2.22 ms over 30 fresh processes with the filesystem cache intact. Size optimization increased audit time on `rattle/library/std` from 10.7 to 30.2 ms per 1,000 lines. WASM is 848,571 bytes or 270,495 bytes with gzip -9.
- New light and dark artwork, browser and terminal demos, and localized setup instructions across eight languages.

## [0.3.0] - 2026-12-22

### Added

- Run `unrattle hello` to generate a sibling `hello-rs` project. The shortcut and explicit `convert` command accept file, directory and public GitHub blob or raw .rt inputs. Default destinations must be new.
- Use `--check` or `--run` to invoke Cargo offline after conversion. Only run trusted inputs. A failed Cargo command leaves the generated project available for inspection.
- Drag or select a file or folder in the Playground. Inspect generated modules individually and download the complete Cargo ZIP. Import public GitHub source on demand or try the pinned Rattle word counter.
- Updated the homepage and instructions in eight languages. Local conversion remains offline. GitHub imports allow only HTTPS GET requests to raw.githubusercontent.com, without redirects, up to 1 MiB and 15 seconds. The CLI uses curl.

### Measurements

- A live URL converted and ran the pinned upstream word counter with byte-identical stdout. The browser’s four-source modules ZIP matched the CLI project and ran offline with the expected total of 7.14.
- The local 0.3.0 module was 830,131 bytes (265,859 bytes with gzip -9). The deployed 0.2.0 baseline measured 830,131 bytes (265,802 with gzip -9, 272,852 transferred).

## [0.2.0] - 2026-12-22

### Added

- `unrattle new <dir>` creates a small multi-file example without overwriting existing files.
- The [Playground](https://wnzai.github.io/unrattle/playground/) runs the CLI conversion library as WebAssembly. Edit examples, inspect rejected lines, switch modes, download a Cargo project or share code in a URL fragment.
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

[Unreleased]: https://github.com/wnzai/unrattle/compare/v0.6.26...HEAD
[0.6.26]: https://github.com/wnzai/unrattle/compare/v0.6.25...v0.6.26
[0.6.25]: https://github.com/wnzai/unrattle/compare/v0.6.23...v0.6.25
[0.6.23]: https://github.com/wnzai/unrattle/compare/v0.6.22...v0.6.23
[0.6.22]: https://github.com/wnzai/unrattle/compare/v0.6.21...v0.6.22
[0.6.21]: https://github.com/wnzai/unrattle/compare/v0.6.20...v0.6.21
[0.6.20]: https://github.com/wnzai/unrattle/compare/v0.6.19...v0.6.20
[0.6.19]: https://github.com/wnzai/unrattle/compare/v0.6.18...v0.6.19
[0.6.18]: https://github.com/wnzai/unrattle/compare/v0.6.17...v0.6.18
[0.6.17]: https://github.com/wnzai/unrattle/compare/v0.6.16...v0.6.17
[0.6.16]: https://github.com/wnzai/unrattle/compare/v0.6.15...v0.6.16
[0.6.15]: https://github.com/wnzai/unrattle/compare/v0.6.14...v0.6.15
[0.6.14]: https://github.com/wnzai/unrattle/compare/v0.6.13...v0.6.14
[0.6.13]: https://github.com/wnzai/unrattle/compare/v0.6.12...v0.6.13
[0.6.12]: https://github.com/wnzai/unrattle/compare/v0.6.11...v0.6.12
[0.6.11]: https://github.com/wnzai/unrattle/compare/v0.6.10...v0.6.11
[0.6.10]: https://github.com/wnzai/unrattle/compare/v0.6.9...v0.6.10
[0.6.9]: https://github.com/wnzai/unrattle/compare/v0.6.8...v0.6.9
[0.6.8]: https://github.com/wnzai/unrattle/compare/v0.6.7...v0.6.8
[0.6.7]: https://github.com/wnzai/unrattle/compare/v0.6.6...v0.6.7
[0.6.6]: https://github.com/wnzai/unrattle/compare/v0.6.5...v0.6.6
[0.6.5]: https://github.com/wnzai/unrattle/compare/v0.6.4...v0.6.5
[0.6.4]: https://github.com/wnzai/unrattle/compare/v0.6.3...v0.6.4
[0.6.3]: https://github.com/wnzai/unrattle/compare/v0.6.2...v0.6.3
[0.6.2]: https://github.com/wnzai/unrattle/compare/v0.6.1...v0.6.2
[0.6.1]: https://github.com/wnzai/unrattle/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/wnzai/unrattle/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/wnzai/unrattle/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/wnzai/unrattle/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/wnzai/unrattle/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/wnzai/unrattle/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/wnzai/unrattle/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/wnzai/unrattle/releases/tag/v0.1.0
