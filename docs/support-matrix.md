# Support matrix

| Input or feature | Support |
| --- | --- |
| `.rt` with explicit `#![dialect(Rust)]` | Narrow subset, subject to conversion checks. Submodule `.rt` files in a crate inherit `#![dialect(Rust)]` from the crate root. |
| Plain `.rs` files | Accepted by the CLI and subject to the same safety checks. |
| Local `#[path = "..."]` / `#[cfg_attr(..., path = "...")]` on modules in `.rs` files | Supported in crate directories when the target stays inside the crate source root and is not `.rt` (including non-`.rs` files such as `.in`, which undergo the same safety checks). Escaping, absolute, `.rt`, single-file, and `.rt`-file `#[path]` attributes are rejected. |
| Numeric Rattle entry point `fn main() -> u8` | Eligible plain top-level `fn main() -> u8` (without `#![no_std]`, contracts, modifiers, parameters, or recursive `main()` calls) is lowered to `std::process::ExitCode`. Non-`u8` integer returns and ineligible `main` functions are rejected. |
| Simple unsigned integer equality contracts | Checked mode handles specific whitespace-delimited `requires { x ≡ 7 }` and `ensures { result ≡ 7 }` forms on plain free functions. The constant must fit the parameter or return type. Postconditions also require an unsigned return type and a single integer literal or identifier as the body. |
| AnTT files, complex proofs, ghost syntax, verification attributes | Manual migration and independent verification required. |
| Unsafe code and unsafe attributes such as `#[unsafe(no_mangle)]` | Manual migration required. |
| `&pin mut` / `&pin const` references, `pin` parameters, named impl aliases (`impl Trait for T as Name`) | Rejected with the line; rewrite pinned types with `std::pin::Pin` and named impl aliases with a newtype struct. |
| `async` futures with `!Send` `mut` locals reassigned after `.await` under `Send` bounds | Rejected early at the `.await` line (not converted); shadow with a fresh `let` binding or move into an inner block before `.await` after reviewing drop order. |
| Self-contained local nested library crates (`<name>/src/lib.{rt,rs}`) | Converted recursively into Cargo path dependencies under `crates/<name>/` (with `[dependencies]`) across CLI, WASM, and Playground ZIP export when the nested crate and its `BUILD.bazel`/sources have no blockers or `.antt` proofs. External Bazel `deps` and blocked nested crates are rejected with exact subcrate locations. |
| `BUILD.bazel` `crate_edition`, `deps`, `crate_features`, `crate_env`, `debug_assertions` | Supported `crate_edition` (`"2015"`, `"2018"`, `"2021"`, `"2024"`) carries over to `Cargo.toml` for `.rs` crates (`.rt` crates require edition 2024). Built-in stdlib `deps` (`std`/`core`/`alloc`) and auxiliary `errors_test` rules are accepted; non-stdlib crate `deps`, mixed/unknown editions, `crate_features`, `crate_env`, and `debug_assertions` are rejected. |
| Platform-specific libraries and Rattle standard-library differences | Review APIs and dependencies, migrate them manually, and test on relevant targets. |

## Multi-platform context (`anthropics/rattle` PR #1704)

Official `anthropics/rattle` targets `x86_64-linux` with Bazel and does not accept external contributions. Recent community discussions (including issues #48, #212, #267, #1642, and reference PR #1704 for Windows, ARM64 Linux/Android, and macOS via `qubitpage/rattle-windows`) highlight strong cross-platform demand alongside explicit verification boundaries (for example, PR #1704 documents unproved Windows OS/runtime layers and notes that the multi-target CLI no longer carries its own verdict).

UnRattle addresses a complementary, narrower scope:

- **In scope:** eligible `#![dialect(Rust)]` and plain `.rs` crates convert locally (Browser WASM, CLI on macOS/Linux/Windows, or offline Android APK) into standard Rust Cargo projects that you can compile and test with `cargo` across macOS, Linux, Windows, and ARM64.
- **Out of scope (blocked with `file:line`):** plain-Rattle compiler and runtime internals without `#![dialect(Rust)]`, verification attributes (`#![total(derives)]`, `#[total]`), `.antt` proofs, `unsafe`, `&pin`, C/assembly FFI, and target-specific OS/syscall shims. For example, auditing PR #1704's `rattle/compiler/cli/windows/src/main.rt` rejects line 1 (missing `#![dialect(Rust)]`) and line 9 (`#![total(derives)]`).
- **Conversion ≠ compilation or proof:** UnRattle checks Rust syntax only. Compile, run tests, and review platform-specific behavior with `cargo` on each target platform.

## Examples

Each example is a crate directory under [`tests/fixtures/samples`](../tests/fixtures/samples)
in Rattle's Rust dialect, following the syntax in upstream's `docs/GUIDE.md`,
`docs/REFERENCE.md` and `tests/dialect/README.md`. The integration test converts
each one in strict mode, runs `cargo run` and compares stdout with its `expected.txt`.
Results below are from 2026-12-22 with Rust 1.100.1 on macOS arm64.

| Example | Language features | Converted | Built and ran | Output matches |
| --- | --- | --- | --- | --- |
| `structs_traits` | structs, struct update, `impl`, `Display`, trait default methods, derives | yes | yes | yes |
| `enums_match` | enums with data, `match`, or-patterns, `let … else`, `if let`, slice patterns, `matches!` | yes | yes | yes |
| `generics` | generic functions and impls, trait bounds, `where` clauses, associated types | yes | yes | yes |
| `closures_iterators` | closures, `move`, `impl FnMut` return, `Fn` bounds, iterator adapters, `fold` | yes | yes | yes |
| `collections` | `HashMap` entry API, `BTreeMap`, `HashSet`, `VecDeque`, nested `Vec` | yes | yes | yes |
| `errors` | `Result`, `?`, `From` conversion, `FromStr`, custom error `Display` | yes | yes | yes |
| `modules` | `mod` across `.rt` and `.rs` files, `mod.rt`, `pub`, `use`, `crate::`, `Box<dyn Trait>` | yes | yes | yes |
| `macros` | `macro_rules!` with repetition and recursion, item-generating macros, `stringify!` | yes | yes | yes |
| `operators` | `Add`, `Mul`, `Neg`, `Index` impls, `PartialOrd`, wrapping/checked/saturating arithmetic | yes | yes | yes |
| `lifetimes` | structs with lifetimes, borrowed return values, `&mut` slices | yes | yes | yes |
| `const_arrays` | `const`, `static`, const generics, arrays, `[first, .., last]` patterns | yes | yes | yes |
| `strings` | `char` ranges, `as` casts, `split_once`, `lines`, formatting width and alignment | yes | yes | yes |

## Rejected inputs

Each input under [`tests/fixtures/rejected`](../tests/fixtures/rejected) must fail
with exit status 1, write nothing, and report this line and reason:

| Input | Report |
| --- | --- |
| `contract.rt` | `contract.rt:3: Unsupported Rattle attribute "#[total]"` and `contract.rt:5: ensures clause needs migration …` |
| `linear_drop.rt` | `linear_drop.rt:3: Rattle's Drop derive "#[derive(Drop)]" requires manual migration` |
| `pinned.rt` | `pinned.rt:11: Rattle's built-in pinned reference `&pin` has no Rust syntax` |
| `exit_status.rt` | `exit_status.rt:3: Rattle's numeric main exit status needs migration to Rust's ExitCode` (non-`u8` `-> i32`) |
| `unsafe_code.rt` | `unsafe_code.rt:5: Unsafe Rust requires review` |
| `build_macro.rt` | `build_macro.rt:3: Build-dependent macro requires manual migration` (`env!`) |
| `no_dialect.rt` | `no_dialect.rt:1: Each .rt file needs an explicit #![dialect(Rust)]` |
| `missing_module/` | `src/main.rt:3: mod helpers; has no source file; expected helpers.rt or helpers/mod.rt` |
| `nested_crate/` | `below/BUILD.bazel:5: debug_assertions changes cfg(debug_assertions) …` |
| `old_edition/` | `BUILD.bazel:5: crate_edition = "2021" applies only to .rs files in Rattle while .rt files keep edition 2024 …` |

## Upstream corpus

All 26 upstream `tests/first_programs` convert and match upstream output; the
integration suite checks them. The wider upstream measurement (84 of 97 runnable
programs converted and matching stdout byte-for-byte; 0 build failures; 13
blocked with actionable located diagnostics, including `many_awaits` rejected
early rather than converted) and how to reproduce it are in the
[README](../README.md#upstream-measurements).

See [installation](installation.md) for the binary platform matrix and the [migration guide](migration-guide.md) for project validation.
