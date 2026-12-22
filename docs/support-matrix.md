# Support matrix

| Input or feature | Support |
| --- | --- |
| `.rt` with explicit `#![dialect(Rust)]` | Narrow subset, subject to conversion checks. Submodule `.rt` files in a crate inherit `#![dialect(Rust)]` from the crate root. |
| Plain `.rs` files | Accepted by the CLI and subject to the same safety checks. |
| Simple unsigned integer equality contracts | Checked mode handles specific whitespace-delimited `requires { x ≡ 7 }` and `ensures { result ≡ 7 }` forms on plain free functions. The constant must fit the parameter or return type. Postconditions also require an unsigned return type and a single integer literal or identifier as the body. |
| AnTT files, complex proofs, ghost syntax, verification attributes | Manual migration and independent verification required. |
| Numeric Rattle entry point, unsafe code and unsafe attributes such as `#[unsafe(no_mangle)]` | Manual migration required. |
| `&pin mut` / `&pin const` references, `pin` parameters, named impl aliases (`impl Trait for T as Name`) | Rejected with the line; rewrite pinned types with `std::pin::Pin` and named impl aliases with a newtype struct. |
| `async` futures with `!Send` `mut` locals reassigned after `.await` under `Send` bounds | Rejected at the `.await` line; shadow with a fresh `let` binding or inner block before `.await`. |
| Nested library crates (Bazel `deps` inside the input tree) | Rejected at the first `crate::item` use; convert the dependency separately. |
| `BUILD.bazel` with `crate_edition`, `crate_features`, `crate_env`, `debug_assertions`, or non-stdlib `deps` | Rejected; the generated project uses edition 2024 and built-in `std`/`core`/`alloc` only. |
| Platform-specific libraries and Rattle standard-library differences | Review APIs and dependencies, migrate them manually, and test on relevant targets. |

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
| `contract.rt` | `contract.rt:3: Unsupported Rattle attribute "#[total]"` and `contract.rt:5: ensures requires migration …` |
| `linear_drop.rt` | `linear_drop.rt:3: Rattle's Drop derive "#[derive(Drop)]" requires manual migration` |
| `pinned.rt` | `pinned.rt:11: Rattle's built-in pinned reference `&pin` has no Rust syntax` |
| `exit_status.rt` | `exit_status.rt:3: Rattle's numeric main exit status needs migration to Rust's ExitCode` |
| `unsafe_code.rt` | `unsafe_code.rt:5: Unsafe Rust requires review` |
| `build_macro.rt` | `build_macro.rt:3: Build-dependent macro requires manual migration` (`env!`) |
| `no_dialect.rt` | `no_dialect.rt:1: Each .rt file needs an explicit #![dialect(Rust)]` |
| `missing_module/` | `src/main.rt:3: mod helpers; has no source file; expected helpers.rt or helpers/mod.rt` |
| `nested_crate/` | `src/main.rs:2: uses crate `below` from below/, a separate crate …` |
| `old_edition/` | `BUILD.bazel:5: crate_edition selects an older edition …` |

## Upstream corpus

All 26 upstream `tests/first_programs` convert and match upstream output; the
integration suite checks them. The wider upstream measurement (76 of 97 runnable
programs) and how to reproduce it are in the [README](../README.md#upstream-measurements).

See [installation](installation.md) for the binary platform matrix and the [migration guide](migration-guide.md) for project validation.
