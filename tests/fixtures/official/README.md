# Upstream Rattle fixtures

The Rattle sources here are unmodified copies from
[anthropics/rattle at 3237c1496bb7566637d2bacf51c67d8c984d4e56](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56).
They retain their Apache-2.0 license and notice. `generic_search_tree` is a
symlink upstream into `third_party/comprehensive-rust` (Copyright 2023 Google
LLC, Apache-2.0, modified by Anthropic); it is copied here as a regular file
with its header intact.

`first_programs/<name>/` holds `src/` and `expected.txt` from upstream
`rattle/tests/first_programs/<name>/`. The integration test converts each
directory in strict mode, runs it, and compares stdout with `expected.txt`.
All 26 match. Six of them end in a deliberate panic, as upstream's README notes.

| Fixture | Upstream path | Strict-mode result |
| --- | --- | --- |
| `first_programs/*` (26) | `rattle/tests/first_programs/*` | Converted, ran, stdout matches |
| `early_return.rt` | `rattle/tests/dialect/early_return/src/main.rt` | Converted (`fn main() -> u8` lowered to `ExitCode`), ran, stdout matches |
| `unwrapping-sure.rt` | `rattle/tests/dialect/unwrapping/src/sure.rt` | Verification attributes, postconditions, and no standalone Rust dialect declaration |
