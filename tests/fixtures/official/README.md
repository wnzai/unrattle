# Upstream Rattle fixtures

The Rattle source files here are unmodified copies from
[anthropics/rattle at 3237c1496bb7566637d2bacf51c67d8c984d4e56](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56).
They retain their Apache-2.0 license and notice.

`expected/*.txt` are the upstream `expected.txt` files for the four programs
that convert; the integration test compares each migrated program's stdout
with them.

| Fixture | Upstream path | Strict-mode result |
| --- | --- | --- |
| `prime_explorer.rt` | `rattle/tests/first_programs/prime_explorer/src/main.rt` | Converted and ran |
| `sequences.rt` | `rattle/tests/first_programs/sequences/src/main.rt` | Converted and ran |
| `settings_parser.rt` | `rattle/tests/first_programs/settings_parser/src/main.rt` | Converted and ran |
| `shape_report.rt` | `rattle/tests/first_programs/shape_report/src/main.rt` | Converted and ran |
| `early_return.rt` | `rattle/tests/dialect/early_return/src/main.rt` | Numeric entry point |
| `unwrapping-sure.rt` | `rattle/tests/dialect/unwrapping/src/sure.rt` | Verification attributes, postconditions, and no standalone Rust dialect declaration |
